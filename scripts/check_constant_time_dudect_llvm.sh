#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FIAT_DIR="${ROOT_DIR}/crypto-zig/src/fiat_generated"

for ll_file in \
  "${FIAT_DIR}/fiat_mersenne61.ll" \
  "${FIAT_DIR}/fiat_mersenne61_ext2.ll" \
  "${FIAT_DIR}/fiat_gf256.ll" \
  "${FIAT_DIR}/fiat_curve25519.ll"; do
  if grep -E '^[[:space:]]*(br |switch |select )' "${ll_file}" >/dev/null 2>&1; then
    echo "CONSTANT-TIME VIOLATION: branch/select found in ${ll_file}" >&2
    exit 1
  fi
  if command -v llvm-as >/dev/null 2>&1; then
    llvm-as "${ll_file}" -o /dev/null
  fi
done

pushd "${ROOT_DIR}/crypto-zig" >/dev/null
zig build -Doptimize=ReleaseFast
zig build test --summary all
popd >/dev/null

TMP_ZIG="${TMPDIR:-/tmp}/pm_dudect_harness.zig"
TMP_BIN="${TMPDIR:-/tmp}/pm_dudect_harness"
TMP_CACHE="${TMPDIR:-/tmp}/pm_dudect_zig_cache"
trap 'rm -rf "${TMP_ZIG}" "${TMP_BIN}" "${TMP_BIN}.o" "${TMP_CACHE}"' EXIT

cat > "${TMP_ZIG}" <<'ZIGEOF'
const std = @import("std");
const builtin = @import("builtin");

extern fn pm_m61_mul(a: u64, b: u64) u64;
extern fn pm_ct_equal(a: [*]const u8, b: [*]const u8, len: usize) u32;
extern fn pm_mlkem768_keygen(
    d_seed: *const [32]u8,
    z_seed: *const [32]u8,
    ek_out: *[1184]u8,
    dk_out: *[2400]u8,
) i32;
extern fn pm_mlkem768_encaps(
    ek: *const [1184]u8,
    m_seed: *const [32]u8,
    ct_out: *[1088]u8,
    ss_out: *[32]u8,
) i32;
extern fn pm_mlkem768_decaps(
    dk: *const [2400]u8,
    ct: *const [1088]u8,
    ss_out: *[32]u8,
) i32;

const Welford = struct {
    n: u64 = 0,
    mean: f64 = 0.0,
    m2: f64 = 0.0,

    fn push(self: *Welford, x: f64) void {
        self.n += 1;
        const n_f: f64 = @floatFromInt(self.n);
        const delta: f64 = x - self.mean;
        self.mean += delta / n_f;
        const delta2: f64 = x - self.mean;
        self.m2 += delta * delta2;
    }

    fn variance(self: *const Welford) f64 {
        if (self.n < 2) return 0.0;
        return self.m2 / @as(f64, @floatFromInt(self.n - 1));
    }
};

const KernelStats = struct {
    n0: u64,
    n1: u64,
    mean0: f64,
    mean1: f64,
    cutoff_p95: u64,
    t_abs: f64,
    ok: bool,
};

inline fn readCycles() u64 {
    if (comptime builtin.cpu.arch == .x86_64) {
        var lo: u32 = undefined;
        var hi: u32 = undefined;
        var aux: u32 = undefined;
        asm volatile ("lfence; rdtscp; lfence"
            : [lo] "={eax}" (lo),
              [hi] "={edx}" (hi),
              [aux] "={ecx}" (aux),
            :
            : .{ .memory = true }
        );
        return (@as(u64, hi) << 32) | @as(u64, lo);
    } else if (comptime builtin.cpu.arch == .aarch64) {
        var cnt: u64 = undefined;
        asm volatile ("isb; mrs %[cnt], cntvct_el0; isb"
            : [cnt] "=r" (cnt),
            :
            : .{ .memory = true }
        );
        return cnt;
    } else {
        const now = std.time.Instant.now() catch return 0;
        const sec_i128: i128 = @as(i128, now.timestamp.sec) * 1_000_000_000;
        const ns_i128: i128 = sec_i128 + @as(i128, now.timestamp.nsec);
        if (ns_i128 <= 0) return 0;
        return @intCast(ns_i128);
    }
}

fn xorshift64(state: *u64) u64 {
    var x = state.*;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    state.* = x;
    return x;
}

fn computePooledP95Welch(dts: []const u64, pooled: []u64, classes: []const u8) KernelStats {
    @memcpy(pooled, dts);
    std.mem.sort(u64, pooled, {}, std.sort.asc(u64));
    const cutoff = pooled[(pooled.len * 95) / 100];

    var w0: Welford = .{};
    var w1: Welford = .{};
    for (dts, classes) |dt, cls| {
        if (dt <= cutoff) {
            if (cls == 0) {
                w0.push(@floatFromInt(dt));
            } else {
                w1.push(@floatFromInt(dt));
            }
        }
    }

    if (w0.n < 100 or w1.n < 100) {
        return .{
            .n0 = w0.n,
            .n1 = w1.n,
            .mean0 = w0.mean,
            .mean1 = w1.mean,
            .cutoff_p95 = cutoff,
            .t_abs = 999.999,
            .ok = false,
        };
    }

    const v0 = w0.variance();
    const v1 = w1.variance();
    const denom = @sqrt(v0 / @as(f64, @floatFromInt(w0.n)) + v1 / @as(f64, @floatFromInt(w1.n)));
    const t_abs = if (denom <= 1e-12) 0.0 else @abs(w0.mean - w1.mean) / denom;
    return .{
        .n0 = w0.n,
        .n1 = w1.n,
        .mean0 = w0.mean,
        .mean1 = w1.mean,
        .cutoff_p95 = cutoff,
        .t_abs = t_abs,
        .ok = t_abs < 4.500,
    };
}

fn benchM61Mul(allocator: std.mem.Allocator, rng: *u64, sink: *volatile u64) !KernelStats {
    const warmup: usize = 4000;
    const trials: usize = 40000;
    const dts = try allocator.alloc(u64, trials);
    defer allocator.free(dts);
    const pooled = try allocator.alloc(u64, trials);
    defer allocator.free(pooled);
    const classes = try allocator.alloc(u8, trials);
    defer allocator.free(classes);

    const x0: u64 = 0x1FFFFFFFFFFFFFFE;
    const x1: u64 = 0x0000000000000003;
    const y: u64 = 0x15A5A5A5A5A5A5A5;

    var i: usize = 0;
    while (i < warmup + trials) : (i += 1) {
        const cls: u8 = @intCast(xorshift64(rng) & 1);
        const mask: u64 = @as(u64, 0) -% @as(u64, cls);
        var acc: u64 = (x0 & ~mask) | (x1 & mask);

        const t0 = readCycles();
        var j: usize = 0;
        while (j < 64) : (j += 1) {
            acc = pm_m61_mul(acc, y);
        }
        const t1 = readCycles();
        sink.* ^= acc;

        if (i >= warmup) {
            const idx = i - warmup;
            dts[idx] = t1 -% t0;
            classes[idx] = cls;
        }
    }
    return computePooledP95Welch(dts, pooled, classes);
}

fn benchCtEqual(allocator: std.mem.Allocator, rng: *u64, sink: *volatile u64) !KernelStats {
    const warmup: usize = 4000;
    const trials: usize = 40000;
    const dts = try allocator.alloc(u64, trials);
    defer allocator.free(dts);
    const pooled = try allocator.alloc(u64, trials);
    defer allocator.free(pooled);
    const classes = try allocator.alloc(u8, trials);
    defer allocator.free(classes);

    var buf_a: [64]u8 align(64) = undefined;
    var buf_eq: [64]u8 align(64) = undefined;
    var buf_diff: [64]u8 align(64) = undefined;
    var work_b: [64]u8 align(64) = undefined;
    for (&buf_a, &buf_eq, &buf_diff, 0..) |*a, *e, *d, idx| {
        const v: u8 = @truncate(idx * 37 +% 0x5A);
        a.* = v;
        e.* = v;
        d.* = v;
    }
    buf_diff[0] ^= 0x01;

    var i: usize = 0;
    while (i < warmup + trials) : (i += 1) {
        const cls: u8 = @intCast(xorshift64(rng) & 1);
        const mask: u8 = @as(u8, 0) -% cls;
        const inv_mask: u8 = ~mask;
        var k: usize = 0;
        while (k < 64) : (k += 1) {
            work_b[k] = (buf_eq[k] & inv_mask) | (buf_diff[k] & mask);
        }

        var acc: u32 = 0;
        const t0 = readCycles();
        var j: usize = 0;
        while (j < 64) : (j += 1) {
            acc ^= pm_ct_equal(&buf_a, &work_b, 64);
        }
        const t1 = readCycles();
        sink.* ^= acc;

        if (i >= warmup) {
            const idx = i - warmup;
            dts[idx] = t1 -% t0;
            classes[idx] = cls;
        }
    }
    return computePooledP95Welch(dts, pooled, classes);
}

fn benchMlKemDecaps(allocator: std.mem.Allocator, rng: *u64, sink: *volatile u64) !KernelStats {
    const warmup: usize = 200;
    const trials: usize = 2000;
    const dts = try allocator.alloc(u64, trials);
    defer allocator.free(dts);
    const pooled = try allocator.alloc(u64, trials);
    defer allocator.free(pooled);
    const classes = try allocator.alloc(u8, trials);
    defer allocator.free(classes);

    var d_seed: [32]u8 = undefined;
    var z_seed: [32]u8 = undefined;
    var m_seed: [32]u8 = undefined;
    for (0..32) |idx| {
        d_seed[idx] = @intCast(idx +% 1);
        z_seed[idx] = @intCast(idx +% 33);
        m_seed[idx] = @intCast(idx +% 65);
    }

    var ek: [1184]u8 = undefined;
    var dk: [2400]u8 = undefined;
    if (pm_mlkem768_keygen(&d_seed, &z_seed, &ek, &dk) != 0) {
        return error.KeygenFailed;
    }

    var ct_ok: [1088]u8 align(64) = undefined;
    var ss_enc: [32]u8 align(64) = undefined;
    if (pm_mlkem768_encaps(&ek, &m_seed, &ct_ok, &ss_enc) != 0) {
        return error.EncapsFailed;
    }

    var ct_bad: [1088]u8 align(64) = ct_ok;
    ct_bad[500] ^= 0x01;

    var ss_ok: [32]u8 align(64) = undefined;
    var ss_bad: [32]u8 align(64) = undefined;
    if (pm_mlkem768_decaps(&dk, &ct_ok, &ss_ok) != 0) {
        return error.DecapsOkFailed;
    }
    if (pm_mlkem768_decaps(&dk, &ct_bad, &ss_bad) != 0) {
        return error.DecapsBadFailed;
    }
    if (!std.mem.eql(u8, &ss_ok, &ss_enc)) {
        return error.SharedSecretMismatch;
    }
    if (std.mem.eql(u8, &ss_ok, &ss_bad)) {
        return error.ImplicitRejectionDidNotDiffer;
    }

    var work_ct: [1088]u8 align(64) = undefined;
    var ss_out: [32]u8 align(64) = undefined;

    var i: usize = 0;
    while (i < warmup + trials) : (i += 1) {
        const cls: u8 = @intCast(xorshift64(rng) & 1);
        const mask: u8 = @as(u8, 0) -% cls;
        const inv_mask: u8 = ~mask;
        var k: usize = 0;
        while (k < 1088) : (k += 1) {
            work_ct[k] = (ct_ok[k] & inv_mask) | (ct_bad[k] & mask);
        }

        const t0 = readCycles();
        const rc = pm_mlkem768_decaps(&dk, &work_ct, &ss_out);
        const t1 = readCycles();
        sink.* ^= @as(u64, @bitCast(@as(i64, rc))) ^ @as(u64, ss_out[0]) ^ @as(u64, ss_out[31]);

        if (i >= warmup) {
            const idx = i - warmup;
            dts[idx] = t1 -% t0;
            classes[idx] = cls;
        }
    }
    return computePooledP95Welch(dts, pooled, classes);
}

fn printKernel(stdout: anytype, name: []const u8, s: KernelStats) !void {
    try stdout.print(
        "dudect_kernel={s} n0={d} n1={d} mean0={d:.2} mean1={d:.2} cutoff_p95={d} t={d:.3}\n",
        .{ name, s.n0, s.n1, s.mean0, s.mean1, s.cutoff_p95, s.t_abs },
    );
}

pub fn main() !void {
    var gpa = std.heap.GeneralPurposeAllocator(.{}){};
    defer _ = gpa.deinit();
    const allocator = gpa.allocator();

    var stdout_buf: [1024]u8 = undefined;
    var stdout_writer = std.fs.File.stdout().writer(&stdout_buf);
    const stdout = &stdout_writer.interface;

    var rng: u64 = 0x9E3779B97F4A7C15;
    var sink_val: u64 = 0;
    const sink: *volatile u64 = &sink_val;

    const s_m61 = try benchM61Mul(allocator, &rng, sink);
    const s_eq = try benchCtEqual(allocator, &rng, sink);
    const s_kem = try benchMlKemDecaps(allocator, &rng, sink);

    try printKernel(stdout, "pm_m61_mul", s_m61);
    try printKernel(stdout, "pm_ct_equal", s_eq);
    try printKernel(stdout, "pm_mlkem768_decaps", s_kem);

    const max_t = @max(s_m61.t_abs, @max(s_eq.t_abs, s_kem.t_abs));
    try stdout.print("dudect_welch_t={d:.3} limit=4.500\n", .{max_t});
    try stdout.flush();

    if (!s_m61.ok or !s_eq.ok or !s_kem.ok or max_t >= 4.500) {
        std.process.exit(1);
    }
}
ZIGEOF

zig build-exe -OReleaseFast --cache-dir "${TMP_CACHE}" "${TMP_ZIG}" "${ROOT_DIR}/crypto-zig/zig-out/lib/libpm_crypto.a" -femit-bin="${TMP_BIN}"
"${TMP_BIN}"

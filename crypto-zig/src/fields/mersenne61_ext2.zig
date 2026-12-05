const std = @import("std");

pub const P61: u64 = 0x1FFFFFFFFFFFFFFF;

pub const Ext2 = extern struct {
    c0: u64,
    c1: u64,
};

pub const ZERO = Ext2{ .c0 = 0, .c1 = 0 };
pub const ONE = Ext2{ .c0 = 1, .c1 = 0 };
pub const OMEGA_62 = Ext2{ .c0 = 1649274078120318132, .c1 = 1985410294053884626 };

extern fn pm_fiat_m61_ext2_mul(out_c0: *u64, out_c1: *u64, a0: u64, a1: u64, b0: u64, b1: u64) void;
extern fn pm_fiat_m61_ext2_sqr(out_c0: *u64, out_c1: *u64, a0: u64, a1: u64) void;

inline fn m61ReduceU64(x: u64) u64 {
    const s1: u64 = (x & P61) + (x >> 61);
    const carry: u64 = (s1 + 1) >> 61;
    return (s1 + carry) & P61;
}

inline fn m61ReduceU128(x: u128) u64 {
    const s1: u128 = (x & @as(u128, P61)) + (x >> 61);
    const s2: u64 = @truncate((s1 & @as(u128, P61)) + (s1 >> 61));
    const carry: u64 = (s2 + 1) >> 61;
    return (s2 + carry) & P61;
}

inline fn m61Add(a: u64, b: u64) u64 {
    return m61ReduceU64(m61ReduceU64(a) + m61ReduceU64(b));
}

inline fn m61Sub(a: u64, b: u64) u64 {
    return m61ReduceU64(m61ReduceU64(a) + P61 - m61ReduceU64(b));
}

inline fn m61Mul(a: u64, b: u64) u64 {
    return m61ReduceU128(@as(u128, m61ReduceU64(a)) * @as(u128, m61ReduceU64(b)));
}

inline fn m61SqrN(x: u64, comptime n: usize) u64 {
    var acc: u64 = x;
    comptime var idx: usize = 0;
    inline while (idx < n) : (idx += 1) {
        acc = m61Mul(acc, acc);
    }
    return acc;
}

pub fn m61Inv(x_in: u64) u64 {
    const x: u64 = m61ReduceU64(x_in);
    const x2: u64 = m61Mul(m61SqrN(x, 1), x);
    const x3: u64 = m61Mul(m61SqrN(x2, 1), x);
    const x6: u64 = m61Mul(m61SqrN(x3, 3), x3);
    const x7: u64 = m61Mul(m61SqrN(x6, 1), x);
    const x14: u64 = m61Mul(m61SqrN(x7, 7), x7);
    const x28: u64 = m61Mul(m61SqrN(x14, 14), x14);
    const x29: u64 = m61Mul(m61SqrN(x28, 1), x);
    const x58: u64 = m61Mul(m61SqrN(x29, 29), x29);
    const x59: u64 = m61Mul(m61SqrN(x58, 1), x);
    return m61Mul(m61SqrN(x59, 2), x);
}

pub fn add(a: Ext2, b: Ext2) Ext2 {
    return Ext2{
        .c0 = m61Add(a.c0, b.c0),
        .c1 = m61Add(a.c1, b.c1),
    };
}

pub fn sub(a: Ext2, b: Ext2) Ext2 {
    return Ext2{
        .c0 = m61Sub(a.c0, b.c0),
        .c1 = m61Sub(a.c1, b.c1),
    };
}

pub fn neg(a: Ext2) Ext2 {
    return Ext2{
        .c0 = m61Sub(0, a.c0),
        .c1 = m61Sub(0, a.c1),
    };
}

pub fn mul(a: Ext2, b: Ext2) Ext2 {
    var out0: u64 = 0;
    var out1: u64 = 0;
    pm_fiat_m61_ext2_mul(&out0, &out1, a.c0, a.c1, b.c0, b.c1);
    return Ext2{ .c0 = out0, .c1 = out1 };
}

pub fn sqr(a: Ext2) Ext2 {
    var out0: u64 = 0;
    var out1: u64 = 0;
    pm_fiat_m61_ext2_sqr(&out0, &out1, a.c0, a.c1);
    return Ext2{ .c0 = out0, .c1 = out1 };
}

pub fn scale(s: u64, a: Ext2) Ext2 {
    const sr: u64 = m61ReduceU64(s);
    return Ext2{
        .c0 = m61Mul(sr, a.c0),
        .c1 = m61Mul(sr, a.c1),
    };
}

pub fn inv(a: Ext2) Ext2 {
    const a0: u64 = m61ReduceU64(a.c0);
    const a1: u64 = m61ReduceU64(a.c1);
    const norm: u64 = m61Add(m61Mul(a0, a0), m61Mul(a1, a1));
    const inv_norm: u64 = m61Inv(norm);
    return Ext2{
        .c0 = m61Mul(a0, inv_norm),
        .c1 = m61Mul(m61Sub(0, a1), inv_norm),
    };
}

pub fn pow2(base: Ext2, squarings: u32) Ext2 {
    var acc: Ext2 = base;
    var idx: u32 = 0;
    while (idx < squarings) : (idx += 1) {
        acc = sqr(acc);
    }
    return acc;
}

pub fn primitiveRoot(log2_n: u32) Ext2 {
    return pow2(OMEGA_62, 62 - log2_n);
}

fn bitReversePermute(buf: []Ext2, log2_n: u32) void {
    const n: usize = buf.len;
    const ShiftT = std.math.Log2Int(usize);
    var idx: usize = 0;
    while (idx < n) : (idx += 1) {
        var rev: usize = 0;
        var bit: u32 = 0;
        while (bit < log2_n) : (bit += 1) {
            const sh: ShiftT = @intCast(bit);
            rev = (rev << 1) | ((idx >> sh) & 1);
        }
        if (idx < rev) {
            const tmp: Ext2 = buf[idx];
            buf[idx] = buf[rev];
            buf[rev] = tmp;
        }
    }
}

fn nttCore(buf: []Ext2, inverse: bool) i32 {
    const n: usize = buf.len;
    if (n < 2 or (n & (n - 1)) != 0) {
        return -1;
    }
    var log2_n: u32 = 0;
    var tmp_n: usize = n;
    while (tmp_n > 1) : (tmp_n >>= 1) {
        log2_n += 1;
    }
    if (log2_n > 62) {
        return -1;
    }
    bitReversePermute(buf, log2_n);
    var stage_log: u32 = 1;
    var len: usize = 2;
    while (len <= n) : ({
        len <<= 1;
        stage_log += 1;
    }) {
        const half: usize = len >> 1;
        const root_fwd: Ext2 = primitiveRoot(stage_log);
        const wlen: Ext2 = if (inverse) inv(root_fwd) else root_fwd;
        var start: usize = 0;
        while (start < n) : (start += len) {
            var w_cur: Ext2 = ONE;
            var j: usize = 0;
            while (j < half) : (j += 1) {
                const ev: Ext2 = buf[start + j];
                const od: Ext2 = mul(buf[start + j + half], w_cur);
                buf[start + j] = add(ev, od);
                buf[start + j + half] = sub(ev, od);
                w_cur = mul(w_cur, wlen);
            }
        }
    }
    if (inverse) {
        const inv_n: u64 = m61Inv(@as(u64, @intCast(n)));
        for (buf) |*elem| {
            elem.* = scale(inv_n, elem.*);
        }
    }
    return 0;
}

pub export fn pm_m61e2_add(out_val: *Ext2, a: *const Ext2, b: *const Ext2) void {
    out_val.* = add(a.*, b.*);
}

pub export fn pm_m61e2_sub(out_val: *Ext2, a: *const Ext2, b: *const Ext2) void {
    out_val.* = sub(a.*, b.*);
}

pub export fn pm_m61e2_mul(out_val: *Ext2, a: *const Ext2, b: *const Ext2) void {
    out_val.* = mul(a.*, b.*);
}

pub export fn pm_m61e2_sqr(out_val: *Ext2, a: *const Ext2) void {
    out_val.* = sqr(a.*);
}

pub export fn pm_m61e2_inv(out_val: *Ext2, a: *const Ext2) void {
    out_val.* = inv(a.*);
}

pub export fn pm_m61e2_ntt_forward(data_ptr: [*]Ext2, len: usize) i32 {
    return nttCore(data_ptr[0..len], false);
}

pub export fn pm_m61e2_ntt_inverse(data_ptr: [*]Ext2, len: usize) i32 {
    return nttCore(data_ptr[0..len], true);
}

test "mersenne61_ext2_golden_roots_and_inv" {
    const half_ord = pow2(OMEGA_62, 61);
    const full_ord = pow2(OMEGA_62, 62);
    try std.testing.expectEqual(Ext2{ .c0 = P61 - 1, .c1 = 0 }, half_ord);
    try std.testing.expectEqual(ONE, full_ord);
    try std.testing.expectEqual(Ext2{ .c0 = 0, .c1 = 1 }, primitiveRoot(2));
    try std.testing.expectEqual(Ext2{ .c0 = 1693317751237720973, .c1 = 2283815672160731785 }, primitiveRoot(4));
    try std.testing.expectEqual(Ext2{ .c0 = 1135010179550657018, .c1 = 118610923908213439 }, primitiveRoot(8));
    try std.testing.expectEqual(Ext2{ .c0 = 1644497888073855863, .c1 = 2070866948749067531 }, primitiveRoot(12));
    try std.testing.expectEqual(Ext2{ .c0 = 148308800776266558, .c1 = 1790105998194118601 }, primitiveRoot(16));
    try std.testing.expectEqual(Ext2{ .c0 = 2012373484684548776, .c1 = 1762625266934443452 }, primitiveRoot(20));

    const sample = Ext2{ .c0 = 1234567890123456789, .c1 = 987654321098765432 };
    try std.testing.expectEqual(ONE, mul(sample, inv(sample)));
    try std.testing.expectEqual(mul(sample, sample), sqr(sample));
}

test "mersenne61_ext2_radix2_ntt_roundtrip_256" {
    var orig: [256]Ext2 = undefined;
    var work: [256]Ext2 = undefined;
    for (0..256) |idx| {
        const v = Ext2{
            .c0 = (@as(u64, @intCast(idx)) * 17 + 3) % P61,
            .c1 = (@as(u64, @intCast(idx)) * 31 + 5) % P61,
        };
        orig[idx] = v;
        work[idx] = v;
    }
    try std.testing.expectEqual(@as(i32, 0), pm_m61e2_ntt_forward(&work, work.len));
    try std.testing.expectEqual(@as(i32, 0), pm_m61e2_ntt_inverse(&work, work.len));
    for (0..256) |idx| {
        try std.testing.expectEqual(orig[idx], work[idx]);
    }
}

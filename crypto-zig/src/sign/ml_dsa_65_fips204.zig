const std = @import("std");

pub const Q: i32 = 8380417;
const QINV: i32 = 58728449;
const F_MONT: i32 = 41978;
const K_DIM: usize = 6;
const L_DIM: usize = 5;
const ETA: i32 = 4;
const TAU: usize = 49;
const BETA: i32 = 196;
const GAMMA1: i32 = 1 << 19;
const GAMMA2: i32 = 261888;
const OMEGA: usize = 55;
const D_DROP: u5 = 13;
const C_TILDE_LEN: usize = 48;

pub const PK_BYTES: usize = 1952;
pub const SK_BYTES: usize = 4032;
pub const SIG_BYTES: usize = 3309;

const KECCAK_RC = [24]u64{
    0x0000000000000001, 0x0000000000008082, 0x800000000000808a, 0x8000000080008000,
    0x000000000000808b, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008a, 0x0000000000000088, 0x0000000080008009, 0x000000008000000a,
    0x000000008000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800a, 0x800000008000000a,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
};

const KECCAK_RHO = [25]u6{
    0,  1,  62, 28, 27,
    36, 44, 6,  55, 20,
    3,  10, 43, 25, 39,
    41, 45, 15, 21, 8,
    18, 2,  61, 56, 14,
};

fn rotl64Var(x: u64, n: u6) u64 {
    if (n == 0) {
        return x;
    }
    const rn: u6 = @intCast(64 - @as(u7, n));
    return (x << n) | (x >> rn);
}

fn keccakF1600(st: *[25]u64) void {
    for (KECCAK_RC) |rc| {
        var c_arr: [5]u64 = undefined;
        for (0..5) |x| {
            c_arr[x] = st[x] ^ st[x + 5] ^ st[x + 10] ^ st[x + 15] ^ st[x + 20];
        }
        var d_arr: [5]u64 = undefined;
        for (0..5) |x| {
            const xm1: usize = (x + 4) % 5;
            const xp1: usize = (x + 1) % 5;
            d_arr[x] = c_arr[xm1] ^ rotl64Var(c_arr[xp1], 1);
        }
        for (0..5) |x| {
            for (0..5) |y| {
                st[x + 5 * y] ^= d_arr[x];
            }
        }
        var b_arr: [25]u64 = undefined;
        for (0..5) |x| {
            for (0..5) |y| {
                const idx: usize = x + 5 * y;
                const nx: usize = y;
                const ny: usize = (2 * x + 3 * y) % 5;
                b_arr[nx + 5 * ny] = rotl64Var(st[idx], KECCAK_RHO[idx]);
            }
        }
        for (0..5) |y| {
            for (0..5) |x| {
                const idx: usize = x + 5 * y;
                const idx1: usize = ((x + 1) % 5) + 5 * y;
                const idx2: usize = ((x + 2) % 5) + 5 * y;
                st[idx] = b_arr[idx] ^ ((~b_arr[idx1]) & b_arr[idx2]);
            }
        }
        st[0] ^= rc;
    }
}

const ShakeXof = struct {
    st: [25]u64,
    block: [168]u8,
    pos: usize,
    rate: usize,

    fn init(rate: usize) ShakeXof {
        return ShakeXof{
            .st = [_]u64{0} ** 25,
            .block = [_]u8{0} ** 168,
            .pos = 0,
            .rate = rate,
        };
    }

    fn absorbBlock(self: *ShakeXof) void {
        const lanes: usize = self.rate >> 3;
        for (0..lanes) |idx| {
            self.st[idx] ^= std.mem.readInt(u64, self.block[idx * 8 ..][0..8], .little);
        }
        keccakF1600(&self.st);
        self.pos = 0;
    }

    fn absorb(self: *ShakeXof, data: []const u8) void {
        var off: usize = 0;
        while (off < data.len) {
            const take: usize = @min(self.rate - self.pos, data.len - off);
            @memcpy(self.block[self.pos .. self.pos + take], data[off .. off + take]);
            self.pos += take;
            off += take;
            if (self.pos == self.rate) {
                self.absorbBlock();
            }
        }
    }

    fn finalize(self: *ShakeXof) void {
        @memset(self.block[self.pos..self.rate], 0);
        self.block[self.pos] ^= 0x1F;
        self.block[self.rate - 1] ^= 0x80;
        self.absorbBlock();
        self.extractBlock();
    }

    fn extractBlock(self: *ShakeXof) void {
        const lanes: usize = self.rate >> 3;
        for (0..lanes) |idx| {
            std.mem.writeInt(u64, self.block[idx * 8 ..][0..8], self.st[idx], .little);
        }
        self.pos = 0;
    }

    fn squeezeByte(self: *ShakeXof) u8 {
        if (self.pos >= self.rate) {
            keccakF1600(&self.st);
            self.extractBlock();
        }
        const b: u8 = self.block[self.pos];
        self.pos += 1;
        return b;
    }

    fn squeeze(self: *ShakeXof, out: []u8) void {
        for (out) |*dst| {
            dst.* = self.squeezeByte();
        }
    }

    fn zeroize(self: *ShakeXof) void {
        secureZeroU64(&self.st);
        secureZeroBytes(&self.block);
        @as(*volatile usize, &self.pos).* = 0;
    }
};

pub fn secureZeroBytes(buf: []u8) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u8, &buf[i]).* = 0;
    }
}

pub fn secureZeroU64(buf: []u64) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u64, &buf[i]).* = 0;
    }
}

pub fn secureZeroI32(buf: []i32) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile i32, &buf[i]).* = 0;
    }
}

const ZETAS_MONT: [256]i32 = blk: {
    @setEvalBranchQuota(200_000);
    var table: [256]i32 = [_]i32{0} ** 256;
    const q_u64: u64 = 8380417;
    const r_mod_q: u64 = (1 << 32) % q_u64;
    var k: usize = 1;
    while (k < 256) : (k += 1) {
        const rev: u8 = @bitReverse(@as(u8, @intCast(k)));
        var res: u64 = 1;
        var base: u64 = 1753;
        var exp: u8 = rev;
        while (exp > 0) : (exp >>= 1) {
            if ((exp & 1) != 0) {
                res = (res * base) % q_u64;
            }
            base = (base * base) % q_u64;
        }
        const val: u64 = (res * r_mod_q) % q_u64;
        if (val > (q_u64 - 1) / 2) {
            table[k] = @as(i32, @intCast(val)) - Q;
        } else {
            table[k] = @as(i32, @intCast(val));
        }
    }
    break :blk table;
};

comptime {
    if (ZETAS_MONT[1] != 25847 or ZETAS_MONT[2] != -2608894 or ZETAS_MONT[7] != 466468) {
        @compileError("ZETAS_MONT mismatch");
    }
}

inline fn montReduce(a: i64) i32 {
    const t_u32: u32 = @truncate(@as(u64, @bitCast(a)));
    const t: i32 = @bitCast(t_u32 *% @as(u32, @bitCast(QINV)));
    const prod: i64 = @as(i64, t) * @as(i64, Q);
    return @intCast((a - prod) >> 32);
}

inline fn reduce32(a: i32) i32 {
    const t: i32 = (a + (1 << 22)) >> 23;
    return a - t * Q;
}

inline fn caddq(a: i32) i32 {
    return a + ((a >> 31) & Q);
}

inline fn freeze(a: i32) i32 {
    return caddq(reduce32(a));
}

inline fn centerQ(a: i32) i32 {
    const r: i32 = freeze(a);
    const over: i32 = (((Q - 1) >> 1) - r) >> 31;
    return r - (over & Q);
}

inline fn absI32(a: i32) i32 {
    const mask: i32 = a >> 31;
    return (a ^ mask) - mask;
}

const Poly = [256]i32;

fn ntt(a: *Poly) void {
    var k: usize = 0;
    var len: usize = 128;
    while (len >= 1) : (len >>= 1) {
        var start: usize = 0;
        while (start < 256) : (start += 2 * len) {
            k += 1;
            const zeta: i64 = ZETAS_MONT[k];
            for (start .. start + len) |j| {
                const t: i32 = montReduce(zeta * @as(i64, a[j + len]));
                a[j + len] = a[j] - t;
                a[j] = a[j] + t;
            }
        }
    }
}

fn invNttToMont(a: *Poly) void {
    for (0..256) |idx| {
        a[idx] = reduce32(a[idx]);
    }
    var k: usize = 256;
    var len: usize = 1;
    while (len < 256) : (len <<= 1) {
        var start: usize = 0;
        while (start < 256) : (start += 2 * len) {
            k -= 1;
            const zeta: i64 = -@as(i64, ZETAS_MONT[k]);
            for (start .. start + len) |j| {
                const t: i32 = a[j];
                a[j] = t + a[j + len];
                a[j + len] = montReduce(zeta * @as(i64, t - a[j + len]));
            }
        }
    }
    for (0..256) |j| {
        a[j] = montReduce(@as(i64, F_MONT) * @as(i64, a[j]));
    }
}

fn polyPointwiseAcc(acc: *Poly, a: *const Poly, b: *const Poly) void {
    for (0..256) |idx| {
        acc[idx] += montReduce(@as(i64, a[idx]) * @as(i64, b[idx]));
    }
}

fn polyPointwiseMul(out: *Poly, a: *const Poly, b: *const Poly) void {
    for (0..256) |idx| {
        out[idx] = montReduce(@as(i64, a[idx]) * @as(i64, b[idx]));
    }
}

fn power2Round(r: i32) struct { r1: i32, r0: i32 } {
    const r1: i32 = (r + (1 << (D_DROP - 1)) - 1) >> D_DROP;
    const r0: i32 = r - (r1 << D_DROP);
    return .{ .r1 = r1, .r0 = r0 };
}

fn decompose(r: i32) struct { r1: i32, r0: i32 } {
    var a1: i32 = (r + 127) >> 7;
    a1 = (a1 * 1025 + (1 << 21)) >> 22;
    a1 &= 15;
    var a0: i32 = r - a1 * 2 * GAMMA2;
    a0 -= ((((Q - 1) >> 1) - a0) >> 31) & Q;
    return .{ .r1 = a1, .r0 = a0 };
}

fn makeHint(a0: i32, a1: i32) u8 {
    if (a0 > GAMMA2 or a0 < -GAMMA2 or (a0 == -GAMMA2 and a1 != 0)) {
        return 1;
    }
    return 0;
}

fn useHint(h: u8, r: i32) i32 {
    const d = decompose(r);
    if (h == 0) {
        return d.r1;
    }
    if (d.r0 > 0) {
        return (d.r1 + 1) & 15;
    }
    return (d.r1 - 1) & 15;
}

fn rejNttPoly(out: *Poly, rho: *const [32]u8, col_j: u8, row_i: u8) void {
    var xof = ShakeXof.init(168);
    xof.absorb(rho);
    const suffix = [2]u8{ col_j, row_i };
    xof.absorb(&suffix);
    xof.finalize();
    var ctr: usize = 0;
    while (ctr < 256) {
        const b0: u32 = xof.squeezeByte();
        const b1: u32 = xof.squeezeByte();
        const b2: u32 = xof.squeezeByte() & 0x7F;
        const val: i32 = @intCast(b0 | (b1 << 8) | (b2 << 16));
        if (val < Q) {
            out[ctr] = val;
            ctr += 1;
        }
    }
}

fn rejBoundedPoly(out: *Poly, rho_prime: *const [64]u8, nonce: u16) void {
    var xof = ShakeXof.init(136);
    defer xof.zeroize();
    xof.absorb(rho_prime);
    var nb: [2]u8 = undefined;
    defer secureZeroBytes(&nb);
    std.mem.writeInt(u16, &nb, nonce, .little);
    xof.absorb(&nb);
    xof.finalize();
    var ctr: usize = 0;
    while (ctr < 256) {
        const b: u8 = xof.squeezeByte();
        const z0: u8 = b & 0x0F;
        const z1: u8 = b >> 4;
        if (z0 < 9) {
            out[ctr] = ETA - @as(i32, z0);
            ctr += 1;
        }
        if (z1 < 9 and ctr < 256) {
            out[ctr] = ETA - @as(i32, z1);
            ctr += 1;
        }
    }
}

fn sampleInBall(out: *Poly, c_tilde: *const [C_TILDE_LEN]u8) void {
    @memset(out, 0);
    var xof = ShakeXof.init(136);
    xof.absorb(c_tilde);
    xof.finalize();
    var sign_bytes: [8]u8 = undefined;
    xof.squeeze(&sign_bytes);
    var signs: u64 = std.mem.readInt(u64, &sign_bytes, .little);
    for (256 - TAU .. 256) |i| {
        var j: usize = xof.squeezeByte();
        while (j > i) {
            j = xof.squeezeByte();
        }
        out[i] = out[j];
        out[j] = 1 - 2 * @as(i32, @intCast(signs & 1));
        signs >>= 1;
    }
}

fn expandMaskPoly(out: *Poly, rho_pp: *const [64]u8, mu_idx: u16) void {
    var xof = ShakeXof.init(136);
    defer xof.zeroize();
    xof.absorb(rho_pp);
    var nb: [2]u8 = undefined;
    defer secureZeroBytes(&nb);
    std.mem.writeInt(u16, &nb, mu_idx, .little);
    xof.absorb(&nb);
    xof.finalize();
    var buf: [640]u8 = undefined;
    defer secureZeroBytes(&buf);
    xof.squeeze(&buf);
    unpackZ(out, &buf);
}

fn packT1(out: *[320]u8, p: *const Poly) void {
    for (0..64) |i| {
        const c0: u64 = @intCast(p[4 * i] & 0x3FF);
        const c1: u64 = @intCast(p[4 * i + 1] & 0x3FF);
        const c2: u64 = @intCast(p[4 * i + 2] & 0x3FF);
        const c3: u64 = @intCast(p[4 * i + 3] & 0x3FF);
        const v: u64 = c0 | (c1 << 10) | (c2 << 20) | (c3 << 30);
        for (0..5) |b| {
            const sh: u6 = @intCast(b * 8);
            out[5 * i + b] = @truncate(v >> sh);
        }
    }
}

fn unpackT1(out: *Poly, buf: *const [320]u8) void {
    for (0..64) |i| {
        var v: u64 = 0;
        for (0..5) |b| {
            const sh: u6 = @intCast(b * 8);
            v |= @as(u64, buf[5 * i + b]) << sh;
        }
        for (0..4) |j| {
            const sh: u6 = @intCast(j * 10);
            out[4 * i + j] = @intCast((v >> sh) & 0x3FF);
        }
    }
}

fn packT0(out: *[416]u8, p: *const Poly) void {
    const base: i32 = 1 << (D_DROP - 1);
    for (0..32) |i| {
        var v: u128 = 0;
        for (0..8) |j| {
            const c: u128 = @intCast((base - p[8 * i + j]) & 0x1FFF);
            const sh: u7 = @intCast(j * 13);
            v |= c << sh;
        }
        for (0..13) |b| {
            const sh: u7 = @intCast(b * 8);
            out[13 * i + b] = @truncate(v >> sh);
        }
    }
}

fn unpackT0(out: *Poly, buf: *const [416]u8) void {
    const base: i32 = 1 << (D_DROP - 1);
    for (0..32) |i| {
        var v: u128 = 0;
        for (0..13) |b| {
            const sh: u7 = @intCast(b * 8);
            v |= @as(u128, buf[13 * i + b]) << sh;
        }
        for (0..8) |j| {
            const sh: u7 = @intCast(j * 13);
            out[8 * i + j] = base - @as(i32, @intCast((v >> sh) & 0x1FFF));
        }
    }
}

fn packEta4(out: *[128]u8, p: *const Poly) void {
    for (0..128) |i| {
        const c0: u8 = @intCast(ETA - p[2 * i]);
        const c1: u8 = @intCast(ETA - p[2 * i + 1]);
        out[i] = (c0 & 0x0F) | ((c1 & 0x0F) << 4);
    }
}

fn unpackEta4(out: *Poly, buf: *const [128]u8) void {
    for (0..128) |i| {
        const b: u8 = buf[i];
        out[2 * i] = ETA - @as(i32, b & 0x0F);
        out[2 * i + 1] = ETA - @as(i32, b >> 4);
    }
}

fn packZ(out: *[640]u8, p: *const Poly) void {
    for (0..64) |i| {
        var v: u128 = 0;
        for (0..4) |j| {
            const c: u128 = @intCast((GAMMA1 - p[4 * i + j]) & 0xFFFFF);
            const sh: u7 = @intCast(j * 20);
            v |= c << sh;
        }
        for (0..10) |b| {
            const sh: u7 = @intCast(b * 8);
            out[10 * i + b] = @truncate(v >> sh);
        }
    }
}

fn unpackZ(out: *Poly, buf: *const [640]u8) void {
    for (0..64) |i| {
        var v: u128 = 0;
        for (0..10) |b| {
            const sh: u7 = @intCast(b * 8);
            v |= @as(u128, buf[10 * i + b]) << sh;
        }
        for (0..4) |j| {
            const sh: u7 = @intCast(j * 20);
            out[4 * i + j] = GAMMA1 - @as(i32, @intCast((v >> sh) & 0xFFFFF));
        }
    }
}

fn packW1(out: *[128]u8, p: *const Poly) void {
    for (0..128) |i| {
        const c0: u8 = @intCast(p[2 * i] & 0x0F);
        const c1: u8 = @intCast(p[2 * i + 1] & 0x0F);
        out[i] = c0 | (c1 << 4);
    }
}

fn polyChkNorm(p: *const Poly, bound: i32) bool {
    var bad: i32 = 0;
    for (0..256) |idx| {
        const a: i32 = absI32(p[idx]);
        bad |= (bound - 1 - a) >> 31;
    }
    return bad != 0;
}

pub fn keygenInternal(out_pk: *[PK_BYTES]u8, out_sk: *[SK_BYTES]u8, xi: *const [32]u8) void {
    var seed_exp: [128]u8 = undefined;
    defer secureZeroBytes(&seed_exp);
    var xof = ShakeXof.init(136);
    defer xof.zeroize();
    xof.absorb(xi);
    const domain = [2]u8{ K_DIM, L_DIM };
    xof.absorb(&domain);
    xof.finalize();
    xof.squeeze(&seed_exp);

    const rho = seed_exp[0..32];
    const rho_prime = seed_exp[32..96];
    const k_key = seed_exp[96..128];

    var s1: [L_DIM]Poly = undefined;
    defer {
        for (&s1) |*p| secureZeroI32(p);
    }
    var s1_hat: [L_DIM]Poly = undefined;
    defer {
        for (&s1_hat) |*p| secureZeroI32(p);
    }
    for (0..L_DIM) |j| {
        rejBoundedPoly(&s1[j], rho_prime, @intCast(j));
        s1_hat[j] = s1[j];
        ntt(&s1_hat[j]);
    }

    var s2: [K_DIM]Poly = undefined;
    defer {
        for (&s2) |*p| secureZeroI32(p);
    }
    for (0..K_DIM) |i| {
        rejBoundedPoly(&s2[i], rho_prime, @intCast(L_DIM + i));
    }

    @memcpy(out_pk[0..32], rho);
    var t0_vec: [K_DIM]Poly = undefined;
    defer {
        for (&t0_vec) |*p| secureZeroI32(p);
    }
    var a_ij: Poly = undefined;
    for (0..K_DIM) |i| {
        var acc: Poly = [_]i32{0} ** 256;
        defer secureZeroI32(&acc);
        for (0..L_DIM) |j| {
            rejNttPoly(&a_ij, rho, @intCast(j), @intCast(i));
            polyPointwiseAcc(&acc, &a_ij, &s1_hat[j]);
        }
        invNttToMont(&acc);
        var t1_i: Poly = undefined;
        defer secureZeroI32(&t1_i);
        for (0..256) |c| {
            const tv: i32 = freeze(acc[c] + s2[i][c]);
            const pr = power2Round(tv);
            t1_i[c] = pr.r1;
            t0_vec[i][c] = pr.r0;
        }
        packT1(out_pk[32 + 320 * i ..][0..320], &t1_i);
    }

    var tr: [64]u8 = undefined;
    var xof_tr = ShakeXof.init(136);
    xof_tr.absorb(out_pk);
    xof_tr.finalize();
    xof_tr.squeeze(&tr);

    @memcpy(out_sk[0..32], rho);
    @memcpy(out_sk[32..64], k_key);
    @memcpy(out_sk[64..128], &tr);
    var off: usize = 128;
    for (0..L_DIM) |j| {
        packEta4(out_sk[off..][0..128], &s1[j]);
        off += 128;
    }
    for (0..K_DIM) |i| {
        packEta4(out_sk[off..][0..128], &s2[i]);
        off += 128;
    }
    for (0..K_DIM) |i| {
        packT0(out_sk[off..][0..416], &t0_vec[i]);
        off += 416;
    }
}

pub fn signInternal(out_sig: *[SIG_BYTES]u8, sk: *const [SK_BYTES]u8, m_prefix: []const u8, msg: []const u8, rnd: *const [32]u8) void {
    const rho = sk[0..32];
    const k_key = sk[32..64];
    const tr = sk[64..128];

    var off: usize = 128;
    var s1_hat: [L_DIM]Poly = undefined;
    defer {
        for (&s1_hat) |*p| secureZeroI32(p);
    }
    for (0..L_DIM) |j| {
        unpackEta4(&s1_hat[j], sk[off..][0..128]);
        ntt(&s1_hat[j]);
        off += 128;
    }
    var s2_hat: [K_DIM]Poly = undefined;
    defer {
        for (&s2_hat) |*p| secureZeroI32(p);
    }
    for (0..K_DIM) |i| {
        unpackEta4(&s2_hat[i], sk[off..][0..128]);
        ntt(&s2_hat[i]);
        off += 128;
    }
    var t0_hat: [K_DIM]Poly = undefined;
    defer {
        for (&t0_hat) |*p| secureZeroI32(p);
    }
    for (0..K_DIM) |i| {
        unpackT0(&t0_hat[i], sk[off..][0..416]);
        ntt(&t0_hat[i]);
        off += 416;
    }

    var mu: [64]u8 = undefined;
    defer secureZeroBytes(&mu);
    var xof_mu = ShakeXof.init(136);
    defer xof_mu.zeroize();
    xof_mu.absorb(tr);
    xof_mu.absorb(m_prefix);
    xof_mu.absorb(msg);
    xof_mu.finalize();
    xof_mu.squeeze(&mu);

    var rho_pp: [64]u8 = undefined;
    defer secureZeroBytes(&rho_pp);
    var xof_rpp = ShakeXof.init(136);
    defer xof_rpp.zeroize();
    xof_rpp.absorb(k_key);
    xof_rpp.absorb(rnd);
    xof_rpp.absorb(&mu);
    xof_rpp.finalize();
    xof_rpp.squeeze(&rho_pp);

    var kappa: u16 = 0;
    var a_ij: Poly = undefined;
    while (true) {
        var y: [L_DIM]Poly = undefined;
        defer {
            for (&y) |*p| secureZeroI32(p);
        }
        var y_hat: [L_DIM]Poly = undefined;
        defer {
            for (&y_hat) |*p| secureZeroI32(p);
        }
        for (0..L_DIM) |j| {
            expandMaskPoly(&y[j], &rho_pp, kappa + @as(u16, @intCast(j)));
            y_hat[j] = y[j];
            ntt(&y_hat[j]);
        }
        kappa +%= @intCast(L_DIM);

        var w: [K_DIM]Poly = undefined;
        defer {
            for (&w) |*p| secureZeroI32(p);
        }
        var w1_bytes: [K_DIM * 128]u8 = undefined;
        for (0..K_DIM) |i| {
            var acc: Poly = [_]i32{0} ** 256;
            for (0..L_DIM) |j| {
                rejNttPoly(&a_ij, rho, @intCast(j), @intCast(i));
                polyPointwiseAcc(&acc, &a_ij, &y_hat[j]);
            }
            invNttToMont(&acc);
            var w1_i: Poly = undefined;
            for (0..256) |c| {
                const fv: i32 = freeze(acc[c]);
                w[i][c] = fv;
                w1_i[c] = decompose(fv).r1;
            }
            packW1(w1_bytes[i * 128 ..][0..128], &w1_i);
        }

        var c_tilde: [C_TILDE_LEN]u8 = undefined;
        var xof_c = ShakeXof.init(136);
        defer xof_c.zeroize();
        xof_c.absorb(&mu);
        xof_c.absorb(&w1_bytes);
        xof_c.finalize();
        xof_c.squeeze(&c_tilde);

        var c_hat: Poly = undefined;
        sampleInBall(&c_hat, &c_tilde);
        ntt(&c_hat);

        var z: [L_DIM]Poly = undefined;
        defer {
            for (&z) |*p| secureZeroI32(p);
        }
        var reject: bool = false;
        for (0..L_DIM) |j| {
            var cs1: Poly = undefined;
            defer secureZeroI32(&cs1);
            polyPointwiseMul(&cs1, &c_hat, &s1_hat[j]);
            invNttToMont(&cs1);
            for (0..256) |idx| {
                z[j][idx] = y[j][idx] + centerQ(cs1[idx]);
            }
            if (polyChkNorm(&z[j], GAMMA1 - BETA)) {
                reject = true;
            }
        }
        if (reject) {
            continue;
        }

        var r_minus_cs2: [K_DIM]Poly = undefined;
        defer {
            for (&r_minus_cs2) |*p| secureZeroI32(p);
        }
        var r1_vec: [K_DIM]Poly = undefined;
        defer {
            for (&r1_vec) |*p| secureZeroI32(p);
        }
        for (0..K_DIM) |i| {
            var cs2: Poly = undefined;
            defer secureZeroI32(&cs2);
            polyPointwiseMul(&cs2, &c_hat, &s2_hat[i]);
            invNttToMont(&cs2);
            var r0_poly: Poly = undefined;
            defer secureZeroI32(&r0_poly);
            for (0..256) |idx| {
                const diff: i32 = freeze(w[i][idx] - centerQ(cs2[idx]));
                r_minus_cs2[i][idx] = diff;
                const d = decompose(diff);
                r1_vec[i][idx] = d.r1;
                r0_poly[idx] = d.r0;
            }
            if (polyChkNorm(&r0_poly, GAMMA2 - BETA)) {
                reject = true;
            }
        }
        if (reject) {
            continue;
        }

        var hint_bytes: [OMEGA + K_DIM]u8 = [_]u8{0} ** (OMEGA + K_DIM);
        var hint_total: usize = 0;
        for (0..K_DIM) |i| {
            var ct0: Poly = undefined;
            defer secureZeroI32(&ct0);
            polyPointwiseMul(&ct0, &c_hat, &t0_hat[i]);
            invNttToMont(&ct0);
            for (0..256) |idx| {
                ct0[idx] = centerQ(ct0[idx]);
            }
            if (polyChkNorm(&ct0, GAMMA2)) {
                reject = true;
                break;
            }
            for (0..256) |idx| {
                const sum_mod: i32 = freeze(r_minus_cs2[i][idx] + ct0[idx]);
                const d_sum = decompose(sum_mod);
                const bit: u8 = if (d_sum.r1 != r1_vec[i][idx]) 1 else 0;
                if (bit != 0) {
                    if (hint_total >= OMEGA) {
                        reject = true;
                        break;
                    }
                    hint_bytes[hint_total] = @intCast(idx);
                    hint_total += 1;
                }
            }
            if (reject) {
                break;
            }
            hint_bytes[OMEGA + i] = @intCast(hint_total);
        }
        if (reject) {
            continue;
        }

        @memcpy(out_sig[0..C_TILDE_LEN], &c_tilde);
        var sig_off: usize = C_TILDE_LEN;
        for (0..L_DIM) |j| {
            packZ(out_sig[sig_off..][0..640], &z[j]);
            sig_off += 640;
        }
        @memcpy(out_sig[sig_off .. sig_off + OMEGA + K_DIM], &hint_bytes);
        return;
    }
}

pub fn verifyInternal(pk: *const [PK_BYTES]u8, m_prefix: []const u8, msg: []const u8, sig: *const [SIG_BYTES]u8) bool {
    const rho = pk[0..32];
    const c_tilde = sig[0..C_TILDE_LEN];

    var z_hat: [L_DIM]Poly = undefined;
    var off: usize = C_TILDE_LEN;
    for (0..L_DIM) |j| {
        unpackZ(&z_hat[j], sig[off..][0..640]);
        if (polyChkNorm(&z_hat[j], GAMMA1 - BETA)) {
            return false;
        }
        ntt(&z_hat[j]);
        off += 640;
    }

    const hint_bytes = sig[off .. off + OMEGA + K_DIM];
    var h_bits: [K_DIM][256]u8 = [_][256]u8{[_]u8{0} ** 256} ** K_DIM;
    var k_pos: usize = 0;
    for (0..K_DIM) |i| {
        const limit: usize = hint_bytes[OMEGA + i];
        if (limit < k_pos or limit > OMEGA) {
            return false;
        }
        for (k_pos..limit) |j| {
            if (j > k_pos and hint_bytes[j] <= hint_bytes[j - 1]) {
                return false;
            }
            h_bits[i][hint_bytes[j]] = 1;
        }
        k_pos = limit;
    }
    for (k_pos..OMEGA) |j| {
        if (hint_bytes[j] != 0) {
            return false;
        }
    }

    var tr: [64]u8 = undefined;
    var xof_tr = ShakeXof.init(136);
    xof_tr.absorb(pk);
    xof_tr.finalize();
    xof_tr.squeeze(&tr);

    var mu: [64]u8 = undefined;
    var xof_mu = ShakeXof.init(136);
    xof_mu.absorb(&tr);
    xof_mu.absorb(m_prefix);
    xof_mu.absorb(msg);
    xof_mu.finalize();
    xof_mu.squeeze(&mu);

    var c_hat: Poly = undefined;
    sampleInBall(&c_hat, c_tilde);
    ntt(&c_hat);

    var w1_bytes: [K_DIM * 128]u8 = undefined;
    var a_ij: Poly = undefined;
    for (0..K_DIM) |i| {
        var acc: Poly = [_]i32{0} ** 256;
        for (0..L_DIM) |j| {
            rejNttPoly(&a_ij, rho, @intCast(j), @intCast(i));
            polyPointwiseAcc(&acc, &a_ij, &z_hat[j]);
        }
        var t1_poly: Poly = undefined;
        unpackT1(&t1_poly, pk[32 + 320 * i ..][0..320]);
        for (0..256) |idx| {
            t1_poly[idx] <<= D_DROP;
        }
        ntt(&t1_poly);
        var ct1: Poly = undefined;
        polyPointwiseMul(&ct1, &c_hat, &t1_poly);
        for (0..256) |idx| {
            acc[idx] -= ct1[idx];
        }
        invNttToMont(&acc);
        var w1_i: Poly = undefined;
        for (0..256) |idx| {
            w1_i[idx] = useHint(h_bits[i][idx], freeze(acc[idx]));
        }
        packW1(w1_bytes[i * 128 ..][0..128], &w1_i);
    }

    var c_tilde_prime: [C_TILDE_LEN]u8 = undefined;
    var xof_cp = ShakeXof.init(136);
    xof_cp.absorb(&mu);
    xof_cp.absorb(&w1_bytes);
    xof_cp.finalize();
    xof_cp.squeeze(&c_tilde_prime);

    var diff: u8 = 0;
    for (0..C_TILDE_LEN) |idx| {
        diff |= c_tilde[idx] ^ c_tilde_prime[idx];
    }
    return diff == 0;
}

pub export fn pm_mldsa65_keygen(out_pk: *[PK_BYTES]u8, out_sk: *[SK_BYTES]u8, xi: *const [32]u8) void {
    keygenInternal(out_pk, out_sk, xi);
}

pub export fn pm_mldsa65_sign(
    out_sig: *[SIG_BYTES]u8,
    sk: *const [SK_BYTES]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
    rnd: *const [32]u8,
) void {
    const empty_ctx_prefix = [2]u8{ 0x00, 0x00 };
    signInternal(out_sig, sk, &empty_ctx_prefix, msg_ptr[0..msg_len], rnd);
}

pub export fn pm_mldsa65_verify(
    pk: *const [PK_BYTES]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
    sig: *const [SIG_BYTES]u8,
) i32 {
    const empty_ctx_prefix = [2]u8{ 0x00, 0x00 };
    return if (verifyInternal(pk, &empty_ctx_prefix, msg_ptr[0..msg_len], sig)) 0 else -1;
}

test "ml_dsa_65_fips204_golden_vector_and_tamper_rejection" {
    var xi: [32]u8 = undefined;
    for (0..32) |idx| {
        xi[idx] = @intCast(idx);
    }
    const rnd = [_]u8{0} ** 32;
    const msg = "planetarymesh:stage16:fips204";

    var pk: [PK_BYTES]u8 = undefined;
    var sk: [SK_BYTES]u8 = undefined;
    var sig: [SIG_BYTES]u8 = undefined;
    pm_mldsa65_keygen(&pk, &sk, &xi);
    pm_mldsa65_sign(&sig, &sk, msg.ptr, msg.len, &rnd);

    const expected_sig_head = [16]u8{
        0x37, 0x9d, 0xe3, 0xa5, 0x7d, 0xd6, 0xc4, 0xad,
        0x67, 0xdc, 0x15, 0x2d, 0x93, 0xb8, 0x2c, 0xda,
    };
    try std.testing.expectEqualSlices(u8, &expected_sig_head, sig[0..16]);
    try std.testing.expectEqual(@as(i32, 0), pm_mldsa65_verify(&pk, msg.ptr, msg.len, &sig));

    sig[100] ^= 0x01;
    try std.testing.expectEqual(@as(i32, -1), pm_mldsa65_verify(&pk, msg.ptr, msg.len, &sig));
    sig[100] ^= 0x01;

    const bad_msg = "planetarymesh:stage16:fips204x";
    try std.testing.expectEqual(@as(i32, -1), pm_mldsa65_verify(&pk, bad_msg.ptr, bad_msg.len, &sig));
}

test "ml_dsa_65_volatile_zeroization" {
    var b = [_]u8{0xA5} ** 32;
    secureZeroBytes(&b);
    for (b) |v| try std.testing.expectEqual(@as(u8, 0), v);

    var u = [_]u64{0xDEAD_BEEF_CAFE_BABE} ** 4;
    secureZeroU64(&u);
    for (u) |v| try std.testing.expectEqual(@as(u64, 0), v);

    var p = [_]i32{-12345} ** 8;
    secureZeroI32(&p);
    for (p) |v| try std.testing.expectEqual(@as(i32, 0), v);

    var xof = ShakeXof.init(136);
    xof.absorb("secret-seed-material");
    xof.finalize();
    xof.zeroize();
    for (xof.st) |v| try std.testing.expectEqual(@as(u64, 0), v);
    for (xof.block) |v| try std.testing.expectEqual(@as(u8, 0), v);
    try std.testing.expectEqual(@as(usize, 0), xof.pos);
}

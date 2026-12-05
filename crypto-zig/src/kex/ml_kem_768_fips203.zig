const std = @import("std");
const ct = @import("../constant_time.zig");

pub const Q: u16 = 3_329;
pub const N: usize = 256;
pub const K: usize = 3;
pub const ETA1: usize = 2;
pub const ETA2: usize = 2;
pub const DU: usize = 10;
pub const DV: usize = 4;

pub const EK_LEN: usize = 1_184;
pub const DK_LEN: usize = 2_400;
pub const CT_LEN: usize = 1_088;
pub const SS_LEN: usize = 32;
pub const SEED_LEN: usize = 32;

pub const MlKemError = error{
    InvalidEncapsulationKey,
    InvalidDecapsulationKey,
};

const M_DIV_Q: u64 = 20_642_679;
const INV_128_MOD_Q: u32 = 3_303;

const ZETAS = [128]u16{
    1, 1729, 2580, 3289, 2642, 630, 1897, 848,
    1062, 1919, 193, 797, 2786, 3260, 569, 1746,
    296, 2447, 1339, 1476, 3046, 56, 2240, 1333,
    1426, 2094, 535, 2882, 2393, 2879, 1974, 821,
    289, 331, 3253, 1756, 1197, 2304, 2277, 2055,
    650, 1977, 2513, 632, 2865, 33, 1320, 1915,
    2319, 1435, 807, 452, 1438, 2868, 1534, 2402,
    2647, 2617, 1481, 648, 2474, 3110, 1227, 910,
    17, 2761, 583, 2649, 1637, 723, 2288, 1100,
    1409, 2662, 3281, 233, 756, 2156, 3015, 3050,
    1703, 1651, 2789, 1789, 1847, 952, 1461, 2687,
    939, 2308, 2437, 2388, 733, 2337, 268, 641,
    1584, 2298, 2037, 3220, 375, 2549, 2090, 1645,
    1063, 319, 2773, 757, 2099, 561, 2466, 2594,
    2804, 1092, 403, 1026, 1143, 2150, 2775, 886,
    1722, 1212, 1874, 1029, 2110, 2935, 885, 2154,
};

const GAMMAS = [128]u16{
    17, 3312, 2761, 568, 583, 2746, 2649, 680,
    1637, 1692, 723, 2606, 2288, 1041, 1100, 2229,
    1409, 1920, 2662, 667, 3281, 48, 233, 3096,
    756, 2573, 2156, 1173, 3015, 314, 3050, 279,
    1703, 1626, 1651, 1678, 2789, 540, 1789, 1540,
    1847, 1482, 952, 2377, 1461, 1868, 2687, 642,
    939, 2390, 2308, 1021, 2437, 892, 2388, 941,
    733, 2596, 2337, 992, 268, 3061, 641, 2688,
    1584, 1745, 2298, 1031, 2037, 1292, 3220, 109,
    375, 2954, 2549, 780, 2090, 1239, 1645, 1684,
    1063, 2266, 319, 3010, 2773, 556, 757, 2572,
    2099, 1230, 561, 2768, 2466, 863, 2594, 735,
    2804, 525, 1092, 2237, 403, 2926, 1026, 2303,
    1143, 2186, 2150, 1179, 2775, 554, 886, 2443,
    1722, 1607, 1212, 2117, 1874, 1455, 1029, 2300,
    2110, 1219, 2935, 394, 885, 2444, 2154, 1175,
};

const KECCAK_RC = [24]u64{
    0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000,
    0x000000000000808B, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008A, 0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
    0x000000008000808B, 0x800000000000008B, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800A, 0x800000008000000A,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
};

const KECCAK_ROT = [25]u6{
    0,  1,  62, 28, 27,
    36, 44, 6,  55, 20,
    3,  10, 43, 25, 39,
    41, 45, 15, 21, 8,
    18, 2,  61, 56, 14,
};

inline fn rotl64(x: u64, comptime n: u6) u64 {
    if (n == 0) return x;
    return (x << n) | (x >> @intCast(64 - @as(u7, n)));
}

fn keccakF1600(state: *[25]u64) void {
    var r: usize = 0;
    while (r < 24) : (r += 1) {
        var c: [5]u64 = undefined;
        inline for (0..5) |x| {
            c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
        }
        var d: [5]u64 = undefined;
        inline for (0..5) |x| {
            d[x] = c[(x + 4) % 5] ^ rotl64(c[(x + 1) % 5], 1);
        }
        inline for (0..5) |x| {
            inline for (0..5) |y| {
                state[x + 5 * y] ^= d[x];
            }
        }
        var b: [25]u64 = undefined;
        inline for (0..5) |x| {
            inline for (0..5) |y| {
                const idx = x + 5 * y;
                const nx = y;
                const ny = (2 * x + 3 * y) % 5;
                b[nx + 5 * ny] = rotl64(state[idx], KECCAK_ROT[idx]);
            }
        }
        inline for (0..5) |y| {
            const base = 5 * y;
            inline for (0..5) |x| {
                state[base + x] = b[base + x] ^ ((~b[base + ((x + 1) % 5)]) & b[base + ((x + 2) % 5)]);
            }
        }
        state[0] ^= KECCAK_RC[r];
    }
}

fn KeccakSponge(comptime rate: usize, comptime suffix: u8) type {
    return struct {
        const Self = @This();
        state: [25]u64,
        buf: [rate]u8,
        pos: usize,

        fn init() Self {
            return .{
                .state = [_]u64{0} ** 25,
                .buf = [_]u8{0} ** rate,
                .pos = 0,
            };
        }

        fn absorbBlock(self: *Self) void {
            inline for (0..rate / 8) |i| {
                self.state[i] ^= std.mem.readInt(u64, self.buf[i * 8 ..][0..8], .little);
            }
            keccakF1600(&self.state);
            self.pos = 0;
        }

        fn update(self: *Self, data: []const u8) void {
            var off: usize = 0;
            while (off < data.len) {
                const take = @min(rate - self.pos, data.len - off);
                @memcpy(self.buf[self.pos .. self.pos + take], data[off .. off + take]);
                self.pos += take;
                off += take;
                if (self.pos == rate) {
                    self.absorbBlock();
                }
            }
        }

        fn finishAbsorb(self: *Self) void {
            @memset(self.buf[self.pos..rate], 0);
            self.buf[self.pos] ^= suffix;
            self.buf[rate - 1] ^= 0x80;
            self.absorbBlock();
        }

        fn squeeze(self: *Self, out: []u8) void {
            var off: usize = 0;
            while (off < out.len) {
                var block_bytes: [rate]u8 = undefined;
                inline for (0..rate / 8) |i| {
                    std.mem.writeInt(u64, block_bytes[i * 8 ..][0..8], self.state[i], .little);
                }
                const take = @min(rate, out.len - off);
                @memcpy(out[off .. off + take], block_bytes[0..take]);
                off += take;
                if (off < out.len) {
                    keccakF1600(&self.state);
                }
            }
        }

        fn squeezeNextBlock(self: *Self, block_out: *[rate]u8) void {
            inline for (0..rate / 8) |i| {
                std.mem.writeInt(u64, block_out[i * 8 ..][0..8], self.state[i], .little);
            }
            keccakF1600(&self.state);
        }
    };
}

fn sha3_256(chunks: []const []const u8) [32]u8 {
    var sp = KeccakSponge(136, 0x06).init();
    for (chunks) |ch| sp.update(ch);
    sp.finishAbsorb();
    var out: [32]u8 = undefined;
    sp.squeeze(&out);
    return out;
}

fn sha3_512(chunks: []const []const u8) [64]u8 {
    var sp = KeccakSponge(72, 0x06).init();
    for (chunks) |ch| sp.update(ch);
    sp.finishAbsorb();
    var out: [64]u8 = undefined;
    sp.squeeze(&out);
    return out;
}

fn shake256(chunks: []const []const u8, out: []u8) void {
    var sp = KeccakSponge(136, 0x1F).init();
    for (chunks) |ch| sp.update(ch);
    sp.finishAbsorb();
    sp.squeeze(out);
}

const Poly = [N]u16;
const PolyVec = [K]Poly;

inline fn addModQ(a: u16, b: u16) u16 {
    const sum: u32 = @as(u32, a) + @as(u32, b);
    const ge = ct.ctGeU32(sum, Q);
    return @intCast(ct.ctSelectU32(ge, sum -% Q, sum));
}

inline fn subModQ(a: u16, b: u16) u16 {
    const diff: u32 = @as(u32, a) + @as(u32, Q) - @as(u32, b);
    const ge = ct.ctGeU32(diff, Q);
    return @intCast(ct.ctSelectU32(ge, diff -% Q, diff));
}

inline fn mulModQ(a: u16, b: u16) u16 {
    const prod: u32 = @as(u32, a) * @as(u32, b);
    return @intCast(prod % Q);
}

inline fn compress(x: u16, comptime d: usize) u16 {
    const num: u64 = (@as(u64, x) << d) + (Q / 2);
    const q_exact: u64 = (num * M_DIV_Q) >> 36;
    const mask: u64 = (@as(u64, 1) << d) - 1;
    return @intCast(q_exact & mask);
}

inline fn decompress(y: u16, comptime d: usize) u16 {
    return @intCast((@as(u32, y) * @as(u32, Q) + (@as(u32, 1) << (d - 1))) >> d);
}

fn polyNtt(f: *Poly) void {
    var i: usize = 1;
    var length: usize = 128;
    while (length >= 2) : (length >>= 1) {
        var start: usize = 0;
        while (start < N) : (start += 2 * length) {
            const z = ZETAS[i];
            i += 1;
            var j: usize = start;
            while (j < start + length) : (j += 1) {
                const t = mulModQ(z, f[j + length]);
                f[j + length] = subModQ(f[j], t);
                f[j] = addModQ(f[j], t);
            }
        }
    }
}

fn polyIntt(f: *Poly) void {
    var i: usize = 127;
    var length: usize = 2;
    while (length <= 128) : (length <<= 1) {
        var start: usize = 0;
        while (start < N) : (start += 2 * length) {
            const z = ZETAS[i];
            i -%= 1;
            var j: usize = start;
            while (j < start + length) : (j += 1) {
                const t = f[j];
                f[j] = addModQ(t, f[j + length]);
                f[j + length] = mulModQ(z, subModQ(f[j + length], t));
            }
        }
    }
    var idx: usize = 0;
    while (idx < N) : (idx += 1) {
        f[idx] = @intCast((@as(u32, f[idx]) * INV_128_MOD_Q) % Q);
    }
}

fn polyBaseMulAcc(acc: *Poly, a: *const Poly, b: *const Poly) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const a0: u32 = a[2 * i];
        const a1: u32 = a[2 * i + 1];
        const b0: u32 = b[2 * i];
        const b1: u32 = b[2 * i + 1];
        const g: u32 = GAMMAS[i];
        const c0: u16 = @intCast((a0 * b0 + ((a1 * b1) % Q) * g) % Q);
        const c1: u16 = @intCast((a0 * b1 + a1 * b0) % Q);
        acc[2 * i] = addModQ(acc[2 * i], c0);
        acc[2 * i + 1] = addModQ(acc[2 * i + 1], c1);
    }
}

fn polyAddInPlace(dst: *Poly, src: *const Poly) void {
    var i: usize = 0;
    while (i < N) : (i += 1) {
        dst[i] = addModQ(dst[i], src[i]);
    }
}

fn sampleNtt(rho: *const [32]u8, j_idx: u8, i_idx: u8) Poly {
    var sp = KeccakSponge(168, 0x1F).init();
    const suffix = [2]u8{ j_idx, i_idx };
    sp.update(rho);
    sp.update(&suffix);
    sp.finishAbsorb();

    var poly: Poly = undefined;
    var count: usize = 0;
    var block: [168]u8 = undefined;
    while (count < N) {
        sp.squeezeNextBlock(&block);
        var pos: usize = 0;
        while (pos + 3 <= 168 and count < N) : (pos += 3) {
            const d1: u16 = @as(u16, block[pos]) | (@as(u16, block[pos + 1] & 0x0F) << 8);
            const d2: u16 = (@as(u16, block[pos + 1]) >> 4) | (@as(u16, block[pos + 2]) << 4);
            if (d1 < Q) {
                poly[count] = d1;
                count += 1;
            }
            if (d2 < Q and count < N) {
                poly[count] = d2;
                count += 1;
            }
        }
    }
    return poly;
}

fn samplePolyCbd2(seed: *const [32]u8, nonce: u8) Poly {
    var buf: [128]u8 = undefined;
    defer ct.secureZero(&buf);
    const n_arr = [1]u8{nonce};
    shake256(&.{ seed, &n_arr }, &buf);

    var poly: Poly = undefined;
    var i: usize = 0;
    while (i < 64) : (i += 1) {
        const w: u16 = @as(u16, buf[2 * i]) | (@as(u16, buf[2 * i + 1]) << 8);
        inline for (0..4) |j| {
            const shift: u4 = @intCast(4 * j);
            const a: u16 = ((w >> shift) & 1) + ((w >> (shift + 1)) & 1);
            const b: u16 = ((w >> (shift + 2)) & 1) + ((w >> (shift + 3)) & 1);
            poly[4 * i + j] = subModQ(a, b);
        }
    }
    return poly;
}

fn encodePoly12(poly: *const Poly, out: *[384]u8) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const t0 = poly[2 * i];
        const t1 = poly[2 * i + 1];
        out[3 * i] = @truncate(t0);
        out[3 * i + 1] = @truncate((t0 >> 8) | (t1 << 4));
        out[3 * i + 2] = @truncate(t1 >> 4);
    }
}

fn decodePoly12Strict(bytes: *const [384]u8) MlKemError!Poly {
    var poly: Poly = undefined;
    var bad: u32 = 0;
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const t0: u16 = @as(u16, bytes[3 * i]) | (@as(u16, bytes[3 * i + 1] & 0x0F) << 8);
        const t1: u16 = (@as(u16, bytes[3 * i + 1]) >> 4) | (@as(u16, bytes[3 * i + 2]) << 4);
        bad |= ct.ctGeU32(t0, Q);
        bad |= ct.ctGeU32(t1, Q);
        poly[2 * i] = t0;
        poly[2 * i + 1] = t1;
    }
    if (ct.valueBarrierU32(bad) != 0) {
        return MlKemError.InvalidEncapsulationKey;
    }
    return poly;
}

fn encodePoly10Compressed(poly: *const Poly, out: *[320]u8) void {
    var i: usize = 0;
    while (i < 64) : (i += 1) {
        const c0: u64 = compress(poly[4 * i], DU);
        const c1: u64 = compress(poly[4 * i + 1], DU);
        const c2: u64 = compress(poly[4 * i + 2], DU);
        const c3: u64 = compress(poly[4 * i + 3], DU);
        const packed40: u64 = c0 | (c1 << 10) | (c2 << 20) | (c3 << 30);
        out[5 * i] = @truncate(packed40);
        out[5 * i + 1] = @truncate(packed40 >> 8);
        out[5 * i + 2] = @truncate(packed40 >> 16);
        out[5 * i + 3] = @truncate(packed40 >> 24);
        out[5 * i + 4] = @truncate(packed40 >> 32);
    }
}

fn decodePoly10Decompress(bytes: *const [320]u8) Poly {
    var poly: Poly = undefined;
    var i: usize = 0;
    while (i < 64) : (i += 1) {
        const packed40: u64 = @as(u64, bytes[5 * i]) |
            (@as(u64, bytes[5 * i + 1]) << 8) |
            (@as(u64, bytes[5 * i + 2]) << 16) |
            (@as(u64, bytes[5 * i + 3]) << 24) |
            (@as(u64, bytes[5 * i + 4]) << 32);
        poly[4 * i] = decompress(@intCast(packed40 & 0x3FF), DU);
        poly[4 * i + 1] = decompress(@intCast((packed40 >> 10) & 0x3FF), DU);
        poly[4 * i + 2] = decompress(@intCast((packed40 >> 20) & 0x3FF), DU);
        poly[4 * i + 3] = decompress(@intCast((packed40 >> 30) & 0x3FF), DU);
    }
    return poly;
}

fn encodePoly4Compressed(poly: *const Poly, out: *[128]u8) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const c0: u8 = @intCast(compress(poly[2 * i], DV));
        const c1: u8 = @intCast(compress(poly[2 * i + 1], DV));
        out[i] = c0 | (c1 << 4);
    }
}

fn decodePoly4Decompress(bytes: *const [128]u8) Poly {
    var poly: Poly = undefined;
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        poly[2 * i] = decompress(bytes[i] & 0x0F, DV);
        poly[2 * i + 1] = decompress(bytes[i] >> 4, DV);
    }
    return poly;
}

fn encodeMsgFromPoly(poly: *const Poly) [32]u8 {
    var out = [_]u8{0} ** 32;
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        var byte: u8 = 0;
        inline for (0..8) |b| {
            const bit: u8 = @intCast(compress(poly[8 * i + b], 1));
            byte |= bit << @intCast(b);
        }
        out[i] = byte;
    }
    return out;
}

fn decodeMsgToPoly(msg: *const [32]u8) Poly {
    var poly: Poly = undefined;
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        inline for (0..8) |b| {
            const bit: u16 = (msg[i] >> @intCast(b)) & 1;
            poly[8 * i + b] = decompress(bit, 1);
        }
    }
    return poly;
}

fn kpkeKeyGen(d_seed: *const [SEED_LEN]u8, ek_out: *[EK_LEN]u8, dk_pke_out: *[1152]u8) void {
    const k_byte = [1]u8{@intCast(K)};
    var g = sha3_512(&.{ d_seed, &k_byte });
    defer ct.secureZero(&g);
    const rho: *const [32]u8 = g[0..32];
    const sigma: *const [32]u8 = g[32..64];

    var s: PolyVec = undefined;
    var e: PolyVec = undefined;
    defer {
        for (&s) |*p| @memset(p, 0);
        for (&e) |*p| @memset(p, 0);
    }

    inline for (0..K) |i| {
        s[i] = samplePolyCbd2(sigma, @intCast(i));
        polyNtt(&s[i]);
        e[i] = samplePolyCbd2(sigma, @intCast(K + i));
        polyNtt(&e[i]);
    }

    inline for (0..K) |i| {
        var t_i = e[i];
        inline for (0..K) |j| {
            const a_ij = sampleNtt(rho, @intCast(j), @intCast(i));
            polyBaseMulAcc(&t_i, &a_ij, &s[j]);
        }
        encodePoly12(&t_i, ek_out[384 * i ..][0..384]);
        encodePoly12(&s[i], dk_pke_out[384 * i ..][0..384]);
    }
    @memcpy(ek_out[1152..EK_LEN], rho);
}

fn kpkeEncrypt(
    ek_pke: *const [EK_LEN]u8,
    msg: *const [32]u8,
    r_seed: *const [32]u8,
    ct_out: *[CT_LEN]u8,
) MlKemError!void {
    var t_hat: PolyVec = undefined;
    inline for (0..K) |i| {
        t_hat[i] = try decodePoly12Strict(ek_pke[384 * i ..][0..384]);
    }
    const rho: *const [32]u8 = ek_pke[1152..EK_LEN];

    var y: PolyVec = undefined;
    var e1: PolyVec = undefined;
    defer {
        for (&y) |*p| @memset(p, 0);
        for (&e1) |*p| @memset(p, 0);
    }

    inline for (0..K) |i| {
        y[i] = samplePolyCbd2(r_seed, @intCast(i));
        polyNtt(&y[i]);
        e1[i] = samplePolyCbd2(r_seed, @intCast(K + i));
    }
    var e2 = samplePolyCbd2(r_seed, @intCast(2 * K));
    defer @memset(&e2, 0);

    inline for (0..K) |i| {
        var u_i = [_]u16{0} ** N;
        inline for (0..K) |j| {
            const a_ji = sampleNtt(rho, @intCast(i), @intCast(j));
            polyBaseMulAcc(&u_i, &a_ji, &y[j]);
        }
        polyIntt(&u_i);
        polyAddInPlace(&u_i, &e1[i]);
        encodePoly10Compressed(&u_i, ct_out[320 * i ..][0..320]);
    }

    var v = [_]u16{0} ** N;
    inline for (0..K) |i| {
        polyBaseMulAcc(&v, &t_hat[i], &y[i]);
    }
    polyIntt(&v);
    polyAddInPlace(&v, &e2);
    const mu = decodeMsgToPoly(msg);
    polyAddInPlace(&v, &mu);
    encodePoly4Compressed(&v, ct_out[960..CT_LEN]);
}

fn kpkeDecrypt(dk_pke: *const [1152]u8, ciphertext: *const [CT_LEN]u8) MlKemError![32]u8 {
    var acc = [_]u16{0} ** N;
    inline for (0..K) |i| {
        var s_i = try decodePoly12Strict(dk_pke[384 * i ..][0..384]);
        var u_i = decodePoly10Decompress(ciphertext[320 * i ..][0..320]);
        polyNtt(&u_i);
        polyBaseMulAcc(&acc, &s_i, &u_i);
        @memset(&s_i, 0);
    }
    polyIntt(&acc);
    const v = decodePoly4Decompress(ciphertext[960..CT_LEN]);
    var w: Poly = undefined;
    var i: usize = 0;
    while (i < N) : (i += 1) {
        w[i] = subModQ(v[i], acc[i]);
    }
    return encodeMsgFromPoly(&w);
}

pub const KeyPair = struct {
    ek: [EK_LEN]u8,
    dk: [DK_LEN]u8,

    pub fn zeroize(self: *KeyPair) void {
        ct.secureZero(&self.dk);
    }
};

pub const EncapsResult = struct {
    ciphertext: [CT_LEN]u8,
    shared_secret: [SS_LEN]u8,
};

pub fn keyGenDeterministic(d_seed: *const [SEED_LEN]u8, z_seed: *const [SEED_LEN]u8) KeyPair {
    var kp: KeyPair = undefined;
    var dk_pke: [1152]u8 = undefined;
    defer ct.secureZero(&dk_pke);

    kpkeKeyGen(d_seed, &kp.ek, &dk_pke);
    const h_ek = sha3_256(&.{&kp.ek});

    @memcpy(kp.dk[0..1152], &dk_pke);
    @memcpy(kp.dk[1152..2336], &kp.ek);
    @memcpy(kp.dk[2336..2368], &h_ek);
    @memcpy(kp.dk[2368..DK_LEN], z_seed);
    return kp;
}

pub fn validateEncapsulationKey(ek: *const [EK_LEN]u8) MlKemError!void {
    inline for (0..K) |i| {
        _ = try decodePoly12Strict(ek[384 * i ..][0..384]);
    }
}

pub fn encapsDeterministic(
    ek: *const [EK_LEN]u8,
    m_seed: *const [SEED_LEN]u8,
) MlKemError!EncapsResult {
    try validateEncapsulationKey(ek);
    const h_ek = sha3_256(&.{ek});
    var g = sha3_512(&.{ m_seed, &h_ek });
    defer ct.secureZero(&g);

    var res: EncapsResult = undefined;
    @memcpy(&res.shared_secret, g[0..32]);
    try kpkeEncrypt(ek, m_seed, g[32..64], &res.ciphertext);
    return res;
}

pub fn decaps(dk: *const [DK_LEN]u8, ciphertext: *const [CT_LEN]u8) MlKemError![SS_LEN]u8 {
    const dk_pke: *const [1152]u8 = dk[0..1152];
    const ek_pke: *const [EK_LEN]u8 = dk[1152..2336];
    const h_stored: *const [32]u8 = dk[2336..2368];
    const z: *const [32]u8 = dk[2368..DK_LEN];

    const h_check = sha3_256(&.{ek_pke});
    if (!ct.ctEqualFixed(32, &h_check, h_stored)) {
        return MlKemError.InvalidDecapsulationKey;
    }

    var m_prime = try kpkeDecrypt(dk_pke, ciphertext);
    defer ct.secureZero(&m_prime);

    var g = sha3_512(&.{ &m_prime, h_stored });
    defer ct.secureZero(&g);
    const k_prime: *const [32]u8 = g[0..32];
    const r_prime: *const [32]u8 = g[32..64];

    var k_bar: [SS_LEN]u8 = undefined;
    defer ct.secureZero(&k_bar);
    shake256(&.{ z, ciphertext }, &k_bar);

    var c_prime: [CT_LEN]u8 = undefined;
    try kpkeEncrypt(ek_pke, &m_prime, r_prime, &c_prime);

    const eq_bit: u8 = if (ct.ctEqualFixed(CT_LEN, ciphertext, &c_prime)) 1 else 0;
    var shared: [SS_LEN]u8 = undefined;
    var i: usize = 0;
    while (i < SS_LEN) : (i += 1) {
        shared[i] = ct.ctSelectU8(eq_bit, k_prime[i], k_bar[i]);
    }
    return shared;
}

pub export fn pm_mlkem768_keygen(
    d_seed: *const [SEED_LEN]u8,
    z_seed: *const [SEED_LEN]u8,
    ek_out: *[EK_LEN]u8,
    dk_out: *[DK_LEN]u8,
) void {
    var kp = keyGenDeterministic(d_seed, z_seed);
    ek_out.* = kp.ek;
    dk_out.* = kp.dk;
    kp.zeroize();
}

pub export fn pm_mlkem768_encaps(
    ek: *const [EK_LEN]u8,
    m_seed: *const [SEED_LEN]u8,
    ct_out: *[CT_LEN]u8,
    ss_out: *[SS_LEN]u8,
) u32 {
    const res = encapsDeterministic(ek, m_seed) catch return 0;
    ct_out.* = res.ciphertext;
    ss_out.* = res.shared_secret;
    return 1;
}

pub export fn pm_mlkem768_decaps(
    dk: *const [DK_LEN]u8,
    ciphertext: *const [CT_LEN]u8,
    ss_out: *[SS_LEN]u8,
) u32 {
    const ss = decaps(dk, ciphertext) catch return 0;
    ss_out.* = ss;
    return 1;
}

test "ml_kem_768_fips203 deterministic KAT, roundtrip, and implicit rejection" {
    var d_seed: [32]u8 = undefined;
    var z_seed: [32]u8 = undefined;
    var m_seed: [32]u8 = undefined;
    for (0..32) |i| {
        d_seed[i] = @intCast(i);
        z_seed[i] = @intCast(i + 32);
        m_seed[i] = @intCast(i + 64);
    }

    var kp = keyGenDeterministic(&d_seed, &z_seed);
    defer kp.zeroize();

    const exp_ek_prefix = [16]u8{
        0x29, 0x8a, 0xa1, 0x0d, 0x42, 0x3c, 0x8d, 0xda,
        0x06, 0x9d, 0x02, 0xbc, 0x59, 0xe6, 0xcd, 0xf0,
    };
    try std.testing.expectEqualSlices(u8, &exp_ek_prefix, kp.ek[0..16]);

    const enc = try encapsDeterministic(&kp.ek, &m_seed);
    const exp_ct_prefix = [16]u8{
        0x69, 0x5a, 0x60, 0xd9, 0xc7, 0x9f, 0x08, 0x34,
        0x3e, 0xd9, 0xff, 0x58, 0x02, 0x58, 0x20, 0x63,
    };
    const exp_ss = [32]u8{
        0x9c, 0xdd, 0xd0, 0x89, 0xff, 0xe7, 0x0e, 0x39,
        0x96, 0xe7, 0x6f, 0x7c, 0x8d, 0x06, 0x74, 0x6d,
        0xf3, 0x4d, 0x07, 0xe8, 0x65, 0x7b, 0xc0, 0xfc,
        0xf2, 0xbb, 0x0e, 0x1c, 0x30, 0x84, 0xae, 0xa1,
    };
    try std.testing.expectEqualSlices(u8, &exp_ct_prefix, enc.ciphertext[0..16]);
    try std.testing.expectEqual(exp_ss, enc.shared_secret);

    const dec_ss = try decaps(&kp.dk, &enc.ciphertext);
    try std.testing.expectEqual(enc.shared_secret, dec_ss);

    var tampered = enc.ciphertext;
    tampered[0] ^= 1;
    const rejected_ss = try decaps(&kp.dk, &tampered);
    try std.testing.expect(!ct.ctEqualFixed(32, &enc.shared_secret, &rejected_ss));
}

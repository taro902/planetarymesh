const std = @import("std");

pub const MAX_FROST_SIGNERS: usize = 64;
const MASK51: u64 = (1 << 51) - 1;

const SHA512_IV = [8]u64{
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
};

const SHA512_K = [80]u64{
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
};

pub const Sha512 = struct {
    state: [8]u64,
    buf: [128]u8,
    buf_len: usize,
    total_len: u128,

    pub fn init() Sha512 {
        return Sha512{
            .state = SHA512_IV,
            .buf = [_]u8{0} ** 128,
            .buf_len = 0,
            .total_len = 0,
        };
    }

    inline fn rotr64(x: u64, comptime n: u6) u64 {
        return (x >> n) | (x << (@as(u6, @intCast(64 - @as(u7, n)))));
    }

    fn compress(self: *Sha512, block: *const [128]u8) void {
        var w: [80]u64 = undefined;
        for (0..16) |idx| {
            w[idx] = std.mem.readInt(u64, block[idx * 8 ..][0..8], .big);
        }
        for (16..80) |idx| {
            const s0: u64 = rotr64(w[idx - 15], 1) ^ rotr64(w[idx - 15], 8) ^ (w[idx - 15] >> 7);
            const s1: u64 = rotr64(w[idx - 2], 19) ^ rotr64(w[idx - 2], 61) ^ (w[idx - 2] >> 6);
            w[idx] = w[idx - 16] +% s0 +% w[idx - 7] +% s1;
        }
        var a: u64 = self.state[0];
        var b: u64 = self.state[1];
        var c: u64 = self.state[2];
        var d: u64 = self.state[3];
        var e: u64 = self.state[4];
        var f: u64 = self.state[5];
        var g: u64 = self.state[6];
        var h: u64 = self.state[7];
        for (0..80) |idx| {
            const s1: u64 = rotr64(e, 14) ^ rotr64(e, 18) ^ rotr64(e, 41);
            const ch: u64 = (e & f) ^ ((~e) & g);
            const t1: u64 = h +% s1 +% ch +% SHA512_K[idx] +% w[idx];
            const s0: u64 = rotr64(a, 28) ^ rotr64(a, 34) ^ rotr64(a, 39);
            const maj: u64 = (a & b) ^ (a & c) ^ (b & c);
            const t2: u64 = s0 +% maj;
            h = g;
            g = f;
            f = e;
            e = d +% t1;
            d = c;
            c = b;
            b = a;
            a = t1 +% t2;
        }
        self.state[0] +%= a;
        self.state[1] +%= b;
        self.state[2] +%= c;
        self.state[3] +%= d;
        self.state[4] +%= e;
        self.state[5] +%= f;
        self.state[6] +%= g;
        self.state[7] +%= h;
    }

    pub fn update(self: *Sha512, data: []const u8) void {
        self.total_len += @as(u128, data.len);
        var pos: usize = 0;
        if (self.buf_len > 0) {
            const take: usize = @min(128 - self.buf_len, data.len);
            @memcpy(self.buf[self.buf_len .. self.buf_len + take], data[0..take]);
            self.buf_len += take;
            pos += take;
            if (self.buf_len == 128) {
                self.compress(&self.buf);
                self.buf_len = 0;
            }
        }
        while (pos + 128 <= data.len) : (pos += 128) {
            self.compress(data[pos..][0..128]);
        }
        if (pos < data.len) {
            const rem: usize = data.len - pos;
            @memcpy(self.buf[0..rem], data[pos..]);
            self.buf_len = rem;
        }
    }

    pub fn final(self: *Sha512) [64]u8 {
        const bit_len: u128 = self.total_len * 8;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if (self.buf_len > 112) {
            @memset(self.buf[self.buf_len..128], 0);
            self.compress(&self.buf);
            self.buf_len = 0;
        }
        @memset(self.buf[self.buf_len..112], 0);
        const hi_bits: u64 = @truncate(bit_len >> 64);
        const lo_bits: u64 = @truncate(bit_len);
        std.mem.writeInt(u64, self.buf[112..120], hi_bits, .big);
        std.mem.writeInt(u64, self.buf[120..128], lo_bits, .big);
        self.compress(&self.buf);
        var out: [64]u8 = undefined;
        for (0..8) |idx| {
            std.mem.writeInt(u64, out[idx * 8 ..][0..8], self.state[idx], .big);
        }
        return out;
    }
};

pub fn ctEqualBytes(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) {
        return false;
    }
    var diff: u8 = 0;
    for (a, b) |x, y| {
        diff |= x ^ y;
    }
    return diff == 0;
}

inline fn ctMaskFromBit(bit: u64) u64 {
    return 0 -% (bit & 1);
}

inline fn ctIsZeroU64(x: u64) u64 {
    return (((x | (0 -% x)) >> 63) ^ 1) & 1;
}

pub const Fe = struct {
    limbs: [5]u64,

    pub const ZERO = Fe{ .limbs = .{ 0, 0, 0, 0, 0 } };
    pub const ONE = Fe{ .limbs = .{ 1, 0, 0, 0, 0 } };
    pub const D = Fe{ .limbs = .{ 929955233495203, 466365720129213, 1662059464998953, 2033849074728123, 1442794654840575 } };
    pub const D2 = Fe{ .limbs = .{ 1859910466990425, 932731440258426, 1072319116312658, 1815898335770999, 633789495995903 } };
    pub const SQRT_M1 = Fe{ .limbs = .{ 1718705420411056, 234908883556509, 2233514472574048, 2117202627021982, 765476049583133 } };
    pub const INVSQRT_A_MINUS_D = Fe{ .limbs = .{ 278908739862762, 821645201101625, 8113234426968, 1777959178193151, 2118520810568447 } };

    pub fn fromBytes(b: *const [32]u8) Fe {
        const w0: u64 = std.mem.readInt(u64, b[0..8], .little);
        const w1: u64 = std.mem.readInt(u64, b[8..16], .little);
        const w2: u64 = std.mem.readInt(u64, b[16..24], .little);
        const w3: u64 = std.mem.readInt(u64, b[24..32], .little) & ((@as(u64, 1) << 63) - 1);
        return Fe{
            .limbs = .{
                w0 & MASK51,
                ((w0 >> 51) | (w1 << 13)) & MASK51,
                ((w1 >> 38) | (w2 << 26)) & MASK51,
                ((w2 >> 25) | (w3 << 39)) & MASK51,
                (w3 >> 12) & MASK51,
            },
        };
    }

    pub fn canonical(self: Fe) Fe {
        var r = self.limbs;
        for (0..2) |_| {
            r[1] += r[0] >> 51;
            r[0] &= MASK51;
            r[2] += r[1] >> 51;
            r[1] &= MASK51;
            r[3] += r[2] >> 51;
            r[2] &= MASK51;
            r[4] += r[3] >> 51;
            r[3] &= MASK51;
            r[0] += (r[4] >> 51) * 19;
            r[4] &= MASK51;
        }
        var q: u64 = (r[0] + 19) >> 51;
        q = (r[1] + q) >> 51;
        q = (r[2] + q) >> 51;
        q = (r[3] + q) >> 51;
        q = (r[4] + q) >> 51;
        r[0] += 19 * q;
        r[1] += r[0] >> 51;
        r[0] &= MASK51;
        r[2] += r[1] >> 51;
        r[1] &= MASK51;
        r[3] += r[2] >> 51;
        r[2] &= MASK51;
        r[4] += r[3] >> 51;
        r[3] &= MASK51;
        r[4] &= MASK51;
        return Fe{ .limbs = r };
    }

    pub fn toBytes(self: Fe) [32]u8 {
        const r = self.canonical().limbs;
        const w0: u64 = r[0] | (r[1] << 51);
        const w1: u64 = (r[1] >> 13) | (r[2] << 38);
        const w2: u64 = (r[2] >> 26) | (r[3] << 25);
        const w3: u64 = (r[3] >> 39) | (r[4] << 12);
        var out: [32]u8 = undefined;
        std.mem.writeInt(u64, out[0..8], w0, .little);
        std.mem.writeInt(u64, out[8..16], w1, .little);
        std.mem.writeInt(u64, out[16..24], w2, .little);
        std.mem.writeInt(u64, out[24..32], w3, .little);
        return out;
    }

    pub fn add(a: Fe, b: Fe) Fe {
        var r: [5]u64 = .{
            a.limbs[0] + b.limbs[0],
            a.limbs[1] + b.limbs[1],
            a.limbs[2] + b.limbs[2],
            a.limbs[3] + b.limbs[3],
            a.limbs[4] + b.limbs[4],
        };
        r[1] += r[0] >> 51;
        r[0] &= MASK51;
        r[2] += r[1] >> 51;
        r[1] &= MASK51;
        r[3] += r[2] >> 51;
        r[2] &= MASK51;
        r[4] += r[3] >> 51;
        r[3] &= MASK51;
        r[0] += (r[4] >> 51) * 19;
        r[4] &= MASK51;
        r[1] += r[0] >> 51;
        r[0] &= MASK51;
        return Fe{ .limbs = r };
    }

    pub fn sub(a: Fe, b: Fe) Fe {
        const bc = b.canonical().limbs;
        var r: [5]u64 = .{
            a.limbs[0] + 0xFFFFFFFFFFFDA - bc[0],
            a.limbs[1] + 0xFFFFFFFFFFFFE - bc[1],
            a.limbs[2] + 0xFFFFFFFFFFFFE - bc[2],
            a.limbs[3] + 0xFFFFFFFFFFFFE - bc[3],
            a.limbs[4] + 0xFFFFFFFFFFFFE - bc[4],
        };
        r[1] += r[0] >> 51;
        r[0] &= MASK51;
        r[2] += r[1] >> 51;
        r[1] &= MASK51;
        r[3] += r[2] >> 51;
        r[2] &= MASK51;
        r[4] += r[3] >> 51;
        r[3] &= MASK51;
        r[0] += (r[4] >> 51) * 19;
        r[4] &= MASK51;
        r[1] += r[0] >> 51;
        r[0] &= MASK51;
        return Fe{ .limbs = r };
    }

    pub fn neg(a: Fe) Fe {
        return Fe.ZERO.sub(a);
    }

    pub fn mul(a: Fe, b: Fe) Fe {
        const a0: u128 = a.limbs[0];
        const a1: u128 = a.limbs[1];
        const a2: u128 = a.limbs[2];
        const a3: u128 = a.limbs[3];
        const a4: u128 = a.limbs[4];
        const b0: u128 = b.limbs[0];
        const b1: u128 = b.limbs[1];
        const b2: u128 = b.limbs[2];
        const b3: u128 = b.limbs[3];
        const b4: u128 = b.limbs[4];
        const b1_19: u128 = b1 * 19;
        const b2_19: u128 = b2 * 19;
        const b3_19: u128 = b3 * 19;
        const b4_19: u128 = b4 * 19;

        const t0: u128 = a0 * b0 + a1 * b4_19 + a2 * b3_19 + a3 * b2_19 + a4 * b1_19;
        var t1: u128 = a0 * b1 + a1 * b0 + a2 * b4_19 + a3 * b3_19 + a4 * b2_19;
        var t2: u128 = a0 * b2 + a1 * b1 + a2 * b0 + a3 * b4_19 + a4 * b3_19;
        var t3: u128 = a0 * b3 + a1 * b2 + a2 * b1 + a3 * b0 + a4 * b4_19;
        var t4: u128 = a0 * b4 + a1 * b3 + a2 * b2 + a3 * b1 + a4 * b0;

        var r0: u64 = @as(u64, @truncate(t0)) & MASK51;
        t1 += t0 >> 51;
        var r1: u64 = @as(u64, @truncate(t1)) & MASK51;
        t2 += t1 >> 51;
        const r2: u64 = @as(u64, @truncate(t2)) & MASK51;
        t3 += t2 >> 51;
        const r3: u64 = @as(u64, @truncate(t3)) & MASK51;
        t4 += t3 >> 51;
        const r4: u64 = @as(u64, @truncate(t4)) & MASK51;
        r0 += @as(u64, @truncate(t4 >> 51)) * 19;
        r1 += r0 >> 51;
        r0 &= MASK51;
        return Fe{ .limbs = .{ r0, r1, r2, r3, r4 } };
    }

    pub fn sqr(a: Fe) Fe {
        return a.mul(a);
    }

    fn sqrN(a: Fe, comptime n: usize) Fe {
        var acc: Fe = a;
        comptime var idx: usize = 0;
        inline while (idx < n) : (idx += 1) {
            acc = acc.sqr();
        }
        return acc;
    }

    fn pow22501(a: Fe) struct { p250: Fe, p11: Fe } {
        const x2 = a.sqr();
        const x9 = x2.sqrN(2).mul(a);
        const x11 = x9.mul(x2);
        const x22 = x11.sqr();
        const x5 = x22.mul(x9);
        const x10 = x5.sqrN(5).mul(x5);
        const x20 = x10.sqrN(10).mul(x10);
        const x40 = x20.sqrN(20).mul(x20);
        const x50 = x40.sqrN(10).mul(x10);
        const x100 = x50.sqrN(50).mul(x50);
        const x200 = x100.sqrN(100).mul(x100);
        const x250 = x200.sqrN(50).mul(x50);
        return .{ .p250 = x250, .p11 = x11 };
    }

    pub fn pow22523(a: Fe) Fe {
        const parts = a.pow22501();
        return parts.p250.sqrN(2).mul(a);
    }

    pub fn inv(a: Fe) Fe {
        const parts = a.pow22501();
        return parts.p250.sqrN(5).mul(parts.p11);
    }

    pub fn ctSelect(cond: u64, if_true: Fe, if_false: Fe) Fe {
        const mask: u64 = ctMaskFromBit(cond);
        var out: [5]u64 = undefined;
        for (0..5) |idx| {
            out[idx] = (if_true.limbs[idx] & mask) | (if_false.limbs[idx] & ~mask);
        }
        return Fe{ .limbs = out };
    }

    pub fn isNeg(a: Fe) u64 {
        const b = a.toBytes();
        return @as(u64, b[0] & 1);
    }

    pub fn isZero(a: Fe) u64 {
        const c = a.canonical().limbs;
        return ctIsZeroU64(c[0] | c[1] | c[2] | c[3] | c[4]);
    }

    pub fn ctEqual(a: Fe, b: Fe) u64 {
        const ac = a.canonical().limbs;
        const bc = b.canonical().limbs;
        return ctIsZeroU64((ac[0] ^ bc[0]) | (ac[1] ^ bc[1]) | (ac[2] ^ bc[2]) | (ac[3] ^ bc[3]) | (ac[4] ^ bc[4]));
    }

    pub fn ctAbs(a: Fe) Fe {
        return Fe.ctSelect(a.isNeg(), a.neg(), a);
    }
};

pub const Scalar = struct {
    limbs: [4]u64,

    pub const ZERO = Scalar{ .limbs = .{ 0, 0, 0, 0 } };
    pub const ONE = Scalar{ .limbs = .{ 1, 0, 0, 0 } };
    pub const L_LIMBS = [4]u64{
        0x5812631a5cf5d3ed,
        0x14def9dea2f79cd6,
        0x0000000000000000,
        0x1000000000000000,
    };
    const L_INV_NEG: u64 = 0xd2b51da312547e1b;
    const R2_LIMBS = [4]u64{
        0xa40611e3449c0f01,
        0xd00e1ba768859347,
        0xceec73d217f5be65,
        0x0399411b7c309a3d,
    };
    const R3_LIMBS = [4]u64{
        0x2a9e49687b83a2db,
        0x278324e6aef7f3ec,
        0x8065dc6c04ec5b65,
        0x0e530b773599cec7,
    };
    const L_MINUS_2 = [4]u64{
        0x5812631a5cf5d3eb,
        0x14def9dea2f79cd6,
        0x0000000000000000,
        0x1000000000000000,
    };

    fn ctSubL(a: [5]u64) [4]u64 {
        var diff: [4]u64 = undefined;
        var borrow: u128 = 0;
        for (0..4) |idx| {
            const lhs: u128 = @as(u128, a[idx]);
            const rhs: u128 = @as(u128, L_LIMBS[idx]) + borrow;
            const under: u128 = if (lhs < rhs) 1 else 0;
            diff[idx] = @truncate((lhs +% (@as(u128, 1) << 64) -% rhs));
            borrow = under;
        }
        const ge_l: u64 = if (@as(u128, a[4]) >= borrow) 1 else 0;
        const mask: u64 = ctMaskFromBit(ge_l);
        var out: [4]u64 = undefined;
        for (0..4) |idx| {
            out[idx] = (diff[idx] & mask) | (a[idx] & ~mask);
        }
        return out;
    }

    fn montMulCios(a: [4]u64, b: [4]u64) [4]u64 {
        var t: [6]u64 = .{ 0, 0, 0, 0, 0, 0 };
        for (0..4) |i| {
            var carry: u128 = 0;
            for (0..4) |j| {
                const prod: u128 = @as(u128, a[i]) * @as(u128, b[j]) + @as(u128, t[j]) + carry;
                t[j] = @truncate(prod);
                carry = prod >> 64;
            }
            const s4: u128 = @as(u128, t[4]) + carry;
            t[4] = @truncate(s4);
            t[5] = @truncate(s4 >> 64);

            const m: u64 = t[0] *% L_INV_NEG;
            carry = (@as(u128, t[0]) + @as(u128, m) * @as(u128, L_LIMBS[0])) >> 64;
            for (1..4) |j| {
                const prod: u128 = @as(u128, t[j]) + @as(u128, m) * @as(u128, L_LIMBS[j]) + carry;
                t[j - 1] = @truncate(prod);
                carry = prod >> 64;
            }
            const s3: u128 = @as(u128, t[4]) + carry;
            t[3] = @truncate(s3);
            t[4] = t[5] + @as(u64, @truncate(s3 >> 64));
            t[5] = 0;
        }
        return ctSubL(.{ t[0], t[1], t[2], t[3], t[4] });
    }

    pub fn fromU64(v: u64) Scalar {
        return Scalar{ .limbs = .{ v, 0, 0, 0 } };
    }

    pub fn fromBytesModOrder(b: *const [32]u8) Scalar {
        const raw: [4]u64 = .{
            std.mem.readInt(u64, b[0..8], .little),
            std.mem.readInt(u64, b[8..16], .little),
            std.mem.readInt(u64, b[16..24], .little),
            std.mem.readInt(u64, b[24..32], .little),
        };
        const p = montMulCios(raw, R2_LIMBS);
        return Scalar{ .limbs = montMulCios(p, .{ 1, 0, 0, 0 }) };
    }

    pub fn fromBytesCanonical(b: *const [32]u8) ?Scalar {
        const raw: [4]u64 = .{
            std.mem.readInt(u64, b[0..8], .little),
            std.mem.readInt(u64, b[8..16], .little),
            std.mem.readInt(u64, b[16..24], .little),
            std.mem.readInt(u64, b[24..32], .little),
        };
        const red = fromBytesModOrder(b);
        if ((raw[0] ^ red.limbs[0]) | (raw[1] ^ red.limbs[1]) | (raw[2] ^ red.limbs[2]) | (raw[3] ^ red.limbs[3]) != 0) {
            return null;
        }
        return red;
    }

    pub fn fromBytesWide(b: *const [64]u8) Scalar {
        const lo: [4]u64 = .{
            std.mem.readInt(u64, b[0..8], .little),
            std.mem.readInt(u64, b[8..16], .little),
            std.mem.readInt(u64, b[16..24], .little),
            std.mem.readInt(u64, b[24..32], .little),
        };
        const hi: [4]u64 = .{
            std.mem.readInt(u64, b[32..40], .little),
            std.mem.readInt(u64, b[40..48], .little),
            std.mem.readInt(u64, b[48..56], .little),
            std.mem.readInt(u64, b[56..64], .little),
        };
        const p_lo = montMulCios(lo, R2_LIMBS);
        const p_hi = montMulCios(hi, R3_LIMBS);
        var s: [5]u64 = .{ 0, 0, 0, 0, 0 };
        var carry: u128 = 0;
        for (0..4) |idx| {
            const tmp: u128 = @as(u128, p_lo[idx]) + @as(u128, p_hi[idx]) + carry;
            s[idx] = @truncate(tmp);
            carry = tmp >> 64;
        }
        s[4] = @truncate(carry);
        const s_red = ctSubL(s);
        return Scalar{ .limbs = montMulCios(s_red, .{ 1, 0, 0, 0 }) };
    }

    pub fn toBytes(self: Scalar) [32]u8 {
        var out: [32]u8 = undefined;
        for (0..4) |idx| {
            std.mem.writeInt(u64, out[idx * 8 ..][0..8], self.limbs[idx], .little);
        }
        return out;
    }

    pub fn add(a: Scalar, b: Scalar) Scalar {
        var s: [5]u64 = .{ 0, 0, 0, 0, 0 };
        var carry: u128 = 0;
        for (0..4) |idx| {
            const tmp: u128 = @as(u128, a.limbs[idx]) + @as(u128, b.limbs[idx]) + carry;
            s[idx] = @truncate(tmp);
            carry = tmp >> 64;
        }
        s[4] = @truncate(carry);
        return Scalar{ .limbs = ctSubL(s) };
    }

    pub fn sub(a: Scalar, b: Scalar) Scalar {
        var diff: [4]u64 = undefined;
        var borrow: u128 = 0;
        for (0..4) |idx| {
            const lhs: u128 = @as(u128, a.limbs[idx]);
            const rhs: u128 = @as(u128, b.limbs[idx]) + borrow;
            const under: u128 = if (lhs < rhs) 1 else 0;
            diff[idx] = @truncate((lhs +% (@as(u128, 1) << 64) -% rhs));
            borrow = under;
        }
        const mask: u64 = ctMaskFromBit(@truncate(borrow));
        var out: [4]u64 = undefined;
        var carry: u128 = 0;
        for (0..4) |idx| {
            const tmp: u128 = @as(u128, diff[idx]) + @as(u128, L_LIMBS[idx] & mask) + carry;
            out[idx] = @truncate(tmp);
            carry = tmp >> 64;
        }
        return Scalar{ .limbs = out };
    }

    pub fn mul(a: Scalar, b: Scalar) Scalar {
        const am = montMulCios(a.limbs, R2_LIMBS);
        return Scalar{ .limbs = montMulCios(am, b.limbs) };
    }

    pub fn ctSelect(cond: u64, if_true: Scalar, if_false: Scalar) Scalar {
        const mask: u64 = ctMaskFromBit(cond);
        var out: [4]u64 = undefined;
        for (0..4) |idx| {
            out[idx] = (if_true.limbs[idx] & mask) | (if_false.limbs[idx] & ~mask);
        }
        return Scalar{ .limbs = out };
    }

    pub fn inv(a: Scalar) Scalar {
        var acc = Scalar{ .limbs = montMulCios(.{ 1, 0, 0, 0 }, R2_LIMBS) };
        var base = Scalar{ .limbs = montMulCios(a.limbs, R2_LIMBS) };
        for (0..256) |bit_idx| {
            const word_idx: usize = bit_idx >> 6;
            const shift: u6 = @intCast(bit_idx & 63);
            const bit: u64 = (L_MINUS_2[word_idx] >> shift) & 1;
            const prod = Scalar{ .limbs = montMulCios(acc.limbs, base.limbs) };
            acc = Scalar.ctSelect(bit, prod, acc);
            base = Scalar{ .limbs = montMulCios(base.limbs, base.limbs) };
        }
        return Scalar{ .limbs = montMulCios(acc.limbs, .{ 1, 0, 0, 0 }) };
    }

    pub fn bitAt(self: Scalar, bit_idx: usize) u64 {
        const word_idx: usize = bit_idx >> 6;
        const shift: u6 = @intCast(bit_idx & 63);
        return (self.limbs[word_idx] >> shift) & 1;
    }

    pub fn isZero(self: Scalar) bool {
        return (self.limbs[0] | self.limbs[1] | self.limbs[2] | self.limbs[3]) == 0;
    }
};

pub const ExtPoint = struct {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,

    pub const IDENTITY = ExtPoint{
        .x = Fe.ZERO,
        .y = Fe.ONE,
        .z = Fe.ONE,
        .t = Fe.ZERO,
    };

    pub const BASEPOINT = ExtPoint{
        .x = Fe{ .limbs = .{ 1738742601995546, 1146398526822698, 2070867633025821, 562264141797630, 587772402128613 } },
        .y = Fe{ .limbs = .{ 1801439850948184, 1351079888211148, 450359962737049, 900719925474099, 1801439850948198 } },
        .z = Fe.ONE,
        .t = Fe{ .limbs = .{ 1841354044333475, 16398895984059, 755974180946558, 900171276175154, 1821297809914039 } },
    };

    pub fn add(p1: ExtPoint, p2: ExtPoint) ExtPoint {
        const a = p1.y.sub(p1.x).mul(p2.y.sub(p2.x));
        const b = p1.y.add(p1.x).mul(p2.y.add(p2.x));
        const c = Fe.D2.mul(p1.t).mul(p2.t);
        const zz = p1.z.mul(p2.z);
        const d_term = zz.add(zz);
        const e = b.sub(a);
        const f = d_term.sub(c);
        const g = d_term.add(c);
        const h = b.add(a);
        return ExtPoint{
            .x = e.mul(f),
            .y = g.mul(h),
            .z = f.mul(g),
            .t = e.mul(h),
        };
    }

    pub fn neg(p: ExtPoint) ExtPoint {
        return ExtPoint{
            .x = p.x.neg(),
            .y = p.y,
            .z = p.z,
            .t = p.t.neg(),
        };
    }

    pub fn ctSelect(cond: u64, if_true: ExtPoint, if_false: ExtPoint) ExtPoint {
        return ExtPoint{
            .x = Fe.ctSelect(cond, if_true.x, if_false.x),
            .y = Fe.ctSelect(cond, if_true.y, if_false.y),
            .z = Fe.ctSelect(cond, if_true.z, if_false.z),
            .t = Fe.ctSelect(cond, if_true.t, if_false.t),
        };
    }

    pub fn scalarMul(p: ExtPoint, s: Scalar) ExtPoint {
        var acc = ExtPoint.IDENTITY;
        var cur = p;
        for (0..256) |bit_idx| {
            const bit: u64 = s.bitAt(bit_idx);
            const sum = acc.add(cur);
            acc = ExtPoint.ctSelect(bit, sum, acc);
            cur = cur.add(cur);
        }
        return acc;
    }

    pub fn baseMul(s: Scalar) ExtPoint {
        return ExtPoint.BASEPOINT.scalarMul(s);
    }

    pub fn edEncode(p: ExtPoint) [32]u8 {
        const zi = p.z.inv();
        const ax = p.x.mul(zi);
        const ay = p.y.mul(zi);
        var out = ay.toBytes();
        out[31] |= @as(u8, @truncate(ax.isNeg())) << 7;
        return out;
    }

    pub fn edDecode(b: *const [32]u8) ?ExtPoint {
        const sign_bit: u64 = @as(u64, (b[31] >> 7) & 1);
        var y_bytes = b.*;
        y_bytes[31] &= 0x7F;
        const y = Fe.fromBytes(&y_bytes);
        const y_canon = y.toBytes();
        if (!ctEqualBytes(&y_bytes, &y_canon)) {
            return null;
        }
        const y2 = y.sqr();
        const u = y2.sub(Fe.ONE);
        const v = Fe.D.mul(y2).add(Fe.ONE);
        const v3 = v.sqr().mul(v);
        const v7 = v3.sqr().mul(v);
        const uv7 = u.mul(v7);
        var x = u.mul(v3).mul(uv7.pow22523());
        const check = v.mul(x.sqr());
        const eq_u = check.ctEqual(u);
        const eq_neg_u = check.ctEqual(u.neg());
        if ((eq_u | eq_neg_u) == 0) {
            return null;
        }
        x = Fe.ctSelect(eq_neg_u, x.mul(Fe.SQRT_M1), x);
        if (x.isZero() == 1 and sign_bit == 1) {
            return null;
        }
        const flip: u64 = x.isNeg() ^ sign_bit;
        x = Fe.ctSelect(flip, x.neg(), x);
        return ExtPoint{
            .x = x,
            .y = y,
            .z = Fe.ONE,
            .t = x.mul(y),
        };
    }
};

fn invSqrtRatio(u: Fe, v: Fe) struct { was_square: u64, val: Fe } {
    const v3 = v.sqr().mul(v);
    const v7 = v3.sqr().mul(v);
    var r = u.mul(v3).mul(u.mul(v7).pow22523());
    const check = v.mul(r.sqr());
    const u_neg = u.neg();
    const correct_sign = check.ctEqual(u);
    const flipped_sign = check.ctEqual(u_neg);
    const flipped_sign_i = check.ctEqual(u_neg.mul(Fe.SQRT_M1));
    const r_prime = r.mul(Fe.SQRT_M1);
    r = Fe.ctSelect(flipped_sign | flipped_sign_i, r_prime, r);
    r = r.ctAbs();
    return .{
        .was_square = correct_sign | flipped_sign,
        .val = r,
    };
}

pub fn ristrettoEncode(pt: ExtPoint) [32]u8 {
    const uu1 = pt.z.add(pt.y).mul(pt.z.sub(pt.y));
    const uu2 = pt.x.mul(pt.y);
    const sq = invSqrtRatio(Fe.ONE, uu1.mul(uu2.sqr()));
    const den1 = sq.val.mul(uu1);
    const den2 = sq.val.mul(uu2);
    const z_inv = den1.mul(den2).mul(pt.t);
    const ix0 = pt.x.mul(Fe.SQRT_M1);
    const iy0 = pt.y.mul(Fe.SQRT_M1);
    const enchanted_denom = den1.mul(Fe.INVSQRT_A_MINUS_D);
    const rotate = pt.t.mul(z_inv).isNeg();
    const x = Fe.ctSelect(rotate, iy0, pt.x);
    var y = Fe.ctSelect(rotate, ix0, pt.y);
    const den_inv = Fe.ctSelect(rotate, enchanted_denom, den2);
    const neg_x_z = x.mul(z_inv).isNeg();
    y = Fe.ctSelect(neg_x_z, y.neg(), y);
    const s = den_inv.mul(pt.z.sub(y)).ctAbs();
    return s.toBytes();
}

pub fn ristrettoDecode(b: *const [32]u8) ?ExtPoint {
    if ((b[31] & 0x80) != 0) {
        return null;
    }
    const s = Fe.fromBytes(b);
    const s_canon = s.toBytes();
    if (!ctEqualBytes(b, &s_canon)) {
        return null;
    }
    if (s.isNeg() == 1) {
        return null;
    }
    const ss = s.sqr();
    const uu1 = Fe.ONE.sub(ss);
    const uu2 = Fe.ONE.add(ss);
    const u2_sqr = uu2.sqr();
    const v = Fe.D.mul(uu1.sqr()).neg().sub(u2_sqr);
    const sq = invSqrtRatio(Fe.ONE, v.mul(u2_sqr));
    const den_x = sq.val.mul(uu2);
    const den_y = sq.val.mul(den_x).mul(v);
    const x = s.add(s).mul(den_x).ctAbs();
    const y = uu1.mul(den_y);
    const t = x.mul(y);
    if (sq.was_square == 0 or t.isNeg() == 1 or y.isZero() == 1) {
        return null;
    }
    return ExtPoint{
        .x = x,
        .y = y,
        .z = Fe.ONE,
        .t = t,
    };
}

const FROST_CTX = "FROST-RISTRETTO255-SHA512-v1";

pub fn frostH1(group_pk: *const [32]u8, msg_hash: *const [64]u8, com_hash: *const [64]u8, signer_id: *const [32]u8) Scalar {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("rho");
    st.update(group_pk);
    st.update(msg_hash);
    st.update(com_hash);
    st.update(signer_id);
    const digest = st.final();
    return Scalar.fromBytesWide(&digest);
}

pub fn frostH2(group_r: *const [32]u8, group_pk: *const [32]u8, msg: []const u8) Scalar {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("chal");
    st.update(group_r);
    st.update(group_pk);
    st.update(msg);
    const digest = st.final();
    return Scalar.fromBytesWide(&digest);
}

pub fn frostH3(seed: []const u8) Scalar {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("nonce");
    st.update(seed);
    const digest = st.final();
    return Scalar.fromBytesWide(&digest);
}

pub fn frostH4(msg: []const u8) [64]u8 {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("msg");
    st.update(msg);
    return st.final();
}

pub fn frostH5(enc_commit_list: []const u8) [64]u8 {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("com");
    st.update(enc_commit_list);
    return st.final();
}

pub const FrostCommitment = extern struct {
    signer_id: [32]u8,
    hiding_d: [32]u8,
    binding_e: [32]u8,
};

fn hashCommitmentList(commits: []const FrostCommitment) [64]u8 {
    var st = Sha512.init();
    st.update(FROST_CTX);
    st.update("com");
    for (commits) |item| {
        st.update(&item.signer_id);
        st.update(&item.hiding_d);
        st.update(&item.binding_e);
    }
    return st.final();
}

fn lagrangeCoeff(target_idx: usize, commits: []const FrostCommitment) ?Scalar {
    const id_i = Scalar.fromBytesCanonical(&commits[target_idx].signer_id) orelse return null;
    if (id_i.isZero()) {
        return null;
    }
    var num = Scalar.ONE;
    var den = Scalar.ONE;
    for (0..commits.len) |j| {
        if (j == target_idx) {
            continue;
        }
        const id_j = Scalar.fromBytesCanonical(&commits[j].signer_id) orelse return null;
        if (id_j.isZero()) {
            return null;
        }
        const diff = id_j.sub(id_i);
        if (diff.isZero()) {
            return null;
        }
        num = num.mul(id_j);
        den = den.mul(diff);
    }
    return num.mul(den.inv());
}

fn computeGroupCommitment(
    group_pk: *const [32]u8,
    msg_hash: *const [64]u8,
    com_hash: *const [64]u8,
    commits: []const FrostCommitment,
    rhos_out: []Scalar,
) ?[32]u8 {
    var acc = ExtPoint.IDENTITY;
    for (0..commits.len) |idx| {
        const pt_d = ristrettoDecode(&commits[idx].hiding_d) orelse return null;
        const pt_e = ristrettoDecode(&commits[idx].binding_e) orelse return null;
        const rho = frostH1(group_pk, msg_hash, com_hash, &commits[idx].signer_id);
        rhos_out[idx] = rho;
        const term = pt_d.add(pt_e.scalarMul(rho));
        acc = acc.add(term);
    }
    return ristrettoEncode(acc);
}

pub export fn pm_frost_round1_commit(
    out_hiding_nonce: *[32]u8,
    out_binding_nonce: *[32]u8,
    out_hiding_comm: *[32]u8,
    out_binding_comm: *[32]u8,
    secret_share: *const [32]u8,
    rand_seed_64: *const [64]u8,
) void {
    var buf_d: [64]u8 = undefined;
    var buf_e: [64]u8 = undefined;
    @memcpy(buf_d[0..32], rand_seed_64[0..32]);
    @memcpy(buf_d[32..64], secret_share);
    @memcpy(buf_e[0..32], rand_seed_64[32..64]);
    @memcpy(buf_e[32..64], secret_share);
    const d_sc = frostH3(&buf_d);
    const e_sc = frostH3(&buf_e);
    out_hiding_nonce.* = d_sc.toBytes();
    out_binding_nonce.* = e_sc.toBytes();
    out_hiding_comm.* = ristrettoEncode(ExtPoint.baseMul(d_sc));
    out_binding_comm.* = ristrettoEncode(ExtPoint.baseMul(e_sc));
    @memset(&buf_d, 0);
    @memset(&buf_e, 0);
}

pub export fn pm_frost_round2_sign_share(
    out_z_share: *[32]u8,
    signer_index: usize,
    secret_share: *const [32]u8,
    hiding_nonce: *const [32]u8,
    binding_nonce: *const [32]u8,
    group_pk: *const [32]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
    commits_ptr: [*]const FrostCommitment,
    commits_len: usize,
) i32 {
    if (commits_len == 0 or commits_len > MAX_FROST_SIGNERS or signer_index >= commits_len) {
        return -1;
    }
    const commits = commits_ptr[0..commits_len];
    const s_i = Scalar.fromBytesCanonical(secret_share) orelse return -2;
    const d_i = Scalar.fromBytesCanonical(hiding_nonce) orelse return -2;
    const e_i = Scalar.fromBytesCanonical(binding_nonce) orelse return -2;
    const msg = msg_ptr[0..msg_len];
    const msg_hash = frostH4(msg);
    const com_hash = hashCommitmentList(commits);
    var rhos: [MAX_FROST_SIGNERS]Scalar = undefined;
    const group_r = computeGroupCommitment(group_pk, &msg_hash, &com_hash, commits, rhos[0..commits_len]) orelse return -3;
    const chal = frostH2(&group_r, group_pk, msg);
    const lam = lagrangeCoeff(signer_index, commits) orelse return -4;
    const z_i = d_i.add(rhos[signer_index].mul(e_i)).add(lam.mul(s_i).mul(chal));
    out_z_share.* = z_i.toBytes();
    return 0;
}

pub export fn pm_frost_aggregate(
    out_sig_64: *[64]u8,
    group_pk: *const [32]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
    commits_ptr: [*]const FrostCommitment,
    verify_shares_ptr: [*]const [32]u8,
    z_shares_ptr: [*]const [32]u8,
    count: usize,
) i32 {
    if (count == 0 or count > MAX_FROST_SIGNERS) {
        return -1;
    }
    const commits = commits_ptr[0..count];
    const verify_shares = verify_shares_ptr[0..count];
    const z_shares = z_shares_ptr[0..count];
    const msg = msg_ptr[0..msg_len];
    const msg_hash = frostH4(msg);
    const com_hash = hashCommitmentList(commits);
    var rhos: [MAX_FROST_SIGNERS]Scalar = undefined;
    const group_r = computeGroupCommitment(group_pk, &msg_hash, &com_hash, commits, rhos[0..count]) orelse return -2;
    const chal = frostH2(&group_r, group_pk, msg);

    var z_agg = Scalar.ZERO;
    for (0..count) |idx| {
        const z_i = Scalar.fromBytesCanonical(&z_shares[idx]) orelse return @intCast(idx + 1);
        const y_i = ristrettoDecode(&verify_shares[idx]) orelse return @intCast(idx + 1);
        const pt_d = ristrettoDecode(&commits[idx].hiding_d) orelse return @intCast(idx + 1);
        const pt_e = ristrettoDecode(&commits[idx].binding_e) orelse return @intCast(idx + 1);
        const lam = lagrangeCoeff(idx, commits) orelse return -3;
        const lhs = ristrettoEncode(ExtPoint.baseMul(z_i));
        const r_i = pt_d.add(pt_e.scalarMul(rhos[idx]));
        const rhs = ristrettoEncode(r_i.add(y_i.scalarMul(chal.mul(lam))));
        if (!ctEqualBytes(&lhs, &rhs)) {
            return @intCast(idx + 1);
        }
        z_agg = z_agg.add(z_i);
    }
    @memcpy(out_sig_64[0..32], &group_r);
    const z_bytes = z_agg.toBytes();
    @memcpy(out_sig_64[32..64], &z_bytes);
    return 0;
}

pub export fn pm_frost_verify(
    sig_64: *const [64]u8,
    group_pk: *const [32]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
) i32 {
    const r_pt = ristrettoDecode(sig_64[0..32]) orelse return -1;
    const z_sc = Scalar.fromBytesCanonical(sig_64[32..64]) orelse return -1;
    const y_pt = ristrettoDecode(group_pk) orelse return -1;
    const msg = msg_ptr[0..msg_len];
    const chal = frostH2(sig_64[0..32], group_pk, msg);
    const lhs = ristrettoEncode(ExtPoint.baseMul(z_sc));
    const rhs = ristrettoEncode(r_pt.add(y_pt.scalarMul(chal)));
    return if (ctEqualBytes(&lhs, &rhs)) 0 else -1;
}

pub export fn pm_frost_verify_quorum_cert(
    sig_64: *const [64]u8,
    bitmap_ptr: [*]const u8,
    bitmap_len: usize,
    min_threshold: u32,
    group_pk: *const [32]u8,
    msg_ptr: [*]const u8,
    msg_len: usize,
) i32 {
    var popcount: u32 = 0;
    for (0..bitmap_len) |idx| {
        popcount += @as(u32, @popCount(bitmap_ptr[idx]));
    }
    if (popcount < min_threshold) {
        return -2;
    }
    return pm_frost_verify(sig_64, group_pk, msg_ptr, msg_len);
}

test "ristretto255_rfc9496_golden_vectors" {
    const enc_id = ristrettoEncode(ExtPoint.IDENTITY);
    try std.testing.expectEqualSlices(u8, &([_]u8{0} ** 32), &enc_id);

    const expected_b = [32]u8{
        0xe2, 0xf2, 0xae, 0x0a, 0x6a, 0xbc, 0x4e, 0x71,
        0xa8, 0x84, 0xa9, 0x61, 0xc5, 0x00, 0x51, 0x5f,
        0x58, 0xe3, 0x0b, 0x6a, 0xa5, 0x82, 0xdd, 0x8d,
        0xb6, 0xa6, 0x59, 0x45, 0xe0, 0x8d, 0x2d, 0x76,
    };
    const enc_b = ristrettoEncode(ExtPoint.BASEPOINT);
    try std.testing.expectEqualSlices(u8, &expected_b, &enc_b);

    const expected_2b = [32]u8{
        0x6a, 0x49, 0x32, 0x10, 0xf7, 0x49, 0x9c, 0xd1,
        0x7f, 0xec, 0xb5, 0x10, 0xae, 0x0c, 0xea, 0x23,
        0xa1, 0x10, 0xe8, 0xd5, 0xb9, 0x01, 0xf8, 0xac,
        0xad, 0xd3, 0x09, 0x5c, 0x73, 0xa3, 0xb9, 0x19,
    };
    const enc_2b = ristrettoEncode(ExtPoint.baseMul(Scalar.fromU64(2)));
    try std.testing.expectEqualSlices(u8, &expected_2b, &enc_2b);

    const dec_b = ristrettoDecode(&expected_b) orelse return error.TestUnexpectedResult;
    const re_enc_b = ristrettoEncode(dec_b);
    try std.testing.expectEqualSlices(u8, &expected_b, &re_enc_b);
}

test "frost_rfc9591_2_of_3_golden_and_identifiable_abort" {
    var st0 = Sha512.init();
    st0.update("frost:secret0");
    const d0 = st0.final();
    const s0 = Scalar.fromBytesWide(&d0);

    var st1 = Sha512.init();
    st1.update("frost:secret1");
    const d1 = st1.final();
    const s1 = Scalar.fromBytesWide(&d1);

    const group_pk = ristrettoEncode(ExtPoint.baseMul(s0));
    const expected_gpk = [32]u8{
        0xec, 0x9c, 0x0c, 0x01, 0x3b, 0x05, 0x29, 0xd5,
        0x02, 0x97, 0x0a, 0x07, 0x76, 0x4c, 0xa7, 0x3f,
        0x03, 0xb3, 0x85, 0x4b, 0x06, 0xc6, 0x62, 0x2c,
        0xbe, 0x99, 0x60, 0x35, 0x37, 0x9f, 0x6e, 0x77,
    };
    try std.testing.expectEqualSlices(u8, &expected_gpk, &group_pk);

    const sh1 = s0.add(s1.mul(Scalar.fromU64(1)));
    const sh3 = s0.add(s1.mul(Scalar.fromU64(3)));
    const sh1_b = sh1.toBytes();
    const sh3_b = sh3.toBytes();
    const v_shares = [2][32]u8{
        ristrettoEncode(ExtPoint.baseMul(sh1)),
        ristrettoEncode(ExtPoint.baseMul(sh3)),
    };

    var seed1_d: [34]u8 = undefined;
    var seed1_e: [34]u8 = undefined;
    seed1_d[0] = 1;
    seed1_d[1] = 1;
    @memcpy(seed1_d[2..34], &sh1_b);
    seed1_e[0] = 1;
    seed1_e[1] = 2;
    @memcpy(seed1_e[2..34], &sh1_b);

    var seed3_d: [34]u8 = undefined;
    var seed3_e: [34]u8 = undefined;
    seed3_d[0] = 3;
    seed3_d[1] = 1;
    @memcpy(seed3_d[2..34], &sh3_b);
    seed3_e[0] = 3;
    seed3_e[1] = 2;
    @memcpy(seed3_e[2..34], &sh3_b);

    const n1_d = frostH3(&seed1_d);
    const n1_e = frostH3(&seed1_e);
    const n3_d = frostH3(&seed3_d);
    const n3_e = frostH3(&seed3_e);

    const commits = [2]FrostCommitment{
        .{
            .signer_id = Scalar.fromU64(1).toBytes(),
            .hiding_d = ristrettoEncode(ExtPoint.baseMul(n1_d)),
            .binding_e = ristrettoEncode(ExtPoint.baseMul(n1_e)),
        },
        .{
            .signer_id = Scalar.fromU64(3).toBytes(),
            .hiding_d = ristrettoEncode(ExtPoint.baseMul(n3_d)),
            .binding_e = ristrettoEncode(ExtPoint.baseMul(n3_e)),
        },
    };

    const msg = "planetarymesh:frost:quorum:epoch42";
    const n1_db = n1_d.toBytes();
    const n1_eb = n1_e.toBytes();
    const n3_db = n3_d.toBytes();
    const n3_eb = n3_e.toBytes();

    var z_shares: [2][32]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_frost_round2_sign_share(&z_shares[0], 0, &sh1_b, &n1_db, &n1_eb, &group_pk, msg.ptr, msg.len, &commits, 2));
    try std.testing.expectEqual(@as(i32, 0), pm_frost_round2_sign_share(&z_shares[1], 1, &sh3_b, &n3_db, &n3_eb, &group_pk, msg.ptr, msg.len, &commits, 2));

    var sig_64: [64]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_frost_aggregate(&sig_64, &group_pk, msg.ptr, msg.len, &commits, &v_shares, &z_shares, 2));

    const expected_sig = [64]u8{
        0x1c, 0x47, 0x9b, 0xef, 0x67, 0x16, 0x1d, 0x21,
        0x06, 0x5a, 0xe6, 0x7f, 0xb8, 0x13, 0x3c, 0x61,
        0x0b, 0xfc, 0x1a, 0xe8, 0x1b, 0x9f, 0x89, 0x9c,
        0x58, 0xc6, 0xf6, 0x61, 0x96, 0x78, 0x9b, 0x05,
        0xd7, 0x92, 0x23, 0x31, 0xbd, 0xe3, 0xdd, 0x1f,
        0x18, 0xa6, 0xbf, 0xa5, 0x49, 0xa3, 0x0e, 0xae,
        0xb7, 0x29, 0xaf, 0xc8, 0x66, 0x8c, 0x11, 0xd8,
        0x08, 0x5e, 0xfa, 0x0d, 0xc3, 0x6b, 0xe4, 0x02,
    };
    try std.testing.expectEqualSlices(u8, &expected_sig, &sig_64);
    try std.testing.expectEqual(@as(i32, 0), pm_frost_verify(&sig_64, &group_pk, msg.ptr, msg.len));

    var bitmap: [64]u8 = [_]u8{0xFF} ** 43 ++ [_]u8{0x00} ** 21;
    try std.testing.expectEqual(@as(i32, 0), pm_frost_verify_quorum_cert(&sig_64, &bitmap, bitmap.len, 342, &group_pk, msg.ptr, msg.len));
    bitmap[0] = 0x00;
    try std.testing.expectEqual(@as(i32, -2), pm_frost_verify_quorum_cert(&sig_64, &bitmap, bitmap.len, 342, &group_pk, msg.ptr, msg.len));

    z_shares[1][0] ^= 0x01;
    try std.testing.expectEqual(@as(i32, 2), pm_frost_aggregate(&sig_64, &group_pk, msg.ptr, msg.len, &commits, &v_shares, &z_shares, 2));
}

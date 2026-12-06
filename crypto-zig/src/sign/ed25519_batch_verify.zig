const std = @import("std");
const ct = @import("../constant_time.zig");
const blake3 = @import("../hash/blake3_simd128.zig");
const x25519 = @import("../kex/x25519_ct.zig");

pub const Fe51 = x25519.Fe51;

pub const SEED_LEN: usize = 32;
pub const PUBLIC_KEY_LEN: usize = 32;
pub const SIGNATURE_LEN: usize = 64;

pub const Ed25519Error = error{
    InvalidPublicKey,
    InvalidSignatureEncoding,
    NonCanonicalScalar,
    VerificationFailed,
    EmptyBatch,
    MismatchedBatchLengths,
};

const SHA512_IV: [8]u64 = .{
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
};

const SHA512_K: [80]u64 = .{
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

inline fn rotr64(x: u64, comptime n: u6) u64 {
    return (x >> n) | (x << @intCast(64 - @as(u7, n)));
}

pub const Sha512 = struct {
    h: [8]u64,
    total_bits: u128,
    buf: [128]u8,
    buf_len: usize,

    pub fn init() Sha512 {
        return .{
            .h = SHA512_IV,
            .total_bits = 0,
            .buf = [_]u8{0} ** 128,
            .buf_len = 0,
        };
    }

    fn compress(self: *Sha512, block: *const [128]u8) void {
        var w: [80]u64 = undefined;
        inline for (0..16) |i| {
            w[i] = std.mem.readInt(u64, block[i * 8 ..][0..8], .big);
        }
        var i: usize = 16;
        while (i < 80) : (i += 1) {
            const s0 = rotr64(w[i - 15], 1) ^ rotr64(w[i - 15], 8) ^ (w[i - 15] >> 7);
            const s1 = rotr64(w[i - 2], 19) ^ rotr64(w[i - 2], 61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16] +% s0 +% w[i - 7] +% s1;
        }

        var a = self.h[0];
        var b = self.h[1];
        var c = self.h[2];
        var d = self.h[3];
        var e = self.h[4];
        var f = self.h[5];
        var g = self.h[6];
        var h = self.h[7];

        var r: usize = 0;
        while (r < 80) : (r += 1) {
            const s1 = rotr64(e, 14) ^ rotr64(e, 18) ^ rotr64(e, 41);
            const ch = (e & f) ^ ((~e) & g);
            const t1 = h +% s1 +% ch +% SHA512_K[r] +% w[r];
            const s0 = rotr64(a, 28) ^ rotr64(a, 34) ^ rotr64(a, 39);
            const maj = (a & b) ^ (a & c) ^ (b & c);
            const t2 = s0 +% maj;

            h = g;
            g = f;
            f = e;
            e = d +% t1;
            d = c;
            c = b;
            b = a;
            a = t1 +% t2;
        }

        self.h[0] +%= a;
        self.h[1] +%= b;
        self.h[2] +%= c;
        self.h[3] +%= d;
        self.h[4] +%= e;
        self.h[5] +%= f;
        self.h[6] +%= g;
        self.h[7] +%= h;
    }

    pub fn update(self: *Sha512, input: []const u8) void {
        self.total_bits += @as(u128, input.len) * 8;
        var pos: usize = 0;
        if (self.buf_len > 0) {
            const take = @min(128 - self.buf_len, input.len);
            @memcpy(self.buf[self.buf_len .. self.buf_len + take], input[0..take]);
            self.buf_len += take;
            pos += take;
            if (self.buf_len == 128) {
                self.compress(&self.buf);
                self.buf_len = 0;
            }
        }
        while (pos + 128 <= input.len) : (pos += 128) {
            self.compress(input[pos..][0..128]);
        }
        const rem = input.len - pos;
        if (rem > 0) {
            @memcpy(self.buf[0..rem], input[pos..]);
            self.buf_len = rem;
        }
    }

    pub fn finalize(self: *Sha512) [64]u8 {
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if (self.buf_len > 112) {
            @memset(self.buf[self.buf_len..128], 0);
            self.compress(&self.buf);
            self.buf_len = 0;
        }
        @memset(self.buf[self.buf_len..112], 0);
        std.mem.writeInt(u128, self.buf[112..128], self.total_bits, .big);
        self.compress(&self.buf);

        var out: [64]u8 = undefined;
        inline for (0..8) |i| {
            std.mem.writeInt(u64, out[i * 8 ..][0..8], self.h[i], .big);
        }
        return out;
    }

    pub fn hash(chunks: []const []const u8) [64]u8 {
        var st = Sha512.init();
        for (chunks) |ch| st.update(ch);
        return st.finalize();
    }
};

pub const Scalar25519 = struct {
    limbs: [4]u64,

    pub const L: [4]u64 = .{
        0x5812631a5cf5d3ed,
        0x14def9dea2f79cd6,
        0x0000000000000000,
        0x1000000000000000,
    };

    const TWO_256_MOD_L: [4]u64 = .{
        0xd6ec31748d98951d,
        0xc6ef5bf4737dcf70,
        0xfffffffffffffffe,
        0x0fffffffffffffff,
    };

    pub const ZERO = Scalar25519{ .limbs = .{ 0, 0, 0, 0 } };
    pub const ONE = Scalar25519{ .limbs = .{ 1, 0, 0, 0 } };

    fn cmpLimbs(a: [4]u64, b: [4]u64) i8 {
        var lt: u64 = 0;
        var gt: u64 = 0;
        inline for (0..4) |i| {
            const l_i = ct.ctLtU64(a[i], b[i]);
            const g_i = ct.ctGtU64(a[i], b[i]);
            const eq_i = ct.ctEqU64(a[i], b[i]);
            lt = l_i | (eq_i & lt);
            gt = g_i | (eq_i & gt);
        }
        return @as(i8, @intCast(gt)) - @as(i8, @intCast(lt));
    }

    fn subLimbsBorrow(a: [4]u64, b: [4]u64) struct { diff: [4]u64, borrow: u64 } {
        var diff: [4]u64 = undefined;
        var borrow: u64 = 0;
        inline for (0..4) |i| {
            const sub1 = @subWithOverflow(a[i], b[i]);
            const sub2 = @subWithOverflow(sub1[0], borrow);
            diff[i] = sub2[0];
            borrow = @as(u64, sub1[1]) | @as(u64, sub2[1]);
        }
        return .{ .diff = diff, .borrow = borrow };
    }

    fn addLimbsCarry(a: [4]u64, b: [4]u64) struct { sum: [4]u64, carry: u64 } {
        var sum: [4]u64 = undefined;
        var carry: u64 = 0;
        inline for (0..4) |i| {
            const add1 = @addWithOverflow(a[i], b[i]);
            const add2 = @addWithOverflow(add1[0], carry);
            sum[i] = add2[0];
            carry = @as(u64, add1[1]) | @as(u64, add2[1]);
        }
        return .{ .sum = sum, .carry = carry };
    }

    fn ctSelectLimbs(cond_bit: u64, if_true: [4]u64, if_false: [4]u64) [4]u64 {
        return .{
            ct.ctSelectU64(cond_bit, if_true[0], if_false[0]),
            ct.ctSelectU64(cond_bit, if_true[1], if_false[1]),
            ct.ctSelectU64(cond_bit, if_true[2], if_false[2]),
            ct.ctSelectU64(cond_bit, if_true[3], if_false[3]),
        };
    }

    fn reduceOnce(x: [4]u64) [4]u64 {
        const reduced = subLimbsBorrow(x, L);
        const ge: u64 = 1 ^ reduced.borrow;
        return ctSelectLimbs(ge, reduced.diff, x);
    }

    pub fn fromCanonicalBytes(bytes: *const [32]u8) Ed25519Error!Scalar25519 {
        const limbs = [4]u64{
            std.mem.readInt(u64, bytes[0..8], .little),
            std.mem.readInt(u64, bytes[8..16], .little),
            std.mem.readInt(u64, bytes[16..24], .little),
            std.mem.readInt(u64, bytes[24..32], .little),
        };
        if (cmpLimbs(limbs, L) >= 0) {
            return Ed25519Error.NonCanonicalScalar;
        }
        return .{ .limbs = limbs };
    }

    pub fn fromU64(v: u64) Scalar25519 {
        return .{ .limbs = .{ v, 0, 0, 0 } };
    }

    pub fn fromU128Le(bytes: *const [16]u8) Scalar25519 {
        return .{ .limbs = .{
            std.mem.readInt(u64, bytes[0..8], .little),
            std.mem.readInt(u64, bytes[8..16], .little),
            0,
            0,
        } };
    }

    pub fn fromBytesModOrder(bytes: *const [32]u8) Scalar25519 {
        var wide = [_]u8{0} ** 64;
        @memcpy(wide[0..32], bytes);
        return fromBytesModOrderWide(&wide);
    }

    pub fn fromBytesModOrderWide(bytes: *const [64]u8) Scalar25519 {
        var acc = Scalar25519.ZERO;
        var i: usize = 64;
        while (i > 0) {
            i -= 1;
            const byte = bytes[i];
            var b: usize = 8;
            while (b > 0) {
                b -= 1;
                acc = acc.add(acc);
                const bit: u64 = @as(u64, (byte >> @intCast(b)) & 1);
                acc = acc.add(.{ .limbs = .{ bit, 0, 0, 0 } });
            }
        }
        return acc;
    }

    pub fn toBytes(self: Scalar25519) [32]u8 {
        var out: [32]u8 = undefined;
        inline for (0..4) |i| {
            std.mem.writeInt(u64, out[i * 8 ..][0..8], self.limbs[i], .little);
        }
        return out;
    }

    pub fn add(a: Scalar25519, b: Scalar25519) Scalar25519 {
        const res = addLimbsCarry(a.limbs, b.limbs);
        var reduced = reduceOnce(res.sum);
        const with_wrap = addLimbsCarry(reduced, TWO_256_MOD_L);
        const wrap_reduced = reduceOnce(with_wrap.sum);
        reduced = ctSelectLimbs(res.carry, wrap_reduced, reduced);
        return .{ .limbs = reduceOnce(reduced) };
    }

    pub fn sub(a: Scalar25519, b: Scalar25519) Scalar25519 {
        const res = subLimbsBorrow(a.limbs, b.limbs);
        const fixed = addLimbsCarry(res.diff, L).sum;
        return .{ .limbs = ctSelectLimbs(res.borrow, fixed, res.diff) };
    }

    pub fn neg(a: Scalar25519) Scalar25519 {
        return Scalar25519.ZERO.sub(a);
    }

    pub fn mul(a: Scalar25519, b: Scalar25519) Scalar25519 {
        var acc = Scalar25519.ZERO;
        var bit_idx: usize = 256;
        while (bit_idx > 0) {
            bit_idx -= 1;
            acc = acc.add(acc);
            const word = a.limbs[bit_idx >> 6];
            const bit: u64 = (word >> @intCast(bit_idx & 63)) & 1;
            const added = acc.add(b);
            acc = .{ .limbs = ctSelectLimbs(bit, added.limbs, acc.limbs) };
        }
        return acc;
    }

    pub fn inv(a: Scalar25519) Scalar25519 {
        const exp_l_minus_2: [4]u64 = .{
            L[0] - 2,
            L[1],
            L[2],
            L[3],
        };
        var result = Scalar25519.ONE;
        var base = a;
        var bit_idx: usize = 0;
        while (bit_idx < 253) : (bit_idx += 1) {
            const bit: u64 = (exp_l_minus_2[bit_idx >> 6] >> @intCast(bit_idx & 63)) & 1;
            const prod = result.mul(base);
            result = .{ .limbs = ctSelectLimbs(bit, prod.limbs, result.limbs) };
            base = base.mul(base);
        }
        return result;
    }

    pub fn isZero(self: Scalar25519) bool {
        const acc = self.limbs[0] | self.limbs[1] | self.limbs[2] | self.limbs[3];
        return ct.valueBarrierU64(ct.ctIsZeroU64(acc)) == 1;
    }

    pub fn getBit(self: Scalar25519, bit_idx: usize) u64 {
        return (self.limbs[bit_idx >> 6] >> @intCast(bit_idx & 63)) & 1;
    }
};

pub const ExtendedPoint = struct {
    X: Fe51,
    Y: Fe51,
    Z: Fe51,
    T: Fe51,

    pub const IDENTITY = ExtendedPoint{
        .X = Fe51.ZERO,
        .Y = Fe51.ONE,
        .Z = Fe51.ONE,
        .T = Fe51.ZERO,
    };

    pub const BASEPOINT = ExtendedPoint{
        .X = Fe51{ .limbs = .{
            0x625D51A4F181A, 0x73284F97A9285, 0x35B2B3C2B0270, 0x57B20D5D4E88B, 0x216936D3CD6E5,
        } },
        .Y = Fe51{ .limbs = .{
            0x6666666666658, 0x6666666666666, 0x6666666666666, 0x6666666666666, 0x6666666666666,
        } },
        .Z = Fe51.ONE,
        .T = Fe51{ .limbs = .{
            0x4A0EA0B0D5A5F, 0x0D6C1D0D9B7E5, 0x57116E88C71E0, 0x1E9A002821E34, 0x67875F0FD78B7,
        } },
    };

    pub fn basepoint() ExtendedPoint {
        const bx = Fe51.fromBytes(&[32]u8{
            0x1a, 0xd5, 0x25, 0x8f, 0x60, 0x2d, 0x56, 0xc9,
            0xb2, 0xa7, 0x25, 0x95, 0x60, 0xc7, 0x2c, 0x69,
            0x5c, 0xdc, 0xd6, 0xfd, 0x31, 0xe2, 0xa4, 0xc0,
            0xfe, 0x53, 0x6e, 0xcd, 0xd3, 0x36, 0x69, 0x21,
        });
        const by = Fe51.fromBytes(&[32]u8{
            0x58, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
            0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
            0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
            0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
        });
        return .{
            .X = bx,
            .Y = by,
            .Z = Fe51.ONE,
            .T = bx.mul(by),
        };
    }

    pub fn add(p: ExtendedPoint, q: ExtendedPoint) ExtendedPoint {
        const a = p.Y.sub(p.X).mul(q.Y.sub(q.X));
        const b = p.Y.add(p.X).mul(q.Y.add(q.X));
        const c = p.T.mul(Fe51.D2).mul(q.T);
        const d = p.Z.mul(q.Z).add(p.Z.mul(q.Z));
        const e = b.sub(a);
        const f = d.sub(c);
        const g = d.add(c);
        const h = b.add(a);
        return .{
            .X = e.mul(f),
            .Y = g.mul(h),
            .Z = f.mul(g),
            .T = e.mul(h),
        };
    }

    pub fn double(p: ExtendedPoint) ExtendedPoint {
        const a = p.X.sq();
        const b = p.Y.sq();
        const c = p.Z.sq().add(p.Z.sq());
        const d = a.neg();
        const e = p.X.add(p.Y).sq().sub(a).sub(b);
        const g = d.add(b);
        const f = g.sub(c);
        const h = d.sub(b);
        return .{
            .X = e.mul(f),
            .Y = g.mul(h),
            .Z = f.mul(g),
            .T = e.mul(h),
        };
    }

    pub fn neg(p: ExtendedPoint) ExtendedPoint {
        return .{
            .X = p.X.neg(),
            .Y = p.Y,
            .Z = p.Z,
            .T = p.T.neg(),
        };
    }

    pub fn sub(p: ExtendedPoint, q: ExtendedPoint) ExtendedPoint {
        return p.add(q.neg());
    }

    pub fn mulByCofactor(p: ExtendedPoint) ExtendedPoint {
        return p.double().double().double();
    }

    pub fn ctSelect(cond_bit: u64, if_true: ExtendedPoint, if_false: ExtendedPoint) ExtendedPoint {
        return .{
            .X = Fe51.ctSelect(cond_bit, if_true.X, if_false.X),
            .Y = Fe51.ctSelect(cond_bit, if_true.Y, if_false.Y),
            .Z = Fe51.ctSelect(cond_bit, if_true.Z, if_false.Z),
            .T = Fe51.ctSelect(cond_bit, if_true.T, if_false.T),
        };
    }

    pub fn scalarMul(p: ExtendedPoint, scalar: Scalar25519) ExtendedPoint {
        var r0 = ExtendedPoint.IDENTITY;
        var r1 = p;
        var i: usize = 256;
        while (i > 0) {
            i -= 1;
            const bit = scalar.getBit(i);
            const sum = r0.add(r1);
            const dbl0 = r0.double();
            const dbl1 = r1.double();
            r0 = ctSelect(bit, sum, dbl0);
            r1 = ctSelect(bit, dbl1, sum);
        }
        return r0;
    }

    pub fn scalarMulBase(scalar: Scalar25519) ExtendedPoint {
        return basepoint().scalarMul(scalar);
    }

    pub fn toBytes(self: ExtendedPoint) [32]u8 {
        const recip = self.Z.inv();
        const x = self.X.mul(recip);
        const y = self.Y.mul(recip);
        var out = y.toBytes();
        out[31] |= @as(u8, @intCast(x.isNegative())) << 7;
        return out;
    }

    pub fn fromBytes(bytes: *const [32]u8) Ed25519Error!ExtendedPoint {
        const sign_bit: u64 = @as(u64, bytes[31] >> 7);
        var y_bytes = bytes.*;
        y_bytes[31] &= 0x7F;
        if (!Fe51.isCanonicalBytes(&y_bytes)) {
            return Ed25519Error.InvalidPublicKey;
        }
        const y = Fe51.fromBytes(&y_bytes);
        const y2 = y.sq();
        const u = y2.sub(Fe51.ONE);
        const v = Fe51.D.mul(y2).add(Fe51.ONE);
        const sr = Fe51.sqrtRatioM1(u, v);
        if (sr.was_square == 0) {
            return Ed25519Error.InvalidPublicKey;
        }
        if (sr.root.isZero() == 1 and sign_bit == 1) {
            return Ed25519Error.InvalidPublicKey;
        }
        const x = sr.root.ctNegIf(sign_bit);
        return .{
            .X = x,
            .Y = y,
            .Z = Fe51.ONE,
            .T = x.mul(y),
        };
    }

    pub fn isIdentity(self: ExtendedPoint) bool {
        const x_zero = self.X.isZero();
        const y_eq_z = self.Y.ctEq(self.Z);
        return ct.valueBarrierU64(x_zero & y_eq_z) == 1;
    }
};

pub const KeyPair = struct {
    seed: [SEED_LEN]u8,
    public_key: [PUBLIC_KEY_LEN]u8,

    pub fn fromSeed(seed: *const [SEED_LEN]u8) KeyPair {
        var h = Sha512.hash(&.{seed});
        defer ct.secureZero(&h);
        const clamped = x25519.clampScalar(h[0..32]);
        const scalar = Scalar25519.fromBytesModOrder(&clamped);
        const pk = ExtendedPoint.scalarMulBase(scalar).toBytes();
        return .{
            .seed = seed.*,
            .public_key = pk,
        };
    }

    pub fn zeroize(self: *KeyPair) void {
        ct.secureZero(&self.seed);
    }
};

pub fn sign(seed: *const [SEED_LEN]u8, msg: []const u8) [SIGNATURE_LEN]u8 {
    var h = Sha512.hash(&.{seed});
    defer ct.secureZero(&h);
    const clamped = x25519.clampScalar(h[0..32]);
    const a_scalar = Scalar25519.fromBytesModOrder(&clamped);
    const prefix = h[32..64];
    const pk_bytes = ExtendedPoint.scalarMulBase(a_scalar).toBytes();

    var r_hash = Sha512.hash(&.{ prefix, msg });
    defer ct.secureZero(&r_hash);
    const r_scalar = Scalar25519.fromBytesModOrderWide(&r_hash);
    const r_bytes = ExtendedPoint.scalarMulBase(r_scalar).toBytes();

    const k_hash = Sha512.hash(&.{ &r_bytes, &pk_bytes, msg });
    const k_scalar = Scalar25519.fromBytesModOrderWide(&k_hash);
    const s_scalar = r_scalar.add(k_scalar.mul(a_scalar));
    const s_bytes = s_scalar.toBytes();

    var sig: [SIGNATURE_LEN]u8 = undefined;
    @memcpy(sig[0..32], &r_bytes);
    @memcpy(sig[32..64], &s_bytes);
    return sig;
}

pub fn verifySingle(
    public_key: *const [PUBLIC_KEY_LEN]u8,
    msg: []const u8,
    signature: *const [SIGNATURE_LEN]u8,
) Ed25519Error!void {
    const a_point = try ExtendedPoint.fromBytes(public_key);
    const r_point = ExtendedPoint.fromBytes(signature[0..32]) catch {
        return Ed25519Error.InvalidSignatureEncoding;
    };
    const s_scalar = try Scalar25519.fromCanonicalBytes(signature[32..64]);

    const k_hash = Sha512.hash(&.{ signature[0..32], public_key, msg });
    const k_scalar = Scalar25519.fromBytesModOrderWide(&k_hash);

    const lhs = ExtendedPoint.scalarMulBase(s_scalar);
    const rhs = r_point.add(a_point.scalarMul(k_scalar));
    const diff = lhs.sub(rhs).mulByCofactor();
    if (!diff.isIdentity()) {
        return Ed25519Error.VerificationFailed;
    }
}

pub fn verifyBatch(
    public_keys: []const [PUBLIC_KEY_LEN]u8,
    messages: []const []const u8,
    signatures: []const [SIGNATURE_LEN]u8,
    random_seed: *const [32]u8,
) Ed25519Error!void {
    if (public_keys.len == 0) {
        return Ed25519Error.EmptyBatch;
    }
    if (public_keys.len != messages.len or public_keys.len != signatures.len) {
        return Ed25519Error.MismatchedBatchLengths;
    }

    var seed_hasher = blake3.Hasher.initDeriveKey("PlanetaryMesh Ed25519 Batch Weights");
    seed_hasher.update(random_seed);
    var idx_bind: usize = 0;
    while (idx_bind < public_keys.len) : (idx_bind += 1) {
        seed_hasher.update(&public_keys[idx_bind]);
        seed_hasher.update(&signatures[idx_bind]);
    }
    var batch_key: [32]u8 = undefined;
    seed_hasher.finalize(&batch_key);

    var s_acc = Scalar25519.ZERO;
    var r_acc = ExtendedPoint.IDENTITY;
    var a_acc = ExtendedPoint.IDENTITY;

    var i: usize = 0;
    while (i < public_keys.len) : (i += 1) {
        const a_pt = try ExtendedPoint.fromBytes(&public_keys[i]);
        const r_pt = ExtendedPoint.fromBytes(signatures[i][0..32]) catch {
            return Ed25519Error.InvalidSignatureEncoding;
        };
        const s_sc = try Scalar25519.fromCanonicalBytes(signatures[i][32..64]);

        var w_in: [40]u8 = undefined;
        @memcpy(w_in[0..32], &batch_key);
        std.mem.writeInt(u64, w_in[32..40], @intCast(i), .little);
        var w_bytes: [16]u8 = undefined;
        blake3.hashXof(&w_in, &w_bytes);
        w_bytes[0] |= 1;
        const z_i = Scalar25519.fromU128Le(&w_bytes);

        const k_hash = Sha512.hash(&.{ signatures[i][0..32], &public_keys[i], messages[i] });
        const k_sc = Scalar25519.fromBytesModOrderWide(&k_hash);

        s_acc = s_acc.add(z_i.mul(s_sc));
        r_acc = r_acc.add(r_pt.scalarMul(z_i));
        a_acc = a_acc.add(a_pt.scalarMul(z_i.mul(k_sc)));
    }

    const total = ExtendedPoint.scalarMulBase(s_acc).sub(r_acc).sub(a_acc).mulByCofactor();
    if (!total.isIdentity()) {
        return Ed25519Error.VerificationFailed;
    }
}

pub export fn pm_ed25519_public_key(
    seed: *const [SEED_LEN]u8,
    pk_out: *[PUBLIC_KEY_LEN]u8,
) void {
    var kp = KeyPair.fromSeed(seed);
    pk_out.* = kp.public_key;
    kp.zeroize();
}

pub export fn pm_ed25519_sign(
    seed: *const [SEED_LEN]u8,
    msg: [*]const u8,
    msg_len: usize,
    sig_out: *[SIGNATURE_LEN]u8,
) void {
    sig_out.* = sign(seed, msg[0..msg_len]);
}

pub export fn pm_ed25519_verify(
    pk: *const [PUBLIC_KEY_LEN]u8,
    msg: [*]const u8,
    msg_len: usize,
    sig: *const [SIGNATURE_LEN]u8,
) u32 {
    verifySingle(pk, msg[0..msg_len], sig) catch return 0;
    return 1;
}

test "ed25519_batch_verify RFC 8032 TEST 1 vector and randomized batch verification" {
    const seed1 = [32]u8{
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60,
        0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
        0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19,
        0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
    };
    const exp_pk1 = [32]u8{
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7,
        0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
        0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25,
        0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
    };
    const exp_sig1 = [64]u8{
        0xe5, 0x56, 0x43, 0x00, 0xc3, 0x60, 0xac, 0x72,
        0x90, 0x86, 0xe2, 0xcc, 0x80, 0x6e, 0x82, 0x8a,
        0x84, 0x87, 0x7f, 0x1e, 0xb8, 0xe5, 0xd9, 0x74,
        0xd8, 0x73, 0xe0, 0x65, 0x22, 0x49, 0x01, 0x55,
        0x5f, 0xb8, 0x82, 0x15, 0x90, 0xa3, 0x3b, 0xac,
        0xc6, 0x1e, 0x39, 0x70, 0x1c, 0xf9, 0xb4, 0x6b,
        0xd2, 0x5b, 0xf5, 0xf0, 0x59, 0x5b, 0xbe, 0x24,
        0x65, 0x51, 0x41, 0x43, 0x8e, 0x7a, 0x10, 0x0b,
    };

    var kp1 = KeyPair.fromSeed(&seed1);
    defer kp1.zeroize();
    try std.testing.expectEqual(exp_pk1, kp1.public_key);

    const sig1 = sign(&seed1, &.{});
    try std.testing.expectEqual(exp_sig1, sig1);
    try verifySingle(&kp1.public_key, &.{}, &sig1);

    const seed2 = [_]u8{0x4C} ** 32;
    const seed3 = [_]u8{0x73} ** 32;
    var kp2 = KeyPair.fromSeed(&seed2);
    defer kp2.zeroize();
    var kp3 = KeyPair.fromSeed(&seed3);
    defer kp3.zeroize();

    const sig2 = sign(&seed2, "PlanetaryMesh-Epoch-1024");
    const sig3 = sign(&seed3, "Bilinear-Freivalds-Audit");

    const pks = [_][32]u8{ kp1.public_key, kp2.public_key, kp3.public_key };
    const msgs = [_][]const u8{ &.{}, "PlanetaryMesh-Epoch-1024", "Bilinear-Freivalds-Audit" };
    var sigs = [_][64]u8{ sig1, sig2, sig3 };
    const rnd_seed = [_]u8{0xA5} ** 32;

    try verifyBatch(&pks, &msgs, &sigs, &rnd_seed);

    sigs[1][40] ^= 1;
    try std.testing.expectError(
        Ed25519Error.VerificationFailed,
        verifyBatch(&pks, &msgs, &sigs, &rnd_seed),
    );
}

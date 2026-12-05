const std = @import("std");
const ct = @import("../constant_time.zig");

pub const SCALAR_LEN: usize = 32;
pub const PUBLIC_KEY_LEN: usize = 32;
pub const SHARED_SECRET_LEN: usize = 32;

pub const X25519Error = error{
    LowOrderPoint,
};

pub extern fn pm_fiat_curve25519_fe51_carry(limbs: *[5]u64) void;

pub const MASK51: u64 = (@as(u64, 1) << 51) - 1;
const SUB_BIAS0: u64 = 0x000F_FFFF_FFFF_FFDA;
const SUB_BIASI: u64 = 0x000F_FFFF_FFFF_FFFE;

pub const Fe51 = struct {
    limbs: [5]u64,

    pub const ZERO = Fe51{ .limbs = .{ 0, 0, 0, 0, 0 } };
    pub const ONE = Fe51{ .limbs = .{ 1, 0, 0, 0, 0 } };
    pub const TWO = Fe51{ .limbs = .{ 2, 0, 0, 0, 0 } };
    pub const A24 = Fe51{ .limbs = .{ 121_665, 0, 0, 0, 0 } };

    pub const D = Fe51{ .limbs = .{
        0x34DCA135978A3, 0x1A8283B156EBD, 0x5E7A26001C029, 0x739C663A03CBB, 0x52036CEE2B6FF,
    } };
    pub const D2 = Fe51{ .limbs = .{
        0x69B9426B2F159, 0x35050762ADD7A, 0x3CF44C0038052, 0x6738CC7407977, 0x2406D9DC56DFF,
    } };
    pub const SQRT_M1 = Fe51{ .limbs = .{
        0x61B274A0EA0B0, 0x0D5A5FC8F189D, 0x7EF5E9CBD0C60, 0x78595A6804C9E, 0x2B8324804FC1D,
    } };

    pub inline fn carry(self: Fe51) Fe51 {
        var out = self;
        pm_fiat_curve25519_fe51_carry(&out.limbs);
        return out;
    }

    pub fn fromBytes(bytes: *const [32]u8) Fe51 {
        const l0 = std.mem.readInt(u64, bytes[0..8], .little) & MASK51;
        const l1 = (std.mem.readInt(u64, bytes[6..14], .little) >> 3) & MASK51;
        const l2 = (std.mem.readInt(u64, bytes[12..20], .little) >> 6) & MASK51;
        const l3 = (std.mem.readInt(u64, bytes[19..27], .little) >> 1) & MASK51;
        const l4 = (std.mem.readInt(u64, bytes[24..32], .little) >> 12) & MASK51;
        return .{ .limbs = .{ l0, l1, l2, l3, l4 } };
    }

    pub fn toBytes(self: Fe51) [32]u8 {
        var h = self.carry().limbs;
        var q: u64 = (h[0] + 19) >> 51;
        q = (h[1] + q) >> 51;
        q = (h[2] + q) >> 51;
        q = (h[3] + q) >> 51;
        q = (h[4] + q) >> 51;

        h[0] += 19 * q;
        var c: u64 = h[0] >> 51;
        h[0] &= MASK51;
        h[1] += c;
        c = h[1] >> 51;
        h[1] &= MASK51;
        h[2] += c;
        c = h[2] >> 51;
        h[2] &= MASK51;
        h[3] += c;
        c = h[3] >> 51;
        h[3] &= MASK51;
        h[4] = (h[4] + c) & MASK51;

        var out: [32]u8 = undefined;
        const w0: u64 = h[0] | (h[1] << 51);
        const w1: u64 = (h[1] >> 13) | (h[2] << 38);
        const w2: u64 = (h[2] >> 26) | (h[3] << 25);
        const w3: u64 = (h[3] >> 39) | (h[4] << 12);
        std.mem.writeInt(u64, out[0..8], w0, .little);
        std.mem.writeInt(u64, out[8..16], w1, .little);
        std.mem.writeInt(u64, out[16..24], w2, .little);
        std.mem.writeInt(u64, out[24..32], w3, .little);
        return out;
    }

    pub fn isCanonicalBytes(bytes: *const [32]u8) bool {
        const w0 = std.mem.readInt(u64, bytes[0..8], .little);
        const w1 = std.mem.readInt(u64, bytes[8..16], .little);
        const w2 = std.mem.readInt(u64, bytes[16..24], .little);
        const w3 = std.mem.readInt(u64, bytes[24..32], .little);
        const p0: u64 = 0xFFFF_FFFF_FFFF_FFED;
        const p1: u64 = 0xFFFF_FFFF_FFFF_FFFF;
        const p2: u64 = 0xFFFF_FFFF_FFFF_FFFF;
        const p3: u64 = 0x7FFF_FFFF_FFFF_FFFF;

        var lt: u64 = ct.ctLtU64(w0, p0);
        lt = ct.ctLtU64(w1, p1) | (ct.ctEqU64(w1, p1) & lt);
        lt = ct.ctLtU64(w2, p2) | (ct.ctEqU64(w2, p2) & lt);
        lt = ct.ctLtU64(w3, p3) | (ct.ctEqU64(w3, p3) & lt);
        return ct.valueBarrierU64(lt) == 1;
    }

    pub inline fn add(a: Fe51, b: Fe51) Fe51 {
        return (Fe51{ .limbs = .{
            a.limbs[0] + b.limbs[0],
            a.limbs[1] + b.limbs[1],
            a.limbs[2] + b.limbs[2],
            a.limbs[3] + b.limbs[3],
            a.limbs[4] + b.limbs[4],
        } }).carry();
    }

    pub inline fn sub(a: Fe51, b: Fe51) Fe51 {
        return (Fe51{ .limbs = .{
            a.limbs[0] + SUB_BIAS0 - b.limbs[0],
            a.limbs[1] + SUB_BIASI - b.limbs[1],
            a.limbs[2] + SUB_BIASI - b.limbs[2],
            a.limbs[3] + SUB_BIASI - b.limbs[3],
            a.limbs[4] + SUB_BIASI - b.limbs[4],
        } }).carry();
    }

    pub inline fn neg(a: Fe51) Fe51 {
        return Fe51.ZERO.sub(a);
    }

    pub fn mul(a: Fe51, b: Fe51) Fe51 {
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

        const t0 = a0 * b0 + a1 * b4_19 + a2 * b3_19 + a3 * b2_19 + a4 * b1_19;
        var t1 = a0 * b1 + a1 * b0 + a2 * b4_19 + a3 * b3_19 + a4 * b2_19;
        var t2 = a0 * b2 + a1 * b1 + a2 * b0 + a3 * b4_19 + a4 * b3_19;
        var t3 = a0 * b3 + a1 * b2 + a2 * b1 + a3 * b0 + a4 * b4_19;
        var t4 = a0 * b4 + a1 * b3 + a2 * b2 + a3 * b1 + a4 * b0;

        var r0: u64 = @truncate(t0 & MASK51);
        t1 += t0 >> 51;
        const r1: u64 = @truncate(t1 & MASK51);
        t2 += t1 >> 51;
        const r2: u64 = @truncate(t2 & MASK51);
        t3 += t2 >> 51;
        const r3: u64 = @truncate(t3 & MASK51);
        t4 += t3 >> 51;
        const r4: u64 = @truncate(t4 & MASK51);
        r0 += @as(u64, @truncate(t4 >> 51)) * 19;

        return (Fe51{ .limbs = .{ r0, r1, r2, r3, r4 } }).carry();
    }

    pub inline fn sq(a: Fe51) Fe51 {
        return a.mul(a);
    }

    pub fn sqN(a: Fe51, comptime count: usize) Fe51 {
        var acc = a;
        var i: usize = 0;
        while (i < count) : (i += 1) {
            acc = acc.sq();
        }
        return acc;
    }

    pub fn pow22523(z: Fe51) Fe51 {
        const t0 = z.sq();
        const t1 = t0.sqN(2);
        const t2 = z.mul(t1);
        const t3 = t0.mul(t2);
        const t4 = t3.sq();
        const t5 = t2.mul(t4);
        const t6 = t5.sqN(5);
        const t7 = t6.mul(t5);
        const t8 = t7.sqN(10);
        const t9 = t8.mul(t7);
        const t10 = t9.sqN(20);
        const t11 = t10.mul(t9);
        const t12 = t11.sqN(10);
        const t13 = t12.mul(t7);
        const t14 = t13.sqN(50);
        const t15 = t14.mul(t13);
        const t16 = t15.sqN(100);
        const t17 = t16.mul(t15);
        const t18 = t17.sqN(50);
        const t19 = t18.mul(t13);
        const t20 = t19.sqN(2);
        return t20.mul(z);
    }

    pub fn inv(z: Fe51) Fe51 {
        const z2 = z.sq();
        const z9 = z2.sqN(2).mul(z);
        const z11 = z9.mul(z2);
        const z_5_0 = z11.sq().mul(z9);
        const z_10_0 = z_5_0.sqN(5).mul(z_5_0);
        const z_20_0 = z_10_0.sqN(10).mul(z_10_0);
        const z_40_0 = z_20_0.sqN(20).mul(z_20_0);
        const z_50_0 = z_40_0.sqN(10).mul(z_10_0);
        const z_100_0 = z_50_0.sqN(50).mul(z_50_0);
        const z_200_0 = z_100_0.sqN(100).mul(z_100_0);
        const z_250_0 = z_200_0.sqN(50).mul(z_50_0);
        return z_250_0.sqN(5).mul(z11);
    }

    pub fn ctSelect(cond_bit: u64, if_true: Fe51, if_false: Fe51) Fe51 {
        return .{ .limbs = .{
            ct.ctSelectU64(cond_bit, if_true.limbs[0], if_false.limbs[0]),
            ct.ctSelectU64(cond_bit, if_true.limbs[1], if_false.limbs[1]),
            ct.ctSelectU64(cond_bit, if_true.limbs[2], if_false.limbs[2]),
            ct.ctSelectU64(cond_bit, if_true.limbs[3], if_false.limbs[3]),
            ct.ctSelectU64(cond_bit, if_true.limbs[4], if_false.limbs[4]),
        } };
    }

    pub fn ctSwap(cond_bit: u64, a: *Fe51, b: *Fe51) void {
        const m = ct.maskFromBitU64(cond_bit);
        inline for (0..5) |i| {
            const diff = (a.limbs[i] ^ b.limbs[i]) & m;
            a.limbs[i] ^= diff;
            b.limbs[i] ^= diff;
        }
    }

    pub fn ctEq(a: Fe51, b: Fe51) u64 {
        const ab = a.toBytes();
        const bb = b.toBytes();
        var diff: u8 = 0;
        var i: usize = 0;
        while (i < 32) : (i += 1) {
            diff |= ab[i] ^ bb[i];
        }
        return @as(u64, ct.valueBarrierU8(ct.ctIsZeroU8(diff)));
    }

    pub fn isZero(a: Fe51) u64 {
        const ab = a.toBytes();
        var acc: u8 = 0;
        var i: usize = 0;
        while (i < 32) : (i += 1) {
            acc |= ab[i];
        }
        return @as(u64, ct.valueBarrierU8(ct.ctIsZeroU8(acc)));
    }

    pub fn isNegative(a: Fe51) u64 {
        const ab = a.toBytes();
        return @as(u64, ab[0] & 1);
    }

    pub fn ctAbs(a: Fe51) Fe51 {
        return ctSelect(a.isNegative(), a.neg(), a);
    }

    pub fn ctNegIf(a: Fe51, cond_bit: u64) Fe51 {
        return ctSelect(cond_bit, a.neg(), a);
    }

    pub const SqrtRatioResult = struct {
        was_square: u64,
        root: Fe51,
    };

    pub fn sqrtRatioM1(u: Fe51, v: Fe51) SqrtRatioResult {
        const v3 = v.sq().mul(v);
        const v7 = v3.sq().mul(v);
        const uv7 = u.mul(v7);
        var r = u.mul(v3).mul(uv7.pow22523());

        const check = v.mul(r.sq());
        const u_neg = u.neg();
        const correct_sign = check.ctEq(u);
        const flipped_sign = check.ctEq(u_neg);
        const flipped_sign_i = check.ctEq(u_neg.mul(Fe51.SQRT_M1));

        const r_prime = r.mul(Fe51.SQRT_M1);
        r = ctSelect(flipped_sign | flipped_sign_i, r_prime, r);
        r = r.ctAbs();

        return .{
            .was_square = correct_sign | flipped_sign,
            .root = r,
        };
    }
};

pub const BASEPOINT: [PUBLIC_KEY_LEN]u8 = .{
    9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
};

pub fn clampScalar(raw_sk: *const [SCALAR_LEN]u8) [SCALAR_LEN]u8 {
    var k = raw_sk.*;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    return k;
}

pub fn scalarmultRaw(
    secret_key: *const [SCALAR_LEN]u8,
    peer_public_key: *const [PUBLIC_KEY_LEN]u8,
) [SHARED_SECRET_LEN]u8 {
    var k = clampScalar(secret_key);
    defer ct.secureZero(&k);

    var u_bytes = peer_public_key.*;
    u_bytes[31] &= 0x7F;
    const x1 = Fe51.fromBytes(&u_bytes);

    var x2 = Fe51.ONE;
    var z2 = Fe51.ZERO;
    var x3 = x1;
    var z3 = Fe51.ONE;
    var swap: u64 = 0;

    var t: usize = 255;
    while (t > 0) {
        t -= 1;
        const kt: u64 = @as(u64, (k[t >> 3] >> @as(u3, @intCast(t & 7))) & 1);
        swap ^= kt;
        Fe51.ctSwap(swap, &x2, &x3);
        Fe51.ctSwap(swap, &z2, &z3);
        swap = kt;

        const a = x2.add(z2);
        const aa = a.sq();
        const b = x2.sub(z2);
        const bb = b.sq();
        const e = aa.sub(bb);
        const c = x3.add(z3);
        const d = x3.sub(z3);
        const da = d.mul(a);
        const cb = c.mul(b);

        x3 = da.add(cb).sq();
        z3 = x1.mul(da.sub(cb).sq());
        x2 = aa.mul(bb);
        z2 = e.mul(aa.add(Fe51.A24.mul(e)));
    }

    Fe51.ctSwap(swap, &x2, &x3);
    Fe51.ctSwap(swap, &z2, &z3);

    return x2.mul(z2.inv()).toBytes();
}

pub fn publicKeyFromSecret(secret_key: *const [SCALAR_LEN]u8) [PUBLIC_KEY_LEN]u8 {
    return scalarmultRaw(secret_key, &BASEPOINT);
}

pub fn diffieHellman(
    secret_key: *const [SCALAR_LEN]u8,
    peer_public_key: *const [PUBLIC_KEY_LEN]u8,
) X25519Error![SHARED_SECRET_LEN]u8 {
    const ss = scalarmultRaw(secret_key, peer_public_key);
    if (ct.ctIsZeroFixed(SHARED_SECRET_LEN, &ss)) {
        return X25519Error.LowOrderPoint;
    }
    return ss;
}

pub export fn pm_x25519_public_key(
    secret_key: *const [SCALAR_LEN]u8,
    public_key_out: *[PUBLIC_KEY_LEN]u8,
) void {
    public_key_out.* = publicKeyFromSecret(secret_key);
}

pub export fn pm_x25519_diffie_hellman(
    secret_key: *const [SCALAR_LEN]u8,
    peer_public_key: *const [PUBLIC_KEY_LEN]u8,
    shared_out: *[SHARED_SECRET_LEN]u8,
) u32 {
    const ss = diffieHellman(secret_key, peer_public_key) catch {
        ct.secureZero(shared_out);
        return 0;
    };
    shared_out.* = ss;
    return 1;
}

test "x25519_ct RFC 7748 Section 5.2 and 6.1 vectors and low-order rejection" {
    const sk1 = [32]u8{
        0xa5, 0x46, 0xe3, 0x6b, 0xf0, 0x52, 0x7c, 0x9d,
        0x3b, 0x16, 0x15, 0x4b, 0x82, 0x46, 0x5e, 0xdd,
        0x62, 0x14, 0x4c, 0x0a, 0xc1, 0xfc, 0x5a, 0x18,
        0x50, 0x6a, 0x22, 0x44, 0xba, 0x44, 0x9a, 0xc4,
    };
    const base_u1 = [32]u8{
        0xe6, 0xdb, 0x68, 0x67, 0x58, 0x30, 0x30, 0xdb,
        0x35, 0x94, 0xc1, 0xa4, 0x24, 0xb1, 0x5f, 0x7c,
        0x72, 0x66, 0x24, 0xec, 0x26, 0xb3, 0x35, 0x3b,
        0x10, 0xa9, 0x03, 0xa6, 0xd0, 0xab, 0x1c, 0x4c,
    };
    const exp1 = [32]u8{
        0xc3, 0xda, 0x55, 0x37, 0x9d, 0xe9, 0xc6, 0x90,
        0x8e, 0x94, 0xea, 0x4d, 0xf2, 0x8d, 0x08, 0x4f,
        0x32, 0xec, 0xcf, 0x03, 0x49, 0x1c, 0x71, 0xf7,
        0x54, 0xb4, 0x07, 0x55, 0x77, 0xa2, 0x85, 0x52,
    };
    try std.testing.expectEqual(exp1, try diffieHellman(&sk1, &base_u1));

    const alice_sk = [32]u8{
        0x77, 0x07, 0x6d, 0x0a, 0x73, 0x18, 0xa5, 0x7d,
        0x3c, 0x16, 0xc1, 0x72, 0x51, 0xb2, 0x66, 0x45,
        0xdf, 0x4c, 0x2f, 0x87, 0xeb, 0xc0, 0x99, 0x2a,
        0xb1, 0x77, 0xfb, 0xa5, 0x1d, 0xb9, 0x2c, 0x2a,
    };
    const bob_sk = [32]u8{
        0x5d, 0xab, 0x08, 0x7e, 0x62, 0x4a, 0x8a, 0x4b,
        0x79, 0xe1, 0x7f, 0x8b, 0x83, 0x80, 0x0e, 0xe6,
        0x6f, 0x3b, 0xb1, 0x29, 0x26, 0x18, 0xb6, 0xfd,
        0x1c, 0x2f, 0x8b, 0x27, 0xff, 0x88, 0xe0, 0xeb,
    };
    const alice_pk = publicKeyFromSecret(&alice_sk);
    const bob_pk = publicKeyFromSecret(&bob_sk);
    const ss_a = try diffieHellman(&alice_sk, &bob_pk);
    const ss_b = try diffieHellman(&bob_sk, &alice_pk);
    const exp_ss = [32]u8{
        0x4a, 0x5d, 0x9d, 0x5b, 0xa4, 0xce, 0x2d, 0xe1,
        0x72, 0x8e, 0x3b, 0xf4, 0x80, 0x35, 0x0f, 0x25,
        0xe0, 0x7e, 0x21, 0xc9, 0x47, 0xd1, 0x9e, 0x33,
        0x76, 0xf0, 0x9b, 0x3c, 0x1e, 0x16, 0x17, 0x42,
    };
    try std.testing.expectEqual(exp_ss, ss_a);
    try std.testing.expectEqual(ss_a, ss_b);

    const zero_pk = [_]u8{0} ** 32;
    try std.testing.expectError(X25519Error.LowOrderPoint, diffieHellman(&alice_sk, &zero_pk));
}

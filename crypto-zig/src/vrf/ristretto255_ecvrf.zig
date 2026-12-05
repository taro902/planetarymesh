const std = @import("std");
const ct = @import("../constant_time.zig");
const ed = @import("../sign/ed25519_batch_verify.zig");

pub const Fe51 = ed.Fe51;
pub const Scalar25519 = ed.Scalar25519;
pub const ExtendedPoint = ed.ExtendedPoint;
pub const Sha512 = ed.Sha512;

pub const POINT_LEN: usize = 32;
pub const PROOF_LEN: usize = 80;
pub const OUTPUT_LEN: usize = 64;

pub const RistrettoError = error{
    InvalidEncoding,
    IdentityPublicKey,
    NonCanonicalScalar,
    InvalidProof,
};

const INVSQRT_A_MINUS_D = Fe51{ .limbs = .{
    0x0FDAA805D40EA, 0x2EB482E57D339, 0x007610274BC58, 0x6510B613DC8FF, 0x786C8905CFAFF,
} };
const ONE_MINUS_D_SQ = Fe51{ .limbs = .{
    0x409C1945FC176, 0x719ABC6A1FC4F, 0x1C37F90B20684, 0x06BCCCA55EEDF, 0x029072A8B2B3E,
} };
const D_MINUS_ONE_SQ = Fe51{ .limbs = .{
    0x55AAA44ED4D20, 0x59603C3332635, 0x26D3BAF4A7928, 0x120A66E6997A9, 0x5968B37AF66C2,
} };
const SQRT_AD_MINUS_ONE = Fe51{ .limbs = .{
    0x7F6A0497B2E1B, 0x1836F0A97AFD2, 0x7D747F6BE7638, 0x456079E7E6498, 0x376931BF2B834,
} };

const H2C_DOMAIN = "PM-ECVRF-RISTRETTO255-SHA512-H2C";
const NONCE_DOMAIN = "PM-ECVRF-RISTRETTO255-NONCE";
const CHALLENGE_DOMAIN = "PM-ECVRF-RISTRETTO255-CHALLENGE";
const OUTPUT_DOMAIN = "PM-ECVRF-RISTRETTO255-OUTPUT";

fn elligatorMap(r0: Fe51) ExtendedPoint {
    const r = Fe51.SQRT_M1.mul(r0.sq());
    const n_s = r.add(Fe51.ONE).mul(ONE_MINUS_D_SQ);
    const d_val = Fe51.D.mul(r).add(Fe51.ONE).mul(Fe51.D.add(r)).neg();
    const sr = Fe51.sqrtRatioM1(n_s, d_val);

    var s = sr.root;
    const s_prime = s.mul(r0).ctAbs().neg();
    s = Fe51.ctSelect(sr.was_square, s, s_prime);

    var c = Fe51.ctSelect(sr.was_square, Fe51.ONE.neg(), r);
    const n_t = c.mul(r.sub(Fe51.ONE)).mul(D_MINUS_ONE_SQ).sub(d_val);

    const s2 = s.sq();
    const w0 = s.add(s).mul(d_val);
    const w1 = n_t.mul(SQRT_AD_MINUS_ONE);
    const w2 = Fe51.ONE.sub(s2);
    const w3 = Fe51.ONE.add(s2);

    return .{
        .X = w0.mul(w3),
        .Y = w2.mul(w1),
        .Z = w1.mul(w3),
        .T = w0.mul(w2),
    };
}

pub const RistrettoPoint = struct {
    inner: ExtendedPoint,

    pub const IDENTITY = RistrettoPoint{ .inner = ExtendedPoint.IDENTITY };

    pub fn basepoint() RistrettoPoint {
        return .{ .inner = ExtendedPoint.basepoint() };
    }

    pub fn add(a: RistrettoPoint, b: RistrettoPoint) RistrettoPoint {
        return .{ .inner = a.inner.add(b.inner) };
    }

    pub fn sub(a: RistrettoPoint, b: RistrettoPoint) RistrettoPoint {
        return .{ .inner = a.inner.sub(b.inner) };
    }

    pub fn neg(a: RistrettoPoint) RistrettoPoint {
        return .{ .inner = a.inner.neg() };
    }

    pub fn scalarMul(self: RistrettoPoint, scalar: Scalar25519) RistrettoPoint {
        return .{ .inner = self.inner.scalarMul(scalar) };
    }

    pub fn scalarMulBase(scalar: Scalar25519) RistrettoPoint {
        return .{ .inner = ExtendedPoint.scalarMulBase(scalar) };
    }

    pub fn toBytes(self: RistrettoPoint) [POINT_LEN]u8 {
        const p = self.inner;
        const u_1 = p.Z.add(p.Y).mul(p.Z.sub(p.Y));
        const u_2 = p.X.mul(p.Y);
        const invsqrt = Fe51.sqrtRatioM1(Fe51.ONE, u_1.mul(u_2.sq())).root;

        const den1 = invsqrt.mul(u_1);
        const den2 = invsqrt.mul(u_2);
        const z_inv = den1.mul(den2).mul(p.T);

        const ix = p.X.mul(Fe51.SQRT_M1);
        const iy = p.Y.mul(Fe51.SQRT_M1);
        const enchanted_den = den1.mul(INVSQRT_A_MINUS_D);

        const rotate = p.T.mul(z_inv).isNegative();
        const x_rot = Fe51.ctSelect(rotate, iy, p.X);
        var y_rot = Fe51.ctSelect(rotate, ix, p.Y);
        const den_inv = Fe51.ctSelect(rotate, enchanted_den, den2);

        y_rot = y_rot.ctNegIf(x_rot.mul(z_inv).isNegative());
        const s = p.Z.sub(y_rot).mul(den_inv).ctAbs();
        return s.toBytes();
    }

    pub fn fromBytes(bytes: *const [POINT_LEN]u8) RistrettoError!RistrettoPoint {
        if (!Fe51.isCanonicalBytes(bytes)) {
            return RistrettoError.InvalidEncoding;
        }
        const s = Fe51.fromBytes(bytes);
        if (s.isNegative() == 1) {
            return RistrettoError.InvalidEncoding;
        }

        const ss = s.sq();
        const u_1 = Fe51.ONE.sub(ss);
        const u_2 = Fe51.ONE.add(ss);
        const u2_sqr = u_2.sq();

        const v = Fe51.D.neg().mul(u_1.sq()).sub(u2_sqr);
        const sr = Fe51.sqrtRatioM1(Fe51.ONE, v.mul(u2_sqr));
        const invsqrt = sr.root;
        const den_x = invsqrt.mul(u_2);
        const den_y = invsqrt.mul(den_x).mul(v);

        const x = s.add(s).mul(den_x).ctAbs();
        const y = u_1.mul(den_y);
        const t = x.mul(y);

        if (sr.was_square == 0 or t.isNegative() == 1 or y.isZero() == 1) {
            return RistrettoError.InvalidEncoding;
        }
        return .{ .inner = .{ .X = x, .Y = y, .Z = Fe51.ONE, .T = t } };
    }

    pub fn fromUniformBytes(bytes: *const [64]u8) RistrettoPoint {
        var b0 = bytes[0..32].*;
        var b1 = bytes[32..64].*;
        b0[31] &= 0x7F;
        b1[31] &= 0x7F;
        const p0 = elligatorMap(Fe51.fromBytes(&b0));
        const p1 = elligatorMap(Fe51.fromBytes(&b1));
        return .{ .inner = p0.add(p1) };
    }

    pub fn ctEq(a: RistrettoPoint, b: RistrettoPoint) bool {
        const ab = a.toBytes();
        const bb = b.toBytes();
        return ct.ctEqualFixed(POINT_LEN, &ab, &bb);
    }

    pub fn isIdentity(self: RistrettoPoint) bool {
        const bytes = self.toBytes();
        return ct.ctIsZeroFixed(POINT_LEN, &bytes);
    }
};

pub fn hashToCurve(pk_bytes: *const [POINT_LEN]u8, alpha: []const u8) RistrettoPoint {
    const digest = Sha512.hash(&.{ H2C_DOMAIN, pk_bytes, alpha });
    return RistrettoPoint.fromUniformBytes(&digest);
}

pub fn proofToHash(gamma: RistrettoPoint) [OUTPUT_LEN]u8 {
    const gamma_bytes = gamma.toBytes();
    return Sha512.hash(&.{ OUTPUT_DOMAIN, &gamma_bytes });
}

fn computeChallenge(
    pk_bytes: *const [POINT_LEN]u8,
    h_bytes: *const [POINT_LEN]u8,
    gamma_bytes: *const [POINT_LEN]u8,
    u_bytes: *const [POINT_LEN]u8,
    v_bytes: *const [POINT_LEN]u8,
) [16]u8 {
    const digest = Sha512.hash(&.{
        CHALLENGE_DOMAIN,
        pk_bytes,
        h_bytes,
        gamma_bytes,
        u_bytes,
        v_bytes,
    });
    return digest[0..16].*;
}

pub fn secretKeyToScalar(sk_seed: *const [32]u8) Scalar25519 {
    var h = Sha512.hash(&.{ "PM-ECVRF-SK", sk_seed });
    defer ct.secureZero(&h);
    return Scalar25519.fromBytesModOrderWide(&h);
}

pub fn publicKeyFromScalar(sk: Scalar25519) [POINT_LEN]u8 {
    return RistrettoPoint.scalarMulBase(sk).toBytes();
}

pub fn proveWithScalar(sk: Scalar25519, alpha: []const u8) [PROOF_LEN]u8 {
    const pk_bytes = publicKeyFromScalar(sk);
    const h_pt = hashToCurve(&pk_bytes, alpha);
    const h_bytes = h_pt.toBytes();
    const gamma_pt = h_pt.scalarMul(sk);
    const gamma_bytes = gamma_pt.toBytes();

    var sk_bytes = sk.toBytes();
    defer ct.secureZero(&sk_bytes);
    var k_hash = Sha512.hash(&.{ NONCE_DOMAIN, &sk_bytes, &h_bytes });
    defer ct.secureZero(&k_hash);
    const k_sc = Scalar25519.fromBytesModOrderWide(&k_hash);

    const u_bytes = RistrettoPoint.scalarMulBase(k_sc).toBytes();
    const v_bytes = h_pt.scalarMul(k_sc).toBytes();

    const c_16 = computeChallenge(&pk_bytes, &h_bytes, &gamma_bytes, &u_bytes, &v_bytes);
    const c_sc = Scalar25519.fromU128Le(&c_16);
    const s_sc = k_sc.add(c_sc.mul(sk));
    const s_bytes = s_sc.toBytes();

    var proof: [PROOF_LEN]u8 = undefined;
    @memcpy(proof[0..32], &gamma_bytes);
    @memcpy(proof[32..48], &c_16);
    @memcpy(proof[48..80], &s_bytes);
    return proof;
}

pub fn prove(sk_seed: *const [32]u8, alpha: []const u8) [PROOF_LEN]u8 {
    const sk = secretKeyToScalar(sk_seed);
    return proveWithScalar(sk, alpha);
}

pub fn verify(
    pk_bytes: *const [POINT_LEN]u8,
    alpha: []const u8,
    proof: *const [PROOF_LEN]u8,
) RistrettoError![OUTPUT_LEN]u8 {
    const y_pt = try RistrettoPoint.fromBytes(pk_bytes);
    if (y_pt.isIdentity()) {
        return RistrettoError.IdentityPublicKey;
    }
    const gamma_pt = try RistrettoPoint.fromBytes(proof[0..32]);
    const c_16: *const [16]u8 = proof[32..48];
    const s_sc = Scalar25519.fromCanonicalBytes(proof[48..80]) catch {
        return RistrettoError.NonCanonicalScalar;
    };
    const c_sc = Scalar25519.fromU128Le(c_16);

    const h_pt = hashToCurve(pk_bytes, alpha);
    const h_bytes = h_pt.toBytes();
    const u_pt = RistrettoPoint.scalarMulBase(s_sc).sub(y_pt.scalarMul(c_sc));
    const v_pt = h_pt.scalarMul(s_sc).sub(gamma_pt.scalarMul(c_sc));
    const u_bytes = u_pt.toBytes();
    const v_bytes = v_pt.toBytes();

    const c_check = computeChallenge(pk_bytes, &h_bytes, proof[0..32], &u_bytes, &v_bytes);
    if (!ct.ctEqualFixed(16, c_16, &c_check)) {
        return RistrettoError.InvalidProof;
    }
    return proofToHash(gamma_pt);
}

pub export fn pm_ecvrf_public_key(sk_seed: *const [32]u8, pk_out: *[POINT_LEN]u8) void {
    pk_out.* = publicKeyFromScalar(secretKeyToScalar(sk_seed));
}

pub export fn pm_ecvrf_prove(
    sk_seed: *const [32]u8,
    alpha: [*]const u8,
    alpha_len: usize,
    proof_out: *[PROOF_LEN]u8,
) void {
    proof_out.* = prove(sk_seed, alpha[0..alpha_len]);
}

pub export fn pm_ecvrf_verify(
    pk_bytes: *const [POINT_LEN]u8,
    alpha: [*]const u8,
    alpha_len: usize,
    proof: *const [PROOF_LEN]u8,
    output_out: *[OUTPUT_LEN]u8,
) u32 {
    const beta = verify(pk_bytes, alpha[0..alpha_len], proof) catch {
        ct.secureZero(output_out);
        return 0;
    };
    output_out.* = beta;
    return 1;
}

test "ristretto255_ecvrf RFC 9496 basepoint, Elligator map, and ECVRF prove/verify" {
    const bp_bytes = RistrettoPoint.basepoint().toBytes();
    const exp_bp = [32]u8{
        0xe2, 0xf2, 0xae, 0x0a, 0x6a, 0xbc, 0x4e, 0x71,
        0xa8, 0x84, 0xa9, 0x61, 0xc5, 0x00, 0x51, 0x5f,
        0x58, 0xe3, 0x0b, 0x6a, 0xa5, 0x82, 0xdd, 0x8d,
        0xb6, 0xa6, 0x59, 0x45, 0xe0, 0x8d, 0x2d, 0x76,
    };
    try std.testing.expectEqual(exp_bp, bp_bytes);
    const bp_dec = try RistrettoPoint.fromBytes(&bp_bytes);
    try std.testing.expect(bp_dec.ctEq(RistrettoPoint.basepoint()));

    const rfc_uniform = [64]u8{
        0x5d, 0x1b, 0xe0, 0x9e, 0x3d, 0x0c, 0x82, 0xfc,
        0x53, 0x81, 0x12, 0x49, 0x0e, 0x35, 0x70, 0x19,
        0x79, 0xd9, 0x9e, 0x06, 0xca, 0x3e, 0x2b, 0x5b,
        0x54, 0xbf, 0xfe, 0x8b, 0x4d, 0xc7, 0x72, 0xc1,
        0x4d, 0x98, 0xb6, 0x96, 0xa1, 0xbb, 0xfb, 0x5c,
        0xa3, 0x2c, 0x43, 0x6c, 0xc6, 0x1c, 0x16, 0x56,
        0x37, 0x90, 0x30, 0x6c, 0x79, 0xea, 0xca, 0x77,
        0x05, 0x66, 0x8b, 0x47, 0xdf, 0xfe, 0x5b, 0xb6,
    };
    const exp_mapped = [32]u8{
        0x30, 0x66, 0xf8, 0x2a, 0x1a, 0x74, 0x7d, 0x45,
        0x12, 0x0d, 0x17, 0x40, 0xf1, 0x43, 0x58, 0x53,
        0x1a, 0x8f, 0x04, 0xbb, 0xff, 0xe6, 0xa8, 0x19,
        0xf8, 0x6d, 0xfe, 0x50, 0xf4, 0x4a, 0x0a, 0x46,
    };
    try std.testing.expectEqual(exp_mapped, RistrettoPoint.fromUniformBytes(&rfc_uniform).toBytes());

    const sk_seed = [_]u8{0x2B} ** 32;
    const sk = secretKeyToScalar(&sk_seed);
    const pk = publicKeyFromScalar(sk);
    const proof = prove(&sk_seed, "PlanetaryMesh-Canary-Cohort-42");
    const beta = try verify(&pk, "PlanetaryMesh-Canary-Cohort-42", &proof);

    try std.testing.expectError(
        RistrettoError.InvalidProof,
        verify(&pk, "PlanetaryMesh-Canary-Cohort-43", &proof),
    );
    var bad_proof = proof;
    bad_proof[35] ^= 1;
    try std.testing.expectError(
        RistrettoError.InvalidProof,
        verify(&pk, "PlanetaryMesh-Canary-Cohort-42", &bad_proof),
    );
    try std.testing.expect(!ct.ctIsZeroFixed(OUTPUT_LEN, &beta));
}

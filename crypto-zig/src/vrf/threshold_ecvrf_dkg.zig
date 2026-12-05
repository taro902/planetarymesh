const std = @import("std");
const ct = @import("../constant_time.zig");
const ecvrf = @import("ristretto255_ecvrf.zig");

pub const Scalar25519 = ecvrf.Scalar25519;
pub const RistrettoPoint = ecvrf.RistrettoPoint;
pub const Sha512 = ecvrf.Sha512;

pub const MAX_THRESHOLD: usize = 64;
pub const PARTIAL_PROOF_LEN: usize = 80;

pub const DkgError = error{
    InvalidThreshold,
    InvalidParticipantId,
    DuplicateParticipantId,
    ShareCommitmentMismatch,
    PartialDleqFailed,
    InsufficientPartials,
    MismatchedInputLengths,
};

const DLEQ_NONCE_DOMAIN = "PM-THRESHOLD-ECVRF-DLEQ-NONCE";
const DLEQ_CHALLENGE_DOMAIN = "PM-THRESHOLD-ECVRF-DLEQ-CHALLENGE";

pub const PartialEvaluation = struct {
    participant_id: u32,
    gamma_i: [32]u8,
    challenge_c: [16]u8,
    response_s: [32]u8,
};

pub fn evalPolynomial(coeffs: []const Scalar25519, participant_id: u32) DkgError!Scalar25519 {
    if (participant_id == 0) {
        return DkgError.InvalidParticipantId;
    }
    if (coeffs.len == 0 or coeffs.len > MAX_THRESHOLD) {
        return DkgError.InvalidThreshold;
    }
    const x = Scalar25519.fromU64(@as(u64, participant_id));
    var acc = Scalar25519.ZERO;
    var i: usize = coeffs.len;
    while (i > 0) {
        i -= 1;
        acc = acc.mul(x).add(coeffs[i]);
    }
    return acc;
}

pub fn commitPolynomial(
    coeffs: []const Scalar25519,
    commitments_out: []RistrettoPoint,
) DkgError!void {
    if (coeffs.len == 0 or coeffs.len > MAX_THRESHOLD) {
        return DkgError.InvalidThreshold;
    }
    if (commitments_out.len != coeffs.len) {
        return DkgError.MismatchedInputLengths;
    }
    var i: usize = 0;
    while (i < coeffs.len) : (i += 1) {
        commitments_out[i] = RistrettoPoint.scalarMulBase(coeffs[i]);
    }
}

pub fn expectedPublicShare(
    participant_id: u32,
    commitments: []const RistrettoPoint,
) DkgError!RistrettoPoint {
    if (participant_id == 0) {
        return DkgError.InvalidParticipantId;
    }
    if (commitments.len == 0 or commitments.len > MAX_THRESHOLD) {
        return DkgError.InvalidThreshold;
    }
    const x = Scalar25519.fromU64(@as(u64, participant_id));
    var acc = RistrettoPoint.IDENTITY;
    var i: usize = commitments.len;
    while (i > 0) {
        i -= 1;
        acc = acc.scalarMul(x).add(commitments[i]);
    }
    return acc;
}

pub fn verifyFeldmanShare(
    participant_id: u32,
    share: Scalar25519,
    commitments: []const RistrettoPoint,
) DkgError!void {
    const expected = try expectedPublicShare(participant_id, commitments);
    const actual = RistrettoPoint.scalarMulBase(share);
    if (!actual.ctEq(expected)) {
        return DkgError.ShareCommitmentMismatch;
    }
}

pub fn lagrangeCoefficientAtZero(
    participant_id: u32,
    all_ids: []const u32,
) DkgError!Scalar25519 {
    if (participant_id == 0) {
        return DkgError.InvalidParticipantId;
    }
    if (all_ids.len == 0 or all_ids.len > MAX_THRESHOLD) {
        return DkgError.InvalidThreshold;
    }

    const xi = Scalar25519.fromU64(@as(u64, participant_id));
    var num = Scalar25519.ONE;
    var den = Scalar25519.ONE;
    var seen_self: usize = 0;

    var idx: usize = 0;
    while (idx < all_ids.len) : (idx += 1) {
        const other_id = all_ids[idx];
        if (other_id == 0) {
            return DkgError.InvalidParticipantId;
        }
        if (other_id == participant_id) {
            seen_self += 1;
            if (seen_self > 1) {
                return DkgError.DuplicateParticipantId;
            }
            continue;
        }
        const xj = Scalar25519.fromU64(@as(u64, other_id));
        num = num.mul(xj);
        den = den.mul(xj.sub(xi));
    }

    if (seen_self != 1) {
        return DkgError.InvalidParticipantId;
    }
    return num.mul(den.inv());
}

fn dleqChallenge(
    group_pk: *const [32]u8,
    participant_pk: *const [32]u8,
    h_bytes: *const [32]u8,
    gamma_i: *const [32]u8,
    u_bytes: *const [32]u8,
    v_bytes: *const [32]u8,
) [16]u8 {
    const digest = Sha512.hash(&.{
        DLEQ_CHALLENGE_DOMAIN,
        group_pk,
        participant_pk,
        h_bytes,
        gamma_i,
        u_bytes,
        v_bytes,
    });
    return digest[0..16].*;
}

pub fn evalPartialVrf(
    participant_id: u32,
    share: Scalar25519,
    group_pk_bytes: *const [32]u8,
    alpha: []const u8,
) DkgError!PartialEvaluation {
    if (participant_id == 0) {
        return DkgError.InvalidParticipantId;
    }
    const pk_i_bytes = RistrettoPoint.scalarMulBase(share).toBytes();
    const h_pt = ecvrf.hashToCurve(group_pk_bytes, alpha);
    const h_bytes = h_pt.toBytes();
    const gamma_i_bytes = h_pt.scalarMul(share).toBytes();

    var share_bytes = share.toBytes();
    defer ct.secureZero(&share_bytes);
    var k_hash = Sha512.hash(&.{ DLEQ_NONCE_DOMAIN, &share_bytes, group_pk_bytes, &h_bytes });
    defer ct.secureZero(&k_hash);
    const k_sc = Scalar25519.fromBytesModOrderWide(&k_hash);

    const u_bytes = RistrettoPoint.scalarMulBase(k_sc).toBytes();
    const v_bytes = h_pt.scalarMul(k_sc).toBytes();

    const c_16 = dleqChallenge(
        group_pk_bytes,
        &pk_i_bytes,
        &h_bytes,
        &gamma_i_bytes,
        &u_bytes,
        &v_bytes,
    );
    const c_sc = Scalar25519.fromU128Le(&c_16);
    const s_sc = k_sc.add(c_sc.mul(share));

    return .{
        .participant_id = participant_id,
        .gamma_i = gamma_i_bytes,
        .challenge_c = c_16,
        .response_s = s_sc.toBytes(),
    };
}

pub fn verifyPartialVrf(
    participant_pk: RistrettoPoint,
    group_pk_bytes: *const [32]u8,
    alpha: []const u8,
    partial: PartialEvaluation,
) DkgError!RistrettoPoint {
    if (partial.participant_id == 0) {
        return DkgError.InvalidParticipantId;
    }
    const gamma_pt = RistrettoPoint.fromBytes(&partial.gamma_i) catch {
        return DkgError.PartialDleqFailed;
    };
    const s_sc = Scalar25519.fromCanonicalBytes(&partial.response_s) catch {
        return DkgError.PartialDleqFailed;
    };
    const c_sc = Scalar25519.fromU128Le(&partial.challenge_c);

    const pk_i_bytes = participant_pk.toBytes();
    const h_pt = ecvrf.hashToCurve(group_pk_bytes, alpha);
    const h_bytes = h_pt.toBytes();

    const u_bytes = RistrettoPoint.scalarMulBase(s_sc)
        .sub(participant_pk.scalarMul(c_sc))
        .toBytes();
    const v_bytes = h_pt.scalarMul(s_sc)
        .sub(gamma_pt.scalarMul(c_sc))
        .toBytes();

    const expected_c = dleqChallenge(
        group_pk_bytes,
        &pk_i_bytes,
        &h_bytes,
        &partial.gamma_i,
        &u_bytes,
        &v_bytes,
    );
    if (!ct.ctEqualFixed(16, &partial.challenge_c, &expected_c)) {
        return DkgError.PartialDleqFailed;
    }
    return gamma_pt;
}

pub fn combinePartialVrfs(
    threshold: usize,
    group_pk_bytes: *const [32]u8,
    alpha: []const u8,
    participant_pks: []const RistrettoPoint,
    partials: []const PartialEvaluation,
) DkgError![ecvrf.OUTPUT_LEN]u8 {
    if (threshold == 0 or threshold > MAX_THRESHOLD) {
        return DkgError.InvalidThreshold;
    }
    if (partials.len < threshold) {
        return DkgError.InsufficientPartials;
    }
    if (participant_pks.len != partials.len) {
        return DkgError.MismatchedInputLengths;
    }

    var ids: [MAX_THRESHOLD]u32 = undefined;
    var verified_gammas: [MAX_THRESHOLD]RistrettoPoint = undefined;
    var i: usize = 0;
    while (i < threshold) : (i += 1) {
        ids[i] = partials[i].participant_id;
        verified_gammas[i] = try verifyPartialVrf(
            participant_pks[i],
            group_pk_bytes,
            alpha,
            partials[i],
        );
    }

    const active_ids = ids[0..threshold];
    var gamma_combined = RistrettoPoint.IDENTITY;
    var j: usize = 0;
    while (j < threshold) : (j += 1) {
        const lambda_j = try lagrangeCoefficientAtZero(active_ids[j], active_ids);
        gamma_combined = gamma_combined.add(verified_gammas[j].scalarMul(lambda_j));
    }
    return ecvrf.proofToHash(gamma_combined);
}

test "threshold_ecvrf_dkg 3-of-5 Feldman VSS, DLEQ, and subset-invariant VRF output" {
    const a0 = ecvrf.secretKeyToScalar(&([_]u8{0x10} ** 32));
    const a1 = ecvrf.secretKeyToScalar(&([_]u8{0x20} ** 32));
    const a2 = ecvrf.secretKeyToScalar(&([_]u8{0x30} ** 32));
    const poly = [_]Scalar25519{ a0, a1, a2 };

    var commitments: [3]RistrettoPoint = undefined;
    try commitPolynomial(&poly, &commitments);
    const group_pk_bytes = commitments[0].toBytes();

    var shares: [5]Scalar25519 = undefined;
    var share_pks: [5]RistrettoPoint = undefined;
    var partials: [5]PartialEvaluation = undefined;
    const alpha = "PlanetaryMesh-Epoch-77-Committee-Beacon";

    for (0..5) |idx| {
        const id: u32 = @intCast(idx + 1);
        shares[idx] = try evalPolynomial(&poly, id);
        try verifyFeldmanShare(id, shares[idx], &commitments);
        share_pks[idx] = try expectedPublicShare(id, &commitments);
        partials[idx] = try evalPartialVrf(id, shares[idx], &group_pk_bytes, alpha);
    }

    const subset_a_pks = [_]RistrettoPoint{ share_pks[0], share_pks[2], share_pks[4] };
    const subset_a_partials = [_]PartialEvaluation{ partials[0], partials[2], partials[4] };
    const beta_a = try combinePartialVrfs(3, &group_pk_bytes, alpha, &subset_a_pks, &subset_a_partials);

    const subset_b_pks = [_]RistrettoPoint{ share_pks[1], share_pks[3], share_pks[4] };
    const subset_b_partials = [_]PartialEvaluation{ partials[1], partials[3], partials[4] };
    const beta_b = try combinePartialVrfs(3, &group_pk_bytes, alpha, &subset_b_pks, &subset_b_partials);

    const direct_proof = ecvrf.proveWithScalar(a0, alpha);
    const direct_beta = try ecvrf.verify(&group_pk_bytes, alpha, &direct_proof);

    try std.testing.expectEqual(direct_beta, beta_a);
    try std.testing.expectEqual(beta_a, beta_b);

    var forged = partials[2];
    forged.response_s[0] ^= 1;
    const forged_partials = [_]PartialEvaluation{ partials[0], forged, partials[4] };
    try std.testing.expectError(
        DkgError.PartialDleqFailed,
        combinePartialVrfs(3, &group_pk_bytes, alpha, &subset_a_pks, &forged_partials),
    );
}

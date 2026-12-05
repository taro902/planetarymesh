const std = @import("std");
const ct = @import("../constant_time.zig");
const blake3 = @import("../hash/blake3_simd128.zig");
const hkdf = @import("../hash/hkdf_blake3.zig");
const x25519 = @import("x25519_ct.zig");
const mlkem = @import("ml_kem_768_fips203.zig");

pub const HYBRID_PK_LEN: usize = x25519.PUBLIC_KEY_LEN + mlkem.EK_LEN;
pub const HYBRID_SK_LEN: usize = x25519.SCALAR_LEN + mlkem.DK_LEN;
pub const HYBRID_CT_LEN: usize = x25519.PUBLIC_KEY_LEN + mlkem.CT_LEN;
pub const COMBINED_SS_LEN: usize = 32;

const TRANSCRIPT_DOMAIN = "PlanetaryMesh Hybrid X25519+ML-KEM-768 Transcript";
const COMBINER_DOMAIN = "PlanetaryMesh Hybrid X25519+ML-KEM-768 Combiner";

pub const HybridError = x25519.X25519Error || mlkem.MlKemError;

pub const HybridKeyPair = struct {
    public_key: [HYBRID_PK_LEN]u8,
    secret_key: [HYBRID_SK_LEN]u8,

    pub fn zeroize(self: *HybridKeyPair) void {
        ct.secureZero(&self.secret_key);
    }
};

pub const InitiatorOutput = struct {
    ciphertext: [HYBRID_CT_LEN]u8,
    shared_secret: [COMBINED_SS_LEN]u8,
    transcript_hash: [32]u8,
    session_keys: hkdf.SessionKeyMaterial,

    pub fn zeroize(self: *InitiatorOutput) void {
        ct.secureZero(&self.shared_secret);
        self.session_keys.zeroize();
    }
};

pub const ResponderOutput = struct {
    shared_secret: [COMBINED_SS_LEN]u8,
    transcript_hash: [32]u8,
    session_keys: hkdf.SessionKeyMaterial,

    pub fn zeroize(self: *ResponderOutput) void {
        ct.secureZero(&self.shared_secret);
        self.session_keys.zeroize();
    }
};

fn computeTranscriptHash(
    responder_x_pk: *const [32]u8,
    initiator_x_pk: *const [32]u8,
    mlkem_ek: *const [mlkem.EK_LEN]u8,
    mlkem_ct: *const [mlkem.CT_LEN]u8,
) [32]u8 {
    var h = blake3.Hasher.initDeriveKey(TRANSCRIPT_DOMAIN);
    h.update(responder_x_pk);
    h.update(initiator_x_pk);
    h.update(mlkem_ek);
    h.update(mlkem_ct);
    var out: [32]u8 = undefined;
    h.finalize(&out);
    return out;
}

fn combineSecrets(
    mlkem_ss: *const [32]u8,
    x25519_ss: *const [32]u8,
    transcript_hash: *const [32]u8,
) [COMBINED_SS_LEN]u8 {
    var h = blake3.Hasher.initDeriveKey(COMBINER_DOMAIN);
    h.update(mlkem_ss);
    h.update(x25519_ss);
    h.update(transcript_hash);
    var out: [COMBINED_SS_LEN]u8 = undefined;
    h.finalize(&out);
    return out;
}

pub fn keyGenDeterministic(
    x_sk_seed: *const [32]u8,
    mlkem_d_seed: *const [32]u8,
    mlkem_z_seed: *const [32]u8,
) HybridKeyPair {
    var kp: HybridKeyPair = undefined;
    const x_pk = x25519.publicKeyFromSecret(x_sk_seed);
    var pq = mlkem.keyGenDeterministic(mlkem_d_seed, mlkem_z_seed);
    defer pq.zeroize();

    @memcpy(kp.public_key[0..32], &x_pk);
    @memcpy(kp.public_key[32..HYBRID_PK_LEN], &pq.ek);
    @memcpy(kp.secret_key[0..32], x_sk_seed);
    @memcpy(kp.secret_key[32..HYBRID_SK_LEN], &pq.dk);
    return kp;
}

pub fn initiateDeterministic(
    responder_pk: *const [HYBRID_PK_LEN]u8,
    eph_x_sk: *const [32]u8,
    mlkem_m_seed: *const [32]u8,
) HybridError!InitiatorOutput {
    const responder_x_pk: *const [32]u8 = responder_pk[0..32];
    const responder_ek: *const [mlkem.EK_LEN]u8 = responder_pk[32..HYBRID_PK_LEN];

    const initiator_x_pk = x25519.publicKeyFromSecret(eph_x_sk);
    var x_ss = try x25519.diffieHellman(eph_x_sk, responder_x_pk);
    defer ct.secureZero(&x_ss);

    var pq_enc = try mlkem.encapsDeterministic(responder_ek, mlkem_m_seed);
    defer ct.secureZero(&pq_enc.shared_secret);

    var out: InitiatorOutput = undefined;
    @memcpy(out.ciphertext[0..32], &initiator_x_pk);
    @memcpy(out.ciphertext[32..HYBRID_CT_LEN], &pq_enc.ciphertext);

    out.transcript_hash = computeTranscriptHash(
        responder_x_pk,
        &initiator_x_pk,
        responder_ek,
        &pq_enc.ciphertext,
    );
    out.shared_secret = combineSecrets(&pq_enc.shared_secret, &x_ss, &out.transcript_hash);
    out.session_keys = hkdf.deriveSessionKeys(&out.shared_secret, &out.transcript_hash);
    return out;
}

pub fn respond(
    responder_sk: *const [HYBRID_SK_LEN]u8,
    responder_pk: *const [HYBRID_PK_LEN]u8,
    ciphertext: *const [HYBRID_CT_LEN]u8,
) HybridError!ResponderOutput {
    const responder_x_sk: *const [32]u8 = responder_sk[0..32];
    const responder_dk: *const [mlkem.DK_LEN]u8 = responder_sk[32..HYBRID_SK_LEN];
    const responder_x_pk: *const [32]u8 = responder_pk[0..32];
    const responder_ek: *const [mlkem.EK_LEN]u8 = responder_pk[32..HYBRID_PK_LEN];

    const initiator_x_pk: *const [32]u8 = ciphertext[0..32];
    const mlkem_ct: *const [mlkem.CT_LEN]u8 = ciphertext[32..HYBRID_CT_LEN];

    var x_ss = try x25519.diffieHellman(responder_x_sk, initiator_x_pk);
    defer ct.secureZero(&x_ss);

    var pq_ss = try mlkem.decaps(responder_dk, mlkem_ct);
    defer ct.secureZero(&pq_ss);

    const transcript_hash = computeTranscriptHash(
        responder_x_pk,
        initiator_x_pk,
        responder_ek,
        mlkem_ct,
    );
    const shared_secret = combineSecrets(&pq_ss, &x_ss, &transcript_hash);
    const session_keys = hkdf.deriveSessionKeys(&shared_secret, &transcript_hash);

    return .{
        .shared_secret = shared_secret,
        .transcript_hash = transcript_hash,
        .session_keys = session_keys,
    };
}

pub export fn pm_hybrid_kex_keygen(
    x_sk_seed: *const [32]u8,
    mlkem_d_seed: *const [32]u8,
    mlkem_z_seed: *const [32]u8,
    pk_out: *[HYBRID_PK_LEN]u8,
    sk_out: *[HYBRID_SK_LEN]u8,
) void {
    var kp = keyGenDeterministic(x_sk_seed, mlkem_d_seed, mlkem_z_seed);
    pk_out.* = kp.public_key;
    sk_out.* = kp.secret_key;
    kp.zeroize();
}

pub export fn pm_hybrid_kex_initiate(
    responder_pk: *const [HYBRID_PK_LEN]u8,
    eph_x_sk: *const [32]u8,
    mlkem_m_seed: *const [32]u8,
    ct_out: *[HYBRID_CT_LEN]u8,
    ss_out: *[COMBINED_SS_LEN]u8,
) u32 {
    var res = initiateDeterministic(responder_pk, eph_x_sk, mlkem_m_seed) catch return 0;
    ct_out.* = res.ciphertext;
    ss_out.* = res.shared_secret;
    res.zeroize();
    return 1;
}

pub export fn pm_hybrid_kex_respond(
    responder_sk: *const [HYBRID_SK_LEN]u8,
    responder_pk: *const [HYBRID_PK_LEN]u8,
    ciphertext: *const [HYBRID_CT_LEN]u8,
    ss_out: *[COMBINED_SS_LEN]u8,
) u32 {
    var res = respond(responder_sk, responder_pk, ciphertext) catch return 0;
    ss_out.* = res.shared_secret;
    res.zeroize();
    return 1;
}

comptime {
    if (HYBRID_PK_LEN != 1_216) @compileError("hybrid public key must be 1216 bytes");
    if (HYBRID_SK_LEN != 2_432) @compileError("hybrid secret key must be 2432 bytes");
    if (HYBRID_CT_LEN != 1_120) @compileError("hybrid ciphertext must fit exact 1120-byte wire payload");
}

test "hybrid_session_kex X25519+ML-KEM-768 agreement and tamper divergence" {
    const x_sk = [_]u8{0x11} ** 32;
    const d_seed = [_]u8{0x22} ** 32;
    const z_seed = [_]u8{0x33} ** 32;
    const eph_sk = [_]u8{0x44} ** 32;
    const m_seed = [_]u8{0x55} ** 32;

    var kp = keyGenDeterministic(&x_sk, &d_seed, &z_seed);
    defer kp.zeroize();

    var init_res = try initiateDeterministic(&kp.public_key, &eph_sk, &m_seed);
    defer init_res.zeroize();

    var resp_res = try respond(&kp.secret_key, &kp.public_key, &init_res.ciphertext);
    defer resp_res.zeroize();

    try std.testing.expectEqual(init_res.transcript_hash, resp_res.transcript_hash);
    try std.testing.expectEqual(init_res.shared_secret, resp_res.shared_secret);
    try std.testing.expectEqual(init_res.session_keys.tx_aead_key, resp_res.session_keys.tx_aead_key);
    try std.testing.expectEqual(init_res.session_keys.hop_siphash_key, resp_res.session_keys.hop_siphash_key);

    var bad_ct = init_res.ciphertext;
    bad_ct[40] ^= 0x80;
    var bad_resp = try respond(&kp.secret_key, &kp.public_key, &bad_ct);
    defer bad_resp.zeroize();
    try std.testing.expect(!ct.ctEqualFixed(32, &init_res.shared_secret, &bad_resp.shared_secret));
}

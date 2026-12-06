const std = @import("std");
const frost = @import("frost_ristretto255.zig");
const mldsa = @import("ml_dsa_65_fips204.zig");

const Sha512 = frost.Sha512;
const Scalar = frost.Scalar;
const ExtPoint = frost.ExtPoint;

pub const ED25519_PK_BYTES: usize = 32;
pub const ED25519_SK_BYTES: usize = 32;
pub const ED25519_SIG_BYTES: usize = 64;
pub const HYBRID_SIG_BYTES: usize = ED25519_SIG_BYTES + mldsa.SIG_BYTES;

const MANIFEST_DOMAIN = "planetarymesh:manifest-v1";

pub fn ed25519PublicKeyFromSeed(seed: *const [32]u8) [32]u8 {
    var st = Sha512.init();
    st.update(seed);
    var h = st.final();
    h[0] &= 248;
    h[31] &= 127;
    h[31] |= 64;
    const a_sc = Scalar.fromBytesModOrder(h[0..32]);
    return ExtPoint.baseMul(a_sc).edEncode();
}

pub fn ed25519Sign(out_sig: *[64]u8, seed: *const [32]u8, msg: []const u8) void {
    var st = Sha512.init();
    st.update(seed);
    var h = st.final();
    h[0] &= 248;
    h[31] &= 127;
    h[31] |= 64;
    const a_sc = Scalar.fromBytesModOrder(h[0..32]);
    const pk = ExtPoint.baseMul(a_sc).edEncode();

    var st_r = Sha512.init();
    st_r.update(h[32..64]);
    st_r.update(msg);
    const r_hash = st_r.final();
    const r_sc = Scalar.fromBytesWide(&r_hash);
    const r_enc = ExtPoint.baseMul(r_sc).edEncode();

    var st_k = Sha512.init();
    st_k.update(&r_enc);
    st_k.update(&pk);
    st_k.update(msg);
    const k_hash = st_k.final();
    const k_sc = Scalar.fromBytesWide(&k_hash);

    const s_sc = r_sc.add(k_sc.mul(a_sc));
    const s_bytes = s_sc.toBytes();
    @memcpy(out_sig[0..32], &r_enc);
    @memcpy(out_sig[32..64], &s_bytes);
    @memset(&h, 0);
}

pub fn ed25519Verify(pk: *const [32]u8, msg: []const u8, sig: *const [64]u8) bool {
    const a_pt = ExtPoint.edDecode(pk) orelse return false;
    const r_pt = ExtPoint.edDecode(sig[0..32]) orelse return false;
    const s_sc = Scalar.fromBytesCanonical(sig[32..64]) orelse return false;

    var st_k = Sha512.init();
    st_k.update(sig[0..32]);
    st_k.update(pk);
    st_k.update(msg);
    const k_hash = st_k.final();
    const k_sc = Scalar.fromBytesWide(&k_hash);

    const lhs = ExtPoint.baseMul(s_sc).edEncode();
    const rhs = r_pt.add(a_pt.scalarMul(k_sc)).edEncode();
    return frost.ctEqualBytes(&lhs, &rhs);
}

fn manifestDigest(manifest: []const u8) [64]u8 {
    var st = Sha512.init();
    st.update(MANIFEST_DOMAIN);
    var len_le: [8]u8 = undefined;
    std.mem.writeInt(u64, &len_le, @as(u64, manifest.len), .little);
    st.update(&len_le);
    st.update(manifest);
    return st.final();
}

pub export fn pm_hybrid_manifest_sign(
    out_hybrid_sig: *[HYBRID_SIG_BYTES]u8,
    ed_seed: *const [ED25519_SK_BYTES]u8,
    mldsa_sk: *const [mldsa.SK_BYTES]u8,
    mldsa_rnd: *const [32]u8,
    manifest_ptr: [*]const u8,
    manifest_len: usize,
) void {
    const digest = manifestDigest(manifest_ptr[0..manifest_len]);
    var ed_sig: [ED25519_SIG_BYTES]u8 = undefined;
    ed25519Sign(&ed_sig, ed_seed, &digest);
    @memcpy(out_hybrid_sig[0..ED25519_SIG_BYTES], &ed_sig);
    mldsa.pm_mldsa65_sign(
        out_hybrid_sig[ED25519_SIG_BYTES..][0..mldsa.SIG_BYTES],
        mldsa_sk,
        &digest,
        digest.len,
        mldsa_rnd,
    );
}

pub export fn pm_hybrid_manifest_verify(
    ed_pk: *const [ED25519_PK_BYTES]u8,
    mldsa_pk: *const [mldsa.PK_BYTES]u8,
    manifest_ptr: [*]const u8,
    manifest_len: usize,
    hybrid_sig: *const [HYBRID_SIG_BYTES]u8,
) i32 {
    const digest = manifestDigest(manifest_ptr[0..manifest_len]);
    const ed_ok: u8 = if (ed25519Verify(ed_pk, &digest, hybrid_sig[0..ED25519_SIG_BYTES])) 1 else 0;
    const pq_ok: u8 = if (mldsa.pm_mldsa65_verify(
        mldsa_pk,
        &digest,
        digest.len,
        hybrid_sig[ED25519_SIG_BYTES..][0..mldsa.SIG_BYTES],
    ) == 0) 1 else 0;
    return if ((ed_ok & pq_ok) == 1) 0 else -1;
}

test "ed25519_rfc8032_test1_and_hybrid_manifest_sign_verify" {
    const sk_rfc = [32]u8{
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60,
        0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
        0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19,
        0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
    };
    const expected_pk = [32]u8{
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7,
        0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
        0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25,
        0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
    };
    const expected_sig = [64]u8{
        0xe5, 0x56, 0x43, 0x00, 0xc3, 0x60, 0xac, 0x72,
        0x90, 0x86, 0xe2, 0xcc, 0x80, 0x6e, 0x82, 0x8a,
        0x84, 0x87, 0x7f, 0x1e, 0xb8, 0xe5, 0xd9, 0x74,
        0xd8, 0x73, 0xe0, 0x65, 0x22, 0x49, 0x01, 0x55,
        0x5f, 0xb8, 0x82, 0x15, 0x90, 0xa3, 0x3b, 0xac,
        0xc6, 0x1e, 0x39, 0x70, 0x1c, 0xf9, 0xb4, 0x6b,
        0xd2, 0x5b, 0xf5, 0xf0, 0x59, 0x5b, 0xbe, 0x24,
        0x65, 0x51, 0x41, 0x43, 0x8e, 0x7a, 0x10, 0x0b,
    };
    const derived_pk = ed25519PublicKeyFromSeed(&sk_rfc);
    try std.testing.expectEqualSlices(u8, &expected_pk, &derived_pk);
    var rfc_sig: [64]u8 = undefined;
    ed25519Sign(&rfc_sig, &sk_rfc, "");
    try std.testing.expectEqualSlices(u8, &expected_sig, &rfc_sig);
    try std.testing.expect(ed25519Verify(&derived_pk, "", &rfc_sig));

    var xi: [32]u8 = undefined;
    for (0..32) |idx| {
        xi[idx] = @intCast(idx + 7);
    }
    const rnd = [_]u8{0} ** 32;
    var pq_pk: [mldsa.PK_BYTES]u8 = undefined;
    var pq_sk: [mldsa.SK_BYTES]u8 = undefined;
    mldsa.pm_mldsa65_keygen(&pq_pk, &pq_sk, &xi);

    const manifest = "PM-GIR-BYTECODE:EPOCH=42:KERNEL=RNS4_FUSED_GEMM_SILU";
    var hsig: [HYBRID_SIG_BYTES]u8 = undefined;
    pm_hybrid_manifest_sign(&hsig, &sk_rfc, &pq_sk, &rnd, manifest.ptr, manifest.len);
    try std.testing.expectEqual(@as(i32, 0), pm_hybrid_manifest_verify(&derived_pk, &pq_pk, manifest.ptr, manifest.len, &hsig));

    hsig[10] ^= 0x01;
    try std.testing.expectEqual(@as(i32, -1), pm_hybrid_manifest_verify(&derived_pk, &pq_pk, manifest.ptr, manifest.len, &hsig));
    hsig[10] ^= 0x01;

    hsig[ED25519_SIG_BYTES + 100] ^= 0x01;
    try std.testing.expectEqual(@as(i32, -1), pm_hybrid_manifest_verify(&derived_pk, &pq_pk, manifest.ptr, manifest.len, &hsig));
}

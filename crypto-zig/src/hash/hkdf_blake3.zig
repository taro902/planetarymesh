const std = @import("std");
const ct = @import("../constant_time.zig");
const blake3 = @import("blake3_simd128.zig");

pub const PRK_LEN: usize = 32;

const EXTRACT_SALT_CONTEXT = "PlanetaryMesh HKDF-BLAKE3 Extract Salt Domain";
const EXPAND_INFO_PREFIX = "PM-HKDF-BLAKE3-EXPAND:";
const SESSION_CONTEXT = "PlanetaryMesh Hybrid X25519+ML-KEM-768 Session Keys";

pub const SessionKeyMaterial = struct {
    tx_aead_key: [32]u8,
    rx_aead_key: [32]u8,
    rlnc_stream_key: [32]u8,
    hm_mac_key: [32]u8,
    hop_siphash_key: [16]u8,

    pub fn zeroize(self: *SessionKeyMaterial) void {
        ct.secureZero(&self.tx_aead_key);
        ct.secureZero(&self.rx_aead_key);
        ct.secureZero(&self.rlnc_stream_key);
        ct.secureZero(&self.hm_mac_key);
        ct.secureZero(&self.hop_siphash_key);
    }
};

pub fn extract(salt: []const u8, ikm: []const u8) [PRK_LEN]u8 {
    var salt_key: [blake3.KEY_LEN]u8 = undefined;
    defer ct.secureZero(&salt_key);
    blake3.deriveKey(EXTRACT_SALT_CONTEXT, salt, &salt_key);
    return blake3.hashKeyed(&salt_key, ikm);
}

pub fn expand(prk: *const [PRK_LEN]u8, info: []const u8, out: []u8) void {
    var h = blake3.Hasher.initKeyed(prk);
    h.update(EXPAND_INFO_PREFIX);
    var len_le: [8]u8 = undefined;
    std.mem.writeInt(u64, &len_le, @intCast(info.len), .little);
    h.update(&len_le);
    h.update(info);
    h.finalize(out);
}

pub fn derive(salt: []const u8, ikm: []const u8, info: []const u8, out: []u8) void {
    var prk = extract(salt, ikm);
    defer ct.secureZero(&prk);
    expand(&prk, info, out);
}

pub fn deriveSessionKeys(
    shared_secret: *const [32]u8,
    transcript_hash: *const [32]u8,
) SessionKeyMaterial {
    var prk = extract(transcript_hash, shared_secret);
    defer ct.secureZero(&prk);

    var block: [144]u8 = undefined;
    defer ct.secureZero(&block);
    expand(&prk, SESSION_CONTEXT, &block);

    var keys: SessionKeyMaterial = undefined;
    @memcpy(&keys.tx_aead_key, block[0..32]);
    @memcpy(&keys.rx_aead_key, block[32..64]);
    @memcpy(&keys.rlnc_stream_key, block[64..96]);
    @memcpy(&keys.hm_mac_key, block[96..128]);
    @memcpy(&keys.hop_siphash_key, block[128..144]);
    return keys;
}

pub export fn pm_hkdf_blake3_extract(
    salt: [*]const u8,
    salt_len: usize,
    ikm: [*]const u8,
    ikm_len: usize,
    out_prk: *[PRK_LEN]u8,
) void {
    out_prk.* = extract(salt[0..salt_len], ikm[0..ikm_len]);
}

pub export fn pm_hkdf_blake3_expand(
    prk: *const [PRK_LEN]u8,
    info: [*]const u8,
    info_len: usize,
    out: [*]u8,
    out_len: usize,
) void {
    expand(prk, info[0..info_len], out[0..out_len]);
}

pub export fn pm_hkdf_blake3_derive(
    salt: [*]const u8,
    salt_len: usize,
    ikm: [*]const u8,
    ikm_len: usize,
    info: [*]const u8,
    info_len: usize,
    out: [*]u8,
    out_len: usize,
) void {
    derive(salt[0..salt_len], ikm[0..ikm_len], info[0..info_len], out[0..out_len]);
}

test "hkdf_blake3 domain separation, determinism, and session schedule" {
    const secret = [_]u8{0x42} ** 32;
    const transcript = [_]u8{0x99} ** 32;
    var keys_a = deriveSessionKeys(&secret, &transcript);
    defer keys_a.zeroize();
    var keys_b = deriveSessionKeys(&secret, &transcript);
    defer keys_b.zeroize();

    try std.testing.expectEqualSlices(u8, &keys_a.tx_aead_key, &keys_b.tx_aead_key);
    try std.testing.expect(!ct.ctEqualFixed(32, &keys_a.tx_aead_key, &keys_a.rx_aead_key));
    try std.testing.expect(!ct.ctEqualFixed(32, &keys_a.rlnc_stream_key, &keys_a.hm_mac_key));

    var out_a: [96]u8 = undefined;
    var out_b: [96]u8 = undefined;
    derive("salt-1", &secret, "info-a", &out_a);
    derive("salt-1", &secret, "info-b", &out_b);
    try std.testing.expect(!ct.ctEqualSlices(&out_a, &out_b));

    keys_a.zeroize();
    try std.testing.expect(ct.ctIsZeroFixed(32, &keys_a.tx_aead_key));
    try std.testing.expect(ct.ctIsZeroFixed(16, &keys_a.hop_siphash_key));
}
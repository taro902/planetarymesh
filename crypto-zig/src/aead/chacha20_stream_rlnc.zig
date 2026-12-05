const std = @import("std");
const ct = @import("../constant_time.zig");
const blake3 = @import("../hash/blake3_simd128.zig");
const chacha = @import("chacha20_poly1305_simd.zig");

pub const KEY_LEN: usize = 32;
pub const RLNC_CIPHERTEXT_LEN: usize = 1_072;
pub const RLNC_WINDOW_SIZE: usize = 32;

const SYMBOL_KEY_CONTEXT = "PlanetaryMesh RLNC ChaCha20 Per-Generation Stream Key";

pub fn deriveGenerationKey(
    master_stream_key: *const [KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
) [KEY_LEN]u8 {
    var msg: [KEY_LEN + 10]u8 = undefined;
    defer ct.secureZero(&msg);
    @memcpy(msg[0..KEY_LEN], master_stream_key);
    std.mem.writeInt(u64, msg[KEY_LEN..][0..8], object_id, .big);
    std.mem.writeInt(u16, msg[KEY_LEN + 8 ..][0..2], generation_id, .big);
    var out: [KEY_LEN]u8 = undefined;
    blake3.deriveKey(SYMBOL_KEY_CONTEXT, &msg, &out);
    return out;
}

pub fn buildSymbolNonce(object_id: u64, generation_id: u16, basis_index: u16) [chacha.NONCE_LEN]u8 {
    var nonce: [chacha.NONCE_LEN]u8 = undefined;
    std.mem.writeInt(u64, nonce[0..8], object_id, .big);
    std.mem.writeInt(u16, nonce[8..10], generation_id, .big);
    std.mem.writeInt(u16, nonce[10..12], basis_index, .big);
    return nonce;
}

pub fn cryptBasisSymbol(
    master_stream_key: *const [KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
    basis_index: u16,
    src: *const [RLNC_CIPHERTEXT_LEN]u8,
    dst: *[RLNC_CIPHERTEXT_LEN]u8,
) void {
    var gen_key = deriveGenerationKey(master_stream_key, object_id, generation_id);
    defer ct.secureZero(&gen_key);
    const nonce = buildSymbolNonce(object_id, generation_id, basis_index);
    chacha.xorKeystream(&gen_key, 1, &nonce, dst, src);
}

pub fn cryptGenerationSlice(
    master_stream_key: *const [KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
    basis_index: u16,
    dst: []u8,
    src: []const u8,
) void {
    var gen_key = deriveGenerationKey(master_stream_key, object_id, generation_id);
    defer ct.secureZero(&gen_key);
    const nonce = buildSymbolNonce(object_id, generation_id, basis_index);
    chacha.xorKeystream(&gen_key, 1, &nonce, dst, src);
}

pub export fn pm_rlnc_stream_crypt_1072b(
    master_stream_key: *const [KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
    basis_index: u16,
    src: *const [RLNC_CIPHERTEXT_LEN]u8,
    dst: *[RLNC_CIPHERTEXT_LEN]u8,
) void {
    cryptBasisSymbol(master_stream_key, object_id, generation_id, basis_index, src, dst);
}

test "chacha20_stream_rlnc involution and basis domain separation" {
    const key = [_]u8{0x5A} ** KEY_LEN;
    var plain: [RLNC_CIPHERTEXT_LEN]u8 = undefined;
    for (&plain, 0..) |*b, i| {
        b.* = @intCast((i * 19 + 3) & 0xFF);
    }

    var cipher_0: [RLNC_CIPHERTEXT_LEN]u8 = undefined;
    var cipher_1: [RLNC_CIPHERTEXT_LEN]u8 = undefined;
    var recovered: [RLNC_CIPHERTEXT_LEN]u8 = undefined;

    cryptBasisSymbol(&key, 0x0102_0304_0506_0708, 7, 0, &plain, &cipher_0);
    cryptBasisSymbol(&key, 0x0102_0304_0506_0708, 7, 1, &plain, &cipher_1);
    cryptBasisSymbol(&key, 0x0102_0304_0506_0708, 7, 0, &cipher_0, &recovered);

    try std.testing.expectEqualSlices(u8, &plain, &recovered);
    try std.testing.expect(!ct.ctEqualSlices(&plain, &cipher_0));
    try std.testing.expect(!ct.ctEqualSlices(&cipher_0, &cipher_1));
}

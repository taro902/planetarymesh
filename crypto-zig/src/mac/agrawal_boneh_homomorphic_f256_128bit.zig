const std = @import("std");
const ct = @import("../constant_time.zig");
const gf256 = @import("../fields/gf256_simd128.zig");
const blake3 = @import("../hash/blake3_simd128.zig");

pub const MASTER_KEY_LEN: usize = 32;
pub const COEFF_LEN: usize = 32;
pub const TAG_LEN: usize = 16;
pub const CIPHERTEXT_LEN: usize = 1_072;
pub const BODY_LEN: usize = COEFF_LEN + TAG_LEN + CIPHERTEXT_LEN;

const VECTOR_KEY_DOMAIN = "PlanetaryMesh Agrawal-Boneh HM-MAC F256-128 Vector";
const BASIS_MASK_DOMAIN = "PlanetaryMesh Agrawal-Boneh HM-MAC F256-128 Basis";

pub const GenerationKeyContext = struct {
    r_vectors: [CIPHERTEXT_LEN][TAG_LEN]u8,
    b_masks: [COEFF_LEN][TAG_LEN]u8,

    pub fn init(
        master_key: *const [MASTER_KEY_LEN]u8,
        object_id: u64,
        generation_id: u16,
    ) GenerationKeyContext {
        var ctx: GenerationKeyContext = undefined;
        var seed_buf: [MASTER_KEY_LEN + 10]u8 = undefined;
        defer ct.secureZero(&seed_buf);
        @memcpy(seed_buf[0..MASTER_KEY_LEN], master_key);
        std.mem.writeInt(u64, seed_buf[MASTER_KEY_LEN..][0..8], object_id, .big);
        std.mem.writeInt(u16, seed_buf[MASTER_KEY_LEN + 8 ..][0..2], generation_id, .big);

        var r_flat: [CIPHERTEXT_LEN * TAG_LEN]u8 = undefined;
        blake3.deriveKey(VECTOR_KEY_DOMAIN, &seed_buf, &r_flat);
        var j: usize = 0;
        while (j < CIPHERTEXT_LEN) : (j += 1) {
            @memcpy(&ctx.r_vectors[j], r_flat[j * TAG_LEN ..][0..TAG_LEN]);
        }
        ct.secureZero(&r_flat);

        var b_flat: [COEFF_LEN * TAG_LEN]u8 = undefined;
        blake3.deriveKey(BASIS_MASK_DOMAIN, &seed_buf, &b_flat);
        var i: usize = 0;
        while (i < COEFF_LEN) : (i += 1) {
            @memcpy(&ctx.b_masks[i], b_flat[i * TAG_LEN ..][0..TAG_LEN]);
        }
        ct.secureZero(&b_flat);
        return ctx;
    }

    pub fn zeroize(self: *GenerationKeyContext) void {
        for (&self.r_vectors) |*v| ct.secureZero(v);
        for (&self.b_masks) |*v| ct.secureZero(v);
    }

    pub fn signPacket(
        self: *const GenerationKeyContext,
        coeffs: *const [COEFF_LEN]u8,
        ciphertext: *const [CIPHERTEXT_LEN]u8,
    ) [TAG_LEN]u8 {
        var tag = [_]u8{0} ** TAG_LEN;
        var j: usize = 0;
        while (j < CIPHERTEXT_LEN) : (j += 1) {
            const sym_byte = ciphertext[j];
            const svec = [_]u8{sym_byte} ** TAG_LEN;
            const prod = gf256.mulVec16(&self.r_vectors[j], &svec);
            const t_vec: @Vector(16, u8) = tag;
            const p_vec: @Vector(16, u8) = prod;
            tag = t_vec ^ p_vec;
        }
        var i: usize = 0;
        while (i < COEFF_LEN) : (i += 1) {
            const c_byte = coeffs[i];
            const cvec = [_]u8{c_byte} ** TAG_LEN;
            const prod = gf256.mulVec16(&self.b_masks[i], &cvec);
            const t_vec: @Vector(16, u8) = tag;
            const p_vec: @Vector(16, u8) = prod;
            tag = t_vec ^ p_vec;
        }
        return tag;
    }

    pub fn signBasisPacket(
        self: *const GenerationKeyContext,
        basis_index: usize,
        ciphertext: *const [CIPHERTEXT_LEN]u8,
    ) [TAG_LEN]u8 {
        var coeffs = [_]u8{0} ** COEFF_LEN;
        if (basis_index < COEFF_LEN) {
            coeffs[basis_index] = 1;
        }
        return self.signPacket(&coeffs, ciphertext);
    }

    pub fn verifyPacket(
        self: *const GenerationKeyContext,
        coeffs: *const [COEFF_LEN]u8,
        tag: *const [TAG_LEN]u8,
        ciphertext: *const [CIPHERTEXT_LEN]u8,
    ) bool {
        const expected = self.signPacket(coeffs, ciphertext);
        return ct.ctEqualFixed(TAG_LEN, &expected, tag);
    }
};

pub fn combineTagsLinear(
    out_tag: *[TAG_LEN]u8,
    src_tags: []const [TAG_LEN]u8,
    weights: []const u8,
) void {
    const count = @min(src_tags.len, weights.len);
    var acc = [_]u8{0} ** TAG_LEN;
    var k: usize = 0;
    while (k < count) : (k += 1) {
        const wvec = [_]u8{weights[k]} ** TAG_LEN;
        const prod = gf256.mulVec16(&src_tags[k], &wvec);
        const a_vec: @Vector(16, u8) = acc;
        const p_vec: @Vector(16, u8) = prod;
        acc = a_vec ^ p_vec;
    }
    out_tag.* = acc;
}

pub fn recodeBodyLinear(
    out_coeffs: *[COEFF_LEN]u8,
    out_tag: *[TAG_LEN]u8,
    out_ciphertext: *[CIPHERTEXT_LEN]u8,
    in_coeffs: []const [COEFF_LEN]u8,
    in_tags: []const [TAG_LEN]u8,
    in_ciphertexts: []const [CIPHERTEXT_LEN]u8,
    weights: []const u8,
) void {
    const count = @min(@min(in_coeffs.len, in_tags.len), @min(in_ciphertexts.len, weights.len));
    @memset(out_coeffs, 0);
    @memset(out_tag, 0);
    @memset(out_ciphertext, 0);

    var k: usize = 0;
    while (k < count) : (k += 1) {
        const w = weights[k];
        gf256.mulAccSlice(out_coeffs, &in_coeffs[k], w);
        gf256.mulAccSlice(out_tag, &in_tags[k], w);
        gf256.mulAccSlice(out_ciphertext, &in_ciphertexts[k], w);
    }
}

pub export fn pm_hm_mac_sign(
    master_key: *const [MASTER_KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
    coeffs: *const [COEFF_LEN]u8,
    ciphertext: *const [CIPHERTEXT_LEN]u8,
    tag_out: *[TAG_LEN]u8,
) void {
    var ctx = GenerationKeyContext.init(master_key, object_id, generation_id);
    defer ctx.zeroize();
    tag_out.* = ctx.signPacket(coeffs, ciphertext);
}

pub export fn pm_hm_mac_verify(
    master_key: *const [MASTER_KEY_LEN]u8,
    object_id: u64,
    generation_id: u16,
    coeffs: *const [COEFF_LEN]u8,
    tag: *const [TAG_LEN]u8,
    ciphertext: *const [CIPHERTEXT_LEN]u8,
) u32 {
    var ctx = GenerationKeyContext.init(master_key, object_id, generation_id);
    defer ctx.zeroize();
    return if (ctx.verifyPacket(coeffs, tag, ciphertext)) 1 else 0;
}

comptime {
    if (BODY_LEN != 1_120) @compileError("RLNC body must be 1120 bytes");
    if (CIPHERTEXT_LEN != 67 * 16) @compileError("RLNC ciphertext must be 67 x 16B SIMD");
}

test "agrawal_boneh_homomorphic_f256_128bit linear homomorphism and pollution rejection" {
    const key = [_]u8{0x7C} ** MASTER_KEY_LEN;
    var ctx = GenerationKeyContext.init(&key, 0xCAFE_BABE_1234_5678, 9);
    defer ctx.zeroize();

    var basis_coeffs: [3][COEFF_LEN]u8 = .{
        [_]u8{0} ** COEFF_LEN,
        [_]u8{0} ** COEFF_LEN,
        [_]u8{0} ** COEFF_LEN,
    };
    basis_coeffs[0][0] = 1;
    basis_coeffs[1][1] = 1;
    basis_coeffs[2][2] = 1;

    var basis_ct: [3][CIPHERTEXT_LEN]u8 = undefined;
    var basis_tags: [3][TAG_LEN]u8 = undefined;
    for (0..3) |k| {
        for (&basis_ct[k], 0..) |*byte, idx| {
            byte.* = @intCast(((k + 1) * 53 + idx * 11) & 0xFF);
        }
        basis_tags[k] = ctx.signBasisPacket(k, &basis_ct[k]);
        try std.testing.expect(ctx.verifyPacket(&basis_coeffs[k], &basis_tags[k], &basis_ct[k]));
    }

    const weights = [3]u8{ 0x13, 0xA7, 0x5E };
    var rec_coeffs: [COEFF_LEN]u8 = undefined;
    var rec_tag: [TAG_LEN]u8 = undefined;
    var rec_ct: [CIPHERTEXT_LEN]u8 = undefined;
    recodeBodyLinear(
        &rec_coeffs,
        &rec_tag,
        &rec_ct,
        &basis_coeffs,
        &basis_tags,
        &basis_ct,
        &weights,
    );

    try std.testing.expect(ctx.verifyPacket(&rec_coeffs, &rec_tag, &rec_ct));

    rec_ct[512] ^= 0x01;
    try std.testing.expect(!ctx.verifyPacket(&rec_coeffs, &rec_tag, &rec_ct));
    rec_ct[512] ^= 0x01;
    rec_coeffs[1] ^= 0x02;
    try std.testing.expect(!ctx.verifyPacket(&rec_coeffs, &rec_tag, &rec_ct));
}

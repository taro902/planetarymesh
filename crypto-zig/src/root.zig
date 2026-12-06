const std = @import("std");

pub const constant_time = @import("constant_time.zig");

pub const fields = struct {
    pub const mersenne61 = @import("fields/mersenne61.zig");
    pub const mersenne61_ext2 = @import("fields/mersenne61_ext2.zig");
    pub const gf256_simd128 = @import("fields/gf256_simd128.zig");
    pub const dyadic_phi_rotate61 = @import("fields/dyadic_phi_rotate61.zig");
    pub const garner_mrc_signed = @import("fields/garner_mrc_signed.zig");
};

pub const hash = struct {
    pub const blake3_simd128 = @import("hash/blake3_simd128.zig");
    pub const hkdf_blake3 = @import("hash/hkdf_blake3.zig");
    pub const siphash24_fast_mac = @import("hash/siphash24_fast_mac.zig");
};

pub const aead = struct {
    pub const chacha20_poly1305_simd = @import("aead/chacha20_poly1305_simd.zig");
    pub const chacha20_stream_rlnc = @import("aead/chacha20_stream_rlnc.zig");
};

pub const kex = struct {
    pub const x25519_ct = @import("kex/x25519_ct.zig");
    pub const ml_kem_768_fips203 = @import("kex/ml_kem_768_fips203.zig");
    pub const hybrid_session_kex = @import("kex/hybrid_session_kex.zig");
};

pub const mac = struct {
    pub const agrawal_boneh_homomorphic_f256_128bit = @import("mac/agrawal_boneh_homomorphic_f256_128bit.zig");
};

pub const pow = struct {
    pub const argon2id_64mib_gate = @import("pow/argon2id_64mib_gate.zig");
};

pub const prng = struct {
    pub const philox4x32_10 = @import("prng/philox4x32_10.zig");
};

pub const sign = struct {
    pub const ed25519_batch_verify = @import("sign/ed25519_batch_verify.zig");
    pub const frost_ristretto255 = @import("sign/frost_ristretto255.zig");
    pub const ml_dsa_65_fips204 = @import("sign/ml_dsa_65_fips204.zig");
    pub const hybrid_manifest_sign = @import("sign/hybrid_manifest_sign.zig");
};

pub const vrf = struct {
    pub const ristretto255_ecvrf = @import("vrf/ristretto255_ecvrf.zig");
    pub const threshold_ecvrf_dkg = @import("vrf/threshold_ecvrf_dkg.zig");
};

pub extern "c" fn pm_fiat_mersenne61_mul(a: u64, b: u64) u64;
pub extern "c" fn pm_fiat_m61_ext2_mul(out_c0: *u64, out_c1: *u64, a0: u64, a1: u64, b0: u64, b1: u64) void;
pub extern "c" fn pm_fiat_m61_ext2_sqr(out_c0: *u64, out_c1: *u64, a0: u64, a1: u64) void;
pub extern "c" fn pm_fiat_gf256_mul_simd(out: *[16]u8, a: *const [16]u8, b: *const [16]u8) void;
pub extern fn pm_fiat_curve25519_fe51_carry(limbs: *[5]u64) void;

fn refModuleDecls(comptime M: type) void {
    inline for (@typeInfo(M).@"struct".decls) |decl| {
        _ = @field(M, decl.name);
    }
}

comptime {
    refModuleDecls(constant_time);
    refModuleDecls(fields.mersenne61);
    refModuleDecls(fields.mersenne61_ext2);
    refModuleDecls(fields.gf256_simd128);
    refModuleDecls(fields.dyadic_phi_rotate61);
    refModuleDecls(fields.garner_mrc_signed);
    refModuleDecls(hash.blake3_simd128);
    refModuleDecls(hash.hkdf_blake3);
    refModuleDecls(hash.siphash24_fast_mac);
    refModuleDecls(aead.chacha20_poly1305_simd);
    refModuleDecls(aead.chacha20_stream_rlnc);
    refModuleDecls(kex.x25519_ct);
    refModuleDecls(kex.ml_kem_768_fips203);
    refModuleDecls(kex.hybrid_session_kex);
    refModuleDecls(mac.agrawal_boneh_homomorphic_f256_128bit);
    refModuleDecls(pow.argon2id_64mib_gate);
    refModuleDecls(prng.philox4x32_10);
    refModuleDecls(sign.ed25519_batch_verify);
    refModuleDecls(sign.frost_ristretto255);
    refModuleDecls(sign.ml_dsa_65_fips204);
    refModuleDecls(sign.hybrid_manifest_sign);
    refModuleDecls(vrf.ristretto255_ecvrf);
    refModuleDecls(vrf.threshold_ecvrf_dkg);
}

test {
    std.testing.refAllDecls(constant_time);
    std.testing.refAllDecls(fields.mersenne61);
    std.testing.refAllDecls(fields.mersenne61_ext2);
    std.testing.refAllDecls(fields.gf256_simd128);
    std.testing.refAllDecls(fields.dyadic_phi_rotate61);
    std.testing.refAllDecls(fields.garner_mrc_signed);
    std.testing.refAllDecls(hash.blake3_simd128);
    std.testing.refAllDecls(hash.hkdf_blake3);
    std.testing.refAllDecls(hash.siphash24_fast_mac);
    std.testing.refAllDecls(aead.chacha20_poly1305_simd);
    std.testing.refAllDecls(aead.chacha20_stream_rlnc);
    std.testing.refAllDecls(kex.x25519_ct);
    std.testing.refAllDecls(kex.ml_kem_768_fips203);
    std.testing.refAllDecls(kex.hybrid_session_kex);
    std.testing.refAllDecls(mac.agrawal_boneh_homomorphic_f256_128bit);
    std.testing.refAllDecls(pow.argon2id_64mib_gate);
    std.testing.refAllDecls(prng.philox4x32_10);
    std.testing.refAllDecls(sign.ed25519_batch_verify);
    std.testing.refAllDecls(sign.frost_ristretto255);
    std.testing.refAllDecls(sign.ml_dsa_65_fips204);
    std.testing.refAllDecls(sign.hybrid_manifest_sign);
    std.testing.refAllDecls(vrf.ristretto255_ecvrf);
    std.testing.refAllDecls(vrf.threshold_ecvrf_dkg);
}

test "fiat_curve25519_fe51_carry reduces maximal limbs mod 2^255 - 19" {
    var limbs = [5]u64{
        std.math.maxInt(u64),
        std.math.maxInt(u64),
        std.math.maxInt(u64),
        std.math.maxInt(u64),
        std.math.maxInt(u64),
    };
    pm_fiat_curve25519_fe51_carry(&limbs);
    const mask51: u64 = (@as(u64, 1) << 51) - 1;
    for (limbs) |limb| {
        try std.testing.expect(limb <= mask51);
    }

    var p_limbs = [5]u64{
        mask51 - 18,
        mask51,
        mask51,
        mask51,
        mask51,
    };
    p_limbs[0] += 19;
    pm_fiat_curve25519_fe51_carry(&p_limbs);
    try std.testing.expectEqual([5]u64{ 19, 0, 0, 0, 0 }, p_limbs);
}
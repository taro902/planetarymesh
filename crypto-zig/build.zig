const std = @import("std");

const fiat_ll_sources = [_][]const u8{
    "src/fiat_generated/fiat_curve25519.ll",
    "src/fiat_generated/fiat_gf256.ll",
    "src/fiat_generated/fiat_mersenne61.ll",
    "src/fiat_generated/fiat_mersenne61_ext2.ll",
};

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});
    const relaxed_simd = b.option(
        bool,
        "relaxed-simd",
        "Enable WebAssembly relaxed-simd code generation",
    ) orelse false;

    const build_options = b.addOptions();
    build_options.addOption(bool, "relaxed_simd", relaxed_simd);

    const crypto_mod = b.createModule(.{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
        .pic = if (target.result.os.tag == .freestanding) null else true,
    });
    crypto_mod.addOptions("build_options", build_options);
    crypto_mod.addCSourceFiles(.{
        .files = &fiat_ll_sources,
        .flags = &.{"-O3"},
    });

    const lib = b.addLibrary(.{
        .linkage = .static,
        .name = "pm_crypto",
        .root_module = crypto_mod,
    });
    b.installArtifact(lib);

    const test_mod = b.createModule(.{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
    });
    test_mod.addOptions("build_options", build_options);
    test_mod.addCSourceFiles(.{
        .files = &fiat_ll_sources,
        .flags = &.{"-O3"},
    });

    const tests = b.addTest(.{
        .name = "pm_crypto_tests",
        .root_module = test_mod,
    });
    if (target.result.os.tag != .freestanding) {
        b.installArtifact(tests);
    }

    const run_tests = b.addRunArtifact(tests);
    const test_step = b.step("test", "Execute pm_crypto constant-time unit tests");
    test_step.dependOn(&run_tests.step);

    const mlkem_tests = b.addTest(.{
        .root_module = b.createModule(.{
            .root_source_file = b.path("src/kem/ml_kem_768_fips203.zig"),
            .target = target,
            .optimize = optimize,
        }),
    });
    const run_mlkem_tests = b.addRunArtifact(mlkem_tests);
    test_step.dependOn(&run_mlkem_tests.step);

    const slhdsa_tests = b.addTest(.{
        .root_module = b.createModule(.{
            .root_source_file = b.path("src/sign/slh_dsa_128s_fips205.zig"),
            .target = target,
            .optimize = optimize,
        }),
    });
    const run_slhdsa_tests = b.addRunArtifact(slhdsa_tests);
    test_step.dependOn(&run_slhdsa_tests.step);

    const pq_ratchet_tests = b.addTest(.{
        .root_module = b.createModule(.{
            .root_source_file = b.path("src/kem/pq_epoch_ratchet.zig"),
            .target = target,
            .optimize = optimize,
        }),
    });
    const run_pq_ratchet_tests = b.addRunArtifact(pq_ratchet_tests);
    test_step.dependOn(&run_pq_ratchet_tests.step);
}
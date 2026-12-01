const std = @import("std");

pub fn build(b: *std.Build) void {
    const host_target = b.standardTargetOptions(.{});
    const host_optimize = b.standardOptimizeOption(.{});
    const enable_relaxed_simd = b.option(
        bool,
        "relaxed-simd",
        "Enable WebAssembly relaxed-simd instructions for V8/SpiderMonkey dual-build",
    ) orelse false;

    const wasm_features = std.Target.wasm.featureSet(if (enable_relaxed_simd) &.{
        .atomics,
        .bulk_memory,
        .mutable_globals,
        .nontrapping_fptoint,
        .relaxed_simd,
        .sign_ext,
        .simd128,
        .tail_call,
    } else &.{
        .atomics,
        .bulk_memory,
        .mutable_globals,
        .nontrapping_fptoint,
        .sign_ext,
        .simd128,
        .tail_call,
    });

    const wasm32_target = b.resolveTargetQuery(.{
        .cpu_arch = .wasm32,
        .os_tag = .freestanding,
        .cpu_features_add = wasm_features,
    });

    const wasm64_target = b.resolveTargetQuery(.{
        .cpu_arch = .wasm64,
        .os_tag = .freestanding,
        .cpu_features_add = wasm_features,
    });

    const crypto_host = b.dependency("crypto_zig", .{
        .target = host_target,
        .optimize = host_optimize,
    });
    const crypto_wasm32 = b.dependency("crypto_zig", .{
        .target = wasm32_target,
        .optimize = .ReleaseSmall,
    });
    const crypto_wasm64 = b.dependency("crypto_zig", .{
        .target = wasm64_target,
        .optimize = .ReleaseSmall,
    });

    const install_host = b.addInstallArtifact(crypto_host.artifact("pm_crypto"), .{});
    const install_wasm32 = b.addInstallArtifact(crypto_wasm32.artifact("pm_crypto"), .{
        .dest_dir = .{ .override = .{ .custom = "lib/wasm32" } },
    });
    const install_wasm64 = b.addInstallArtifact(crypto_wasm64.artifact("pm_crypto"), .{
        .dest_dir = .{ .override = .{ .custom = "lib/wasm64" } },
    });

    b.getInstallStep().dependOn(&install_host.step);
    b.getInstallStep().dependOn(&install_wasm32.step);

    const wasm32_step = b.step("wasm32", "Build constant-time crypto static archive for wasm32-freestanding");
    wasm32_step.dependOn(&install_wasm32.step);

    const wasm64_step = b.step("wasm64", "Build constant-time crypto static archive for wasm64-freestanding");
    wasm64_step.dependOn(&install_wasm64.step);

    const host_step = b.step("host", "Build constant-time crypto static archive for native host tests");
    host_step.dependOn(&install_host.step);

    const test_step = b.step("test", "Run all crypto-zig constant-time and finite-field test vectors");
    const run_crypto_tests = b.addRunArtifact(crypto_host.artifact("pm_crypto_tests"));
    test_step.dependOn(&run_crypto_tests.step);
}
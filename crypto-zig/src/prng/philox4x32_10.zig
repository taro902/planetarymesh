const std = @import("std");

pub const ROUNDS: usize = 10;
pub const MUL_A: u32 = 0xD2511F53;
pub const MUL_B: u32 = 0xCD9E8D57;
pub const WEYL_0: u32 = 0x9E3779B9;
pub const WEYL_1: u32 = 0xBB67AE85;

pub inline fn philox4x32Round(ctr: [4]u32, key: [2]u32) [4]u32 {
    const p0: u64 = @as(u64, MUL_A) * @as(u64, ctr[0]);
    const p1: u64 = @as(u64, MUL_B) * @as(u64, ctr[2]);
    const lo0: u32 = @truncate(p0);
    const hi0: u32 = @truncate(p0 >> 32);
    const lo1: u32 = @truncate(p1);
    const hi1: u32 = @truncate(p1 >> 32);
    return .{
        hi1 ^ ctr[1] ^ key[0],
        lo1,
        hi0 ^ ctr[3] ^ key[1],
        lo0,
    };
}

pub fn generateBlock(counter: [4]u32, key: [2]u32) [4]u32 {
    var c = counter;
    var k = key;
    inline for (0..ROUNDS) |r| {
        c = philox4x32Round(c, k);
        if (r + 1 < ROUNDS) {
            k[0] +%= WEYL_0;
            k[1] +%= WEYL_1;
        }
    }
    return c;
}

pub fn uniformF32x4(counter: [4]u32, key: [2]u32) [4]f32 {
    const words = generateBlock(counter, key);
    const scale: f32 = 1.0 / 16_777_216.0;
    return .{
        @as(f32, @floatFromInt(words[0] >> 8)) * scale,
        @as(f32, @floatFromInt(words[1] >> 8)) * scale,
        @as(f32, @floatFromInt(words[2] >> 8)) * scale,
        @as(f32, @floatFromInt(words[3] >> 8)) * scale,
    };
}

pub fn fillBytes(key: [2]u32, initial_counter: [4]u32, out: []u8) void {
    var ctr = initial_counter;
    var pos: usize = 0;
    while (pos < out.len) {
        const block = generateBlock(ctr, key);
        var bytes: [16]u8 = undefined;
        inline for (0..4) |i| {
            std.mem.writeInt(u32, bytes[i * 4 ..][0..4], block[i], .little);
        }
        const take = @min(16, out.len - pos);
        @memcpy(out[pos .. pos + take], bytes[0..take]);
        pos += take;

        ctr[0] +%= 1;
        if (ctr[0] == 0) {
            ctr[1] +%= 1;
            if (ctr[1] == 0) {
                ctr[2] +%= 1;
                if (ctr[2] == 0) {
                    ctr[3] +%= 1;
                }
            }
        }
    }
}

pub export fn pm_philox4x32_10_block(
    counter: *const [4]u32,
    key: *const [2]u32,
    out: *[4]u32,
) void {
    out.* = generateBlock(counter.*, key.*);
}

test "philox4x32_10 Random123 Salmon et al. official reference vectors" {
    const v_zero = generateBlock(.{ 0, 0, 0, 0 }, .{ 0, 0 });
    try std.testing.expectEqual(
        [4]u32{ 0x6627e8d5, 0xe169c58d, 0xbc57ac4c, 0x9b00dbd8 },
        v_zero,
    );

    const v_max = generateBlock(
        .{ 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff },
        .{ 0xffffffff, 0xffffffff },
    );
    try std.testing.expectEqual(
        [4]u32{ 0x408f276d, 0x41c83b0e, 0xa20bc7c6, 0x6d5451fd },
        v_max,
    );

    const v_pi = generateBlock(
        .{ 0x243f6a88, 0x85a308d3, 0x13198a2e, 0x03707344 },
        .{ 0xa4093822, 0x299f31d0 },
    );
    try std.testing.expectEqual(
        [4]u32{ 0xd16cfe09, 0x94fdcceb, 0x5001e420, 0x24126ea1 },
        v_pi,
    );

    const u = uniformF32x4(.{ 1, 2, 3, 4 }, .{ 5, 6 });
    for (u) |f| {
        try std.testing.expect(f >= 0.0 and f < 1.0);
    }
}

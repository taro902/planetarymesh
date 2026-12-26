const std = @import("std");
const builtin = @import("builtin");

pub inline fn valueBarrierU8(x: u8) u8 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u8 = undefined;
    @as(*volatile u8, &tmp).* = x;
    return @as(*const volatile u8, &tmp).*;
}

pub inline fn valueBarrierU16(x: u16) u16 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u16 = undefined;
    @as(*volatile u16, &tmp).* = x;
    return @as(*const volatile u16, &tmp).*;
}

pub inline fn valueBarrierI16(x: i16) i16 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: i16 = undefined;
    @as(*volatile i16, &tmp).* = x;
    return @as(*const volatile i16, &tmp).*;
}

pub inline fn valueBarrierU32(x: u32) u32 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u32 = undefined;
    @as(*volatile u32, &tmp).* = x;
    return @as(*const volatile u32, &tmp).*;
}

pub inline fn valueBarrierU64(x: u64) u64 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u64 = undefined;
    @as(*volatile u64, &tmp).* = x;
    return @as(*const volatile u64, &tmp).*;
}

pub inline fn valueBarrierUsize(x: usize) usize {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: usize = undefined;
    @as(*volatile usize, &tmp).* = x;
    return @as(*const volatile usize, &tmp).*;
}

pub inline fn maskFromBitU8(bit: u8) u8 {
    return valueBarrierU8(0 -% (bit & 1));
}

pub inline fn maskFromBitU32(bit: u32) u32 {
    return valueBarrierU32(0 -% (bit & 1));
}

pub inline fn maskFromBitU64(bit: u64) u64 {
    return valueBarrierU64(0 -% (bit & 1));
}

pub inline fn ctIsNonZeroU8(x: u8) u8 {
    const v = @as(u32, x);
    return valueBarrierU8(@intCast(((v | (0 -% v)) >> 31) & 1));
}

pub inline fn ctIsZeroU8(x: u8) u8 {
    return valueBarrierU8(1 ^ ctIsNonZeroU8(x));
}

pub inline fn ctIsNonZeroU32(x: u32) u32 {
    return valueBarrierU32(((x | (0 -% x)) >> 31) & 1);
}

pub inline fn ctIsZeroU32(x: u32) u32 {
    return valueBarrierU32(1 ^ ctIsNonZeroU32(x));
}

pub inline fn ctIsNonZeroU64(x: u64) u64 {
    return valueBarrierU64(((x | (0 -% x)) >> 63) & 1);
}

pub inline fn ctIsZeroU64(x: u64) u64 {
    return valueBarrierU64(1 ^ ctIsNonZeroU64(x));
}

pub inline fn ctEqU8(a: u8, b: u8) u8 {
    return valueBarrierU8(ctIsZeroU8(a ^ b));
}

pub inline fn ctEqU32(a: u32, b: u32) u32 {
    return valueBarrierU32(ctIsZeroU32(a ^ b));
}

pub inline fn ctEqU64(a: u64, b: u64) u64 {
    return valueBarrierU64(ctIsZeroU64(a ^ b));
}

pub inline fn ctEqUsize(a: usize, b: usize) u8 {
    const x: usize = a ^ b;
    const shift: std.math.Log2Int(usize) = @intCast(@bitSizeOf(usize) - 1);
    const nz: usize = ((x | (0 -% x)) >> shift) & 1;
    return valueBarrierU8(@intCast(1 ^ nz));
}

pub inline fn ctLtU32(a: u32, b: u32) u32 {
    return valueBarrierU32(((a ^ ((a ^ b) | ((a -% b) ^ b))) >> 31) & 1);
}

pub inline fn ctGtU32(a: u32, b: u32) u32 {
    return valueBarrierU32(ctLtU32(b, a));
}

pub inline fn ctGeU32(a: u32, b: u32) u32 {
    return valueBarrierU32(1 ^ ctLtU32(a, b));
}

pub inline fn ctLtU64(a: u64, b: u64) u64 {
    return valueBarrierU64(((a ^ ((a ^ b) | ((a -% b) ^ b))) >> 63) & 1);
}

pub inline fn ctGtU64(a: u64, b: u64) u64 {
    return valueBarrierU64(ctLtU64(b, a));
}

pub inline fn ctGeU64(a: u64, b: u64) u64 {
    return valueBarrierU64(1 ^ ctLtU64(a, b));
}

pub inline fn ctSelectU8(cond_bit: u8, if_true: u8, if_false: u8) u8 {
    const m = maskFromBitU8(cond_bit);
    return (if_true & m) | (if_false & ~m);
}

pub inline fn ctSelectU32(cond_bit: u32, if_true: u32, if_false: u32) u32 {
    const m = maskFromBitU32(cond_bit);
    return (if_true & m) | (if_false & ~m);
}

pub inline fn ctSelectU64(cond_bit: u64, if_true: u64, if_false: u64) u64 {
    const m = maskFromBitU64(cond_bit);
    return (if_true & m) | (if_false & ~m);
}

pub fn ctSwapBytes(cond_bit: u8, a: []u8, b: []u8) void {
    const len = @min(a.len, b.len);
    const m = maskFromBitU8(cond_bit);
    var i: usize = 0;
    while (i < len) : (i += 1) {
        const diff = (a[i] ^ b[i]) & m;
        a[i] ^= diff;
        b[i] ^= diff;
    }
}

pub fn ctCopyBytes(cond_bit: u8, dst: []u8, src: []const u8) void {
    const len = @min(dst.len, src.len);
    const m = maskFromBitU8(cond_bit);
    var i: usize = 0;
    while (i < len) : (i += 1) {
        dst[i] = (src[i] & m) | (dst[i] & ~m);
    }
}

pub fn ctEqualSlices(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) {
        return false;
    }
    var diff: u8 = 0;
    var i: usize = 0;
    while (i < a.len) : (i += 1) {
        diff |= a[i] ^ b[i];
    }
    return valueBarrierU8(ctIsZeroU8(diff)) == 1;
}

pub fn ctEqualFixed(comptime N: usize, a: *const [N]u8, b: *const [N]u8) bool {
    var diff: u8 = 0;
    var i: usize = 0;
    while (i < N) : (i += 1) {
        diff |= a[i] ^ b[i];
    }
    return valueBarrierU8(ctIsZeroU8(diff)) == 1;
}

pub fn ctIsZeroFixed(comptime N: usize, buf: *const [N]u8) bool {
    var acc: u8 = 0;
    var i: usize = 0;
    while (i < N) : (i += 1) {
        acc |= buf[i];
    }
    return valueBarrierU8(ctIsZeroU8(acc)) == 1;
}

pub fn ctLookupTable(
    comptime N: usize,
    comptime M: usize,
    table: *const [N][M]u8,
    index: usize,
) [M]u8 {
    var out = [_]u8{0} ** M;
    var i: usize = 0;
    while (i < N) : (i += 1) {
        const m = maskFromBitU8(ctEqUsize(i, index));
        var j: usize = 0;
        while (j < M) : (j += 1) {
            out[j] |= table[i][j] & m;
        }
    }
    return out;
}

pub fn secureZero(buf: []u8) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u8, &buf[i]).* = 0;
    }
}

pub fn secureZeroU32(buf: []u32) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u32, &buf[i]).* = 0;
    }
}

pub fn secureZeroU64(buf: []u64) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u64, &buf[i]).* = 0;
    }
}

pub export fn pm_ct_equal(a: [*]const u8, b: [*]const u8, len: usize) u32 {
    var diff: u8 = 0;
    var i: usize = 0;
    while (i < len) : (i += 1) {
        diff |= valueBarrierU8(a[i] ^ b[i]);
    }
    return @as(u32, ctIsZeroU8(valueBarrierU8(diff)));
}

pub export fn pm_ct_zeroize(ptr: [*]u8, len: usize) void {
    secureZero(ptr[0..len]);
}

test "constant-time comparisons, select, swap, lookup, and zeroize" {
    const boundaries = [_]u64{
        0,
        1,
        2,
        (@as(u64, 1) << 63) - 1,
        @as(u64, 1) << 63,
        std.math.maxInt(u64) - 1,
        std.math.maxInt(u64),
    };
    for (boundaries) |a| {
        for (boundaries) |b| {
            try std.testing.expectEqual(@as(u64, if (a < b) 1 else 0), ctLtU64(a, b));
            try std.testing.expectEqual(@as(u64, if (a > b) 1 else 0), ctGtU64(a, b));
            try std.testing.expectEqual(@as(u64, if (a >= b) 1 else 0), ctGeU64(a, b));
            try std.testing.expectEqual(@as(u64, if (a == b) 1 else 0), ctEqU64(a, b));
        }
    }

    var x = [4]u8{ 1, 2, 3, 4 };
    var y = [4]u8{ 9, 8, 7, 6 };
    ctSwapBytes(0, &x, &y);
    try std.testing.expectEqual([4]u8{ 1, 2, 3, 4 }, x);
    ctSwapBytes(1, &x, &y);
    try std.testing.expectEqual([4]u8{ 9, 8, 7, 6 }, x);
    try std.testing.expectEqual([4]u8{ 1, 2, 3, 4 }, y);

    const table = [4][3]u8{
        .{ 10, 11, 12 },
        .{ 20, 21, 22 },
        .{ 30, 31, 32 },
        .{ 40, 41, 42 },
    };
    try std.testing.expectEqual([3]u8{ 30, 31, 32 }, ctLookupTable(4, 3, &table, 2));

    secureZero(&x);
    try std.testing.expect(ctIsZeroFixed(4, &x));
}
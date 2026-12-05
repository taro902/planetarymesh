const std = @import("std");

pub const POLY: u16 = 0x11D;
pub const REDUCE_BYTE: u8 = 0x1D;

pub extern fn pm_fiat_gf256_mul_simd(
    out: *[16]u8,
    a: *const [16]u8,
    b: *const [16]u8,
) void;

pub inline fn add(a: u8, b: u8) u8 {
    return a ^ b;
}

pub inline fn mul(a: u8, b: u8) u8 {
    var acc: u8 = 0;
    var cur_a: u8 = a;
    var cur_b: u8 = b;
    comptime var i: usize = 0;
    inline while (i < 8) : (i += 1) {
        const mask_b: u8 = 0 -% (cur_b & 1);
        acc ^= cur_a & mask_b;
        const mask_hi: u8 = 0 -% (cur_a >> 7);
        cur_a = (cur_a << 1) ^ (REDUCE_BYTE & mask_hi);
        cur_b >>= 1;
    }
    return acc;
}

pub inline fn sq(a: u8) u8 {
    return mul(a, a);
}

pub fn inv(a: u8) u8 {
    const a2 = sq(a);
    const a3 = mul(a2, a);
    const a6 = sq(a3);
    const a12 = sq(a6);
    const a15 = mul(a12, a3);
    const a30 = sq(a15);
    const a60 = sq(a30);
    const a120 = sq(a60);
    const a126 = mul(a120, a6);
    const a127 = mul(a126, a);
    return sq(a127);
}

pub inline fn div(a: u8, b: u8) u8 {
    return mul(a, inv(b));
}

pub fn pow(base: u8, exponent: u8) u8 {
    var result: u8 = 1;
    var cur: u8 = base;
    var e: u8 = exponent;
    comptime var i: usize = 0;
    inline while (i < 8) : (i += 1) {
        const mask: u8 = 0 -% (e & 1);
        const prod = mul(result, cur);
        result = (prod & mask) | (result & ~mask);
        cur = sq(cur);
        e >>= 1;
    }
    return result;
}

pub inline fn mulVec16(a: *const [16]u8, b: *const [16]u8) [16]u8 {
    var out: [16]u8 = undefined;
    pm_fiat_gf256_mul_simd(&out, a, b);
    return out;
}

pub fn mulSlice(dst: []u8, src: []const u8, scalar: u8) void {
    const len = @min(dst.len, src.len);
    const svec = [_]u8{scalar} ** 16;
    var i: usize = 0;
    while (i + 16 <= len) : (i += 16) {
        pm_fiat_gf256_mul_simd(dst[i..][0..16], src[i..][0..16], &svec);
    }
    while (i < len) : (i += 1) {
        dst[i] = mul(src[i], scalar);
    }
}

pub fn mulAccSlice(dst: []u8, src: []const u8, scalar: u8) void {
    const len = @min(dst.len, src.len);
    const svec = [_]u8{scalar} ** 16;
    var prod: [16]u8 = undefined;
    var i: usize = 0;
    while (i + 16 <= len) : (i += 16) {
        pm_fiat_gf256_mul_simd(&prod, src[i..][0..16], &svec);
        const d_vec: @Vector(16, u8) = dst[i..][0..16].*;
        const p_vec: @Vector(16, u8) = prod;
        dst[i..][0..16].* = d_vec ^ p_vec;
    }
    while (i < len) : (i += 1) {
        dst[i] ^= mul(src[i], scalar);
    }
}

pub export fn pm_gf256_mul_scalar(a: u8, b: u8) u8 {
    return mul(a, b);
}

pub export fn pm_gf256_inv(a: u8) u8 {
    return inv(a);
}

pub export fn pm_gf256_mul_slice(dst: [*]u8, src: [*]const u8, len: usize, scalar: u8) void {
    mulSlice(dst[0..len], src[0..len], scalar);
}

pub export fn pm_gf256_mul_acc_slice(dst: [*]u8, src: [*]const u8, len: usize, scalar: u8) void {
    mulAccSlice(dst[0..len], src[0..len], scalar);
}

test "gf256_simd128 exhaustive inverse and simd equivalence" {
    try std.testing.expectEqual(@as(u8, 0), inv(0));
    var x: usize = 1;
    while (x < 256) : (x += 1) {
        const xb: u8 = @intCast(x);
        const ix = inv(xb);
        try std.testing.expectEqual(@as(u8, 1), mul(xb, ix));
        try std.testing.expectEqual(ix, pow(xb, 254));
    }

    var a_buf: [1072]u8 = undefined;
    var dst_buf: [1072]u8 = undefined;
    var ref_buf: [1072]u8 = undefined;
    for (&a_buf, 0..) |*byte, idx| {
        byte.* = @intCast((idx * 37 + 13) & 0xFF);
        dst_buf[idx] = @intCast((idx * 17 + 5) & 0xFF);
        ref_buf[idx] = dst_buf[idx] ^ mul(byte.*, 0xB7);
    }
    mulAccSlice(&dst_buf, &a_buf, 0xB7);
    try std.testing.expectEqualSlices(u8, &ref_buf, &dst_buf);
}
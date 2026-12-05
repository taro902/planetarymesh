const std = @import("std");
const ct = @import("../constant_time.zig");

pub const MODULUS: u64 = 0x1FFF_FFFF_FFFF_FFFF;
pub const M8_MOD_P61: u64 = 0x1258_1236_A1E0_CFAA;

pub extern fn pm_fiat_mersenne61_mul(a: u64, b: u64) u64;

pub inline fn canonicalizeBound(r: u64) u64 {
    const carry = (r + 1) >> 61;
    return (r + carry) & MODULUS;
}

pub inline fn reduceU64(x: u64) u64 {
    const s1 = (x & MODULUS) + (x >> 61);
    const s2 = (s1 & MODULUS) + (s1 >> 61);
    return canonicalizeBound(s2);
}

pub inline fn reduceU128(x: u128) u64 {
    const c0: u64 = @intCast(x & MODULUS);
    const c1: u64 = @intCast((x >> 61) & MODULUS);
    const c2: u64 = @intCast(x >> 122);
    const s1 = c0 + c1 + c2;
    const s2 = (s1 & MODULUS) + (s1 >> 61);
    const s3 = (s2 & MODULUS) + (s2 >> 61);
    return canonicalizeBound(s3);
}

pub inline fn add(a: u64, b: u64) u64 {
    const ra = reduceU64(a);
    const rb = reduceU64(b);
    const sum = ra + rb;
    const folded = (sum & MODULUS) + (sum >> 61);
    return canonicalizeBound(folded);
}

pub inline fn neg(a: u64) u64 {
    const ra = reduceU64(a);
    return canonicalizeBound(MODULUS - ra);
}

pub inline fn sub(a: u64, b: u64) u64 {
    const ra = reduceU64(a);
    const rb = reduceU64(b);
    const sum = ra + (MODULUS - rb);
    const folded = (sum & MODULUS) + (sum >> 61);
    return canonicalizeBound(folded);
}

pub inline fn mul(a: u64, b: u64) u64 {
    return pm_fiat_mersenne61_mul(a, b);
}

pub inline fn sq(a: u64) u64 {
    return pm_fiat_mersenne61_mul(a, a);
}

pub inline fn fma(a: u64, b: u64, acc: u64) u64 {
    return add(mul(a, b), acc);
}

pub fn sqN(a: u64, comptime count: usize) u64 {
    var acc = a;
    comptime var i: usize = 0;
    inline while (i < count) : (i += 1) {
        acc = sq(acc);
    }
    return acc;
}

pub fn inv(a: u64) u64 {
    const a1 = reduceU64(a);
    const a2 = mul(sq(a1), a1);
    const a3 = mul(sq(a2), a1);
    const a6 = mul(sqN(a3, 3), a3);
    const a7 = mul(sq(a6), a1);
    const a14 = mul(sqN(a7, 7), a7);
    const a28 = mul(sqN(a14, 14), a14);
    const a29 = mul(sq(a28), a1);
    const a58 = mul(sqN(a29, 29), a29);
    const a59 = mul(sq(a58), a1);
    return mul(sqN(a59, 2), a1);
}

pub fn pow(base: u64, exponent: u64) u64 {
    var result: u64 = 1;
    var cur: u64 = reduceU64(base);
    var e: u64 = exponent;
    var i: usize = 0;
    while (i < 64) : (i += 1) {
        const bit = e & 1;
        const prod = mul(result, cur);
        result = ct.ctSelectU64(bit, prod, result);
        cur = sq(cur);
        e >>= 1;
    }
    return result;
}

pub fn innerProduct(a: []const u64, b: []const u64) u64 {
    const len = @min(a.len, b.len);
    var acc: u64 = 0;
    var i: usize = 0;
    while (i < len) : (i += 1) {
        acc = fma(a[i], b[i], acc);
    }
    return acc;
}

pub fn evalPolyHorner(coeffs_desc: []const u64, x: u64) u64 {
    var acc: u64 = 0;
    var i: usize = 0;
    while (i < coeffs_desc.len) : (i += 1) {
        acc = fma(acc, x, coeffs_desc[i]);
    }
    return acc;
}

pub export fn pm_m61_add(a: u64, b: u64) u64 {
    return add(a, b);
}

pub export fn pm_m61_sub(a: u64, b: u64) u64 {
    return sub(a, b);
}

pub export fn pm_m61_mul(a: u64, b: u64) u64 {
    return mul(a, b);
}

pub export fn pm_m61_inv(a: u64) u64 {
    return inv(a);
}

pub export fn pm_m61_dot(a: [*]const u64, b: [*]const u64, len: usize) u64 {
    return innerProduct(a[0..len], b[0..len]);
}

test "mersenne61 field axioms, boundary reduction, and Fermat inverse" {
    try std.testing.expectEqual(@as(u64, 0), reduceU64(MODULUS));
    try std.testing.expectEqual(@as(u64, 1), reduceU64(MODULUS + 1));
    try std.testing.expectEqual(@as(u64, 7), reduceU64(std.math.maxInt(u64)));
    try std.testing.expectEqual(@as(u64, 0), add(MODULUS - 1, 1));
    try std.testing.expectEqual(MODULUS - 1, sub(0, 1));
    try std.testing.expectEqual(@as(u64, 1), mul(MODULUS - 1, MODULUS - 1));
    try std.testing.expectEqual(@as(u64, 0), inv(0));

    const samples = [_]u64{ 1, 2, 3, 251, 0x1234_5678_9ABC_DEF0, M8_MOD_P61, MODULUS - 1 };
    for (samples) |x| {
        const rx = reduceU64(x);
        const ix = inv(rx);
        try std.testing.expectEqual(@as(u64, 1), mul(rx, ix));
        try std.testing.expectEqual(ix, pow(rx, MODULUS - 2));
    }

    const coeffs = [_]u64{ 3, 5, 7 };
    try std.testing.expectEqual(@as(u64, 3 * 16 + 5 * 4 + 7), evalPolyHorner(&coeffs, 4));
}
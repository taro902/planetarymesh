const std = @import("std");
const ct = @import("../constant_time.zig");
const m61 = @import("mersenne61.zig");

pub const LiftError = error{
    NonFiniteFloat,
};

pub const LiftResult = extern struct {
    value: u64,
    is_finite: u32,
};

pub inline fn rotl61(x: u64, shift: u6) u64 {
    const r = m61.reduceU64(x);
    const s_mod: u6 = @intCast(@as(u8, shift) % 61);
    const rshift: u6 = @intCast(61 - @as(u8, s_mod));
    const rotated = ((r << s_mod) & m61.MODULUS) | (r >> rshift);
    return m61.canonicalizeBound(rotated);
}

pub inline fn rotr61(x: u64, shift: u6) u64 {
    const s_mod: u8 = @as(u8, shift) % 61;
    const left_shift: u6 = @intCast((61 - s_mod) % 61);
    return rotl61(x, left_shift);
}

pub inline fn mulPow2(x: u64, exp2: i32) u64 {
    const rem: u6 = @intCast(@mod(@as(i64, exp2), 61));
    return rotl61(x, rem);
}

pub fn liftF32BitsCt(bits: u32) LiftResult {
    const sign_bit: u64 = @as(u64, bits >> 31);
    const exp_bits: u32 = (bits >> 23) & 0xFF;
    const frac_bits: u32 = bits & 0x007F_FFFF;

    const is_non_finite: u32 = ct.ctEqU32(exp_bits, 0xFF);
    const is_zero_or_subnormal: u64 = @as(u64, ct.ctEqU32(exp_bits, 0));
    const is_normal: u64 = 1 ^ is_zero_or_subnormal;

    const mantissa: u64 = (@as(u64, 1) << 23) | @as(u64, frac_bits);
    const rot_shift: u6 = @intCast((exp_bits + 33) % 61);
    const mag = rotl61(mantissa, rot_shift);
    const masked_mag = ct.ctSelectU64(is_normal, mag, 0);
    const neg_mag = m61.neg(masked_mag);
    const signed_val = ct.ctSelectU64(sign_bit, neg_mag, masked_mag);
    const finite_flag: u32 = 1 ^ is_non_finite;
    const final_val = ct.ctSelectU64(@as(u64, finite_flag), signed_val, 0);

    return .{
        .value = final_val,
        .is_finite = finite_flag,
    };
}

pub fn liftF32(value: f32) LiftError!u64 {
    const res = liftF32BitsCt(@bitCast(value));
    if (res.is_finite == 0) {
        return LiftError.NonFiniteFloat;
    }
    return res.value;
}

pub fn liftSignedI64Pow2(signed_val: i64, exp2: i32) u64 {
    const is_neg: u64 = @intCast(@as(u64, @bitCast(signed_val)) >> 63);
    const raw: u64 = @bitCast(signed_val);
    const abs_mag: u64 = ct.ctSelectU64(is_neg, 0 -% raw, raw);
    const reduced = m61.reduceU64(abs_mag);
    const scaled = mulPow2(reduced, exp2);
    return ct.ctSelectU64(is_neg, m61.neg(scaled), scaled);
}

pub fn liftSignedI128Pow2(signed_val: i128, exp2: i32) u64 {
    const raw: u128 = @bitCast(signed_val);
    const is_neg: u64 = @intCast(raw >> 127);
    const mask: u128 = 0 -% @as(u128, is_neg);
    const abs_mag: u128 = ((0 -% raw) & mask) | (raw & ~mask);
    const reduced = m61.reduceU128(abs_mag);
    const scaled = mulPow2(reduced, exp2);
    return ct.ctSelectU64(is_neg, m61.neg(scaled), scaled);
}

pub export fn pm_dyadic_rotl61(x: u64, shift: u32) u64 {
    return rotl61(x, @intCast(shift % 61));
}

pub export fn pm_dyadic_mul_pow2(x: u64, exp2: i32) u64 {
    return mulPow2(x, exp2);
}

pub export fn pm_dyadic_lift_f32_bits(bits: u32, out_value: *u64) u32 {
    const res = liftF32BitsCt(bits);
    out_value.* = res.value;
    return res.is_finite;
}

test "dyadic_phi_rotate61 ring homomorphism, FTZ, and NaN rejection" {
    try std.testing.expectEqual(@as(u64, 0), try liftF32(0.0));
    try std.testing.expectEqual(@as(u64, 0), try liftF32(-0.0));
    try std.testing.expectEqual(@as(u64, 1), try liftF32(1.0));
    try std.testing.expectEqual(m61.MODULUS - 1, try liftF32(-1.0));
    try std.testing.expectEqual(@as(u64, 2), try liftF32(2.0));
    try std.testing.expectEqual(m61.inv(2), try liftF32(0.5));
    try std.testing.expectEqual(@as(u64, 0), try liftF32(@bitCast(@as(u32, 0x0000_0001))));
    try std.testing.expectError(LiftError.NonFiniteFloat, liftF32(std.math.nan(f32)));
    try std.testing.expectError(LiftError.NonFiniteFloat, liftF32(std.math.inf(f32)));

    const a: f32 = 3.125;
    const b: f32 = -7.875;
    const pa = try liftF32(a);
    const pb = try liftF32(b);
    try std.testing.expectEqual(m61.add(pa, pb), try liftF32(a + b));
    try std.testing.expectEqual(m61.mul(pa, pb), try liftF32(a * b));

    try std.testing.expectEqual(m61.neg(m61.inv(4)), liftSignedI64Pow2(-1, -2));
    try std.testing.expectEqual(@as(u64, 48), liftSignedI64Pow2(3, 4));
}
const std = @import("std");
const ct = @import("../constant_time.zig");
const m61 = @import("mersenne61.zig");

pub const PRIME_COUNT: usize = 8;

pub const PRIMES: [PRIME_COUNT]u32 = .{
    251, 241, 239, 233, 229, 227, 223, 211,
};

pub const M4: u64 = 3_368_562_317;
pub const M8: u64 = 8_239_355_544_127_721_383;
pub const HALF_M8: u64 = 4_119_677_772_063_860_691;
pub const M8_MOD_P61: u64 = 0x1258_1236_A1E0_CFAA;

pub const HALF_THRESHOLDS: [PRIME_COUNT]u32 = .{
    125, 120, 119, 116, 114, 113, 111, 105,
};

pub const PREFIX_PRODUCTS: [PRIME_COUNT]u64 = .{
    1,
    251,
    60_491,
    14_457_349,
    3_368_562_317,
    771_400_770_593,
    175_107_974_924_611,
    39_049_078_408_188_253,
};

pub const PREFIX_PRODUCTS_MOD_P61: [PRIME_COUNT]u64 = .{
    0x1,
    0xFB,
    0xEC4B,
    0xDC_9A05,
    0xC8C8_2E8D,
    0xB3_9B11_A421,
    0x9F42_80A4_8943,
    0x8A_BAEE_0F53_915D,
};

pub const GARNER_INVERSES: [PRIME_COUNT][PRIME_COUNT]u32 = .{
    .{ 0, 0, 0, 0, 0, 0, 0, 0 },
    .{ 217, 0, 0, 0, 0, 0, 0, 0 },
    .{ 20, 120, 0, 0, 0, 0, 0, 0 },
    .{ 13, 204, 39, 0, 0, 0, 0, 0 },
    .{ 177, 210, 23, 172, 0, 0, 0, 0 },
    .{ 123, 146, 19, 38, 114, 0, 0, 0 },
    .{ 8, 62, 14, 67, 186, 56, 0, 0 },
    .{ 153, 204, 98, 48, 129, 66, 88, 0 },
};

pub const GarnerResult = struct {
    digits: [PRIME_COUNT]u8,
    is_negative: bool,
    unsigned_value: u64,
    signed_value: i64,
    mersenne61_value: u64,
};

pub fn decomposeSignedI64(value: i64) [PRIME_COUNT]u8 {
    var out: [PRIME_COUNT]u8 = undefined;
    inline for (0..PRIME_COUNT) |i| {
        const p: i64 = @intCast(PRIMES[i]);
        out[i] = @intCast(@mod(value, p));
    }
    return out;
}

pub fn computeMixedRadixDigits(residues: *const [PRIME_COUNT]u8) [PRIME_COUNT]u8 {
    var v: [PRIME_COUNT]u32 = undefined;
    v[0] = @as(u32, residues[0]) % PRIMES[0];

    inline for (1..PRIME_COUNT) |i| {
        const mi: u32 = PRIMES[i];
        var t: u32 = @as(u32, residues[i]) % mi;
        inline for (0..i) |j| {
            const diff: u32 = t + (2 * mi) - v[j];
            t = (diff * GARNER_INVERSES[i][j]) % mi;
        }
        v[i] = t;
    }

    var digits: [PRIME_COUNT]u8 = undefined;
    inline for (0..PRIME_COUNT) |i| {
        digits[i] = @intCast(v[i]);
    }
    return digits;
}

pub fn isNegativeFromDigitsCt(digits: *const [PRIME_COUNT]u8) u64 {
    var is_neg: u32 = 0;
    inline for (0..PRIME_COUNT) |i| {
        const d: u32 = digits[i];
        const h: u32 = HALF_THRESHOLDS[i];
        const gt = ct.ctGtU32(d, h);
        const eq = ct.ctEqU32(d, h);
        is_neg = gt | (eq & is_neg);
    }
    return @as(u64, is_neg);
}

pub fn reconstruct(residues: *const [PRIME_COUNT]u8) GarnerResult {
    const digits = computeMixedRadixDigits(residues);
    const neg_bit = isNegativeFromDigitsCt(&digits);

    var unsigned_acc: u64 = 0;
    var m61_acc: u64 = 0;
    inline for (0..PRIME_COUNT) |i| {
        const d: u64 = digits[i];
        unsigned_acc += d * PREFIX_PRODUCTS[i];
        m61_acc = m61.fma(d, PREFIX_PRODUCTS_MOD_P61[i], m61_acc);
    }

    const unsigned_i64: i64 = @intCast(unsigned_acc);
    const shifted_i64: i64 = unsigned_i64 - @as(i64, @intCast(M8));
    const signed_bits = ct.ctSelectU64(
        neg_bit,
        @bitCast(shifted_i64),
        @bitCast(unsigned_i64),
    );
    const signed_val: i64 = @bitCast(signed_bits);

    const m61_neg_adjusted = m61.sub(m61_acc, M8_MOD_P61);
    const m61_final = ct.ctSelectU64(neg_bit, m61_neg_adjusted, m61_acc);

    return .{
        .digits = digits,
        .is_negative = neg_bit == 1,
        .unsigned_value = unsigned_acc,
        .signed_value = signed_val,
        .mersenne61_value = m61_final,
    };
}

pub export fn pm_garner_decompose_i64(value: i64, out_residues: *[PRIME_COUNT]u8) void {
    out_residues.* = decomposeSignedI64(value);
}

pub export fn pm_garner_reconstruct_i64(residues: *const [PRIME_COUNT]u8) i64 {
    return reconstruct(residues).signed_value;
}

pub export fn pm_garner_project_m61(residues: *const [PRIME_COUNT]u8) u64 {
    return reconstruct(residues).mersenne61_value;
}

comptime {
    var prod: u64 = 1;
    var half_sum: u64 = 0;
    for (0..PRIME_COUNT) |i| {
        if (PREFIX_PRODUCTS[i] != prod) @compileError("prefix product mismatch");
        if (PREFIX_PRODUCTS_MOD_P61[i] != prod % m61.MODULUS) @compileError("prefix mod p61 mismatch");
        half_sum += @as(u64, HALF_THRESHOLDS[i]) * PREFIX_PRODUCTS[i];
        prod *= PRIMES[i];
    }
    if (prod != M8) @compileError("M8 mismatch");
    if (half_sum != HALF_M8) @compileError("HALF_M8 threshold mismatch");
    if (M8 % m61.MODULUS != M8_MOD_P61) @compileError("M8 mod p61 mismatch");
    for (0..PRIME_COUNT) |i| {
        for (0..i) |j| {
            if ((PRIMES[j] * GARNER_INVERSES[i][j]) % PRIMES[i] != 1) {
                @compileError("Garner modular inverse mismatch");
            }
        }
    }
}

test "garner_mrc_signed exact boundaries, Split-K ceiling, and F_p61 projection" {
    const split_k_max: i64 = @as(i64, 8_192) * (@as(i64, 1) << 48);
    const half_i64: i64 = @intCast(HALF_M8);
    const cases = [_]i64{
        0,
        1,
        -1,
        250,
        251,
        -251,
        split_k_max,
        -split_k_max,
        half_i64 - 1,
        half_i64,
        -half_i64,
        -half_i64 + 1,
        1_234_567_890_123_456_789,
        -1_234_567_890_123_456_789,
    };

    for (cases) |val| {
        const res = decomposeSignedI64(val);
        const rec = reconstruct(&res);
        try std.testing.expectEqual(val, rec.signed_value);
        try std.testing.expectEqual(val < 0, rec.is_negative);
        const expected_m61: u64 = @intCast(@mod(@as(i128, val), @as(i128, m61.MODULUS)));
        try std.testing.expectEqual(expected_m61, rec.mersenne61_value);
    }
}
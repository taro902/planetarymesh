const std = @import("std");
const builtin = @import("builtin");

pub const Q: i16 = 3329;
pub const N: usize = 256;
pub const K: usize = 3;
pub const ZETA: i16 = 17;
pub const BARRETT_V: i32 = 20159;
pub const QINV: i32 = -3327;
pub const MONT2: i16 = 1353;
pub const F_INV_NTT: i16 = 1441;
pub const CT_COMPRESS_MULT: u64 = 10321340;

pub const ETA1: usize = 2;
pub const ETA2: usize = 2;
pub const DU: usize = 10;
pub const DV: usize = 4;

pub const EK_BYTES: usize = 1184;
pub const DK_BYTES: usize = 2400;
pub const CT_BYTES: usize = 1088;
pub const SS_BYTES: usize = 32;

pub const EK_LEN: usize = EK_BYTES;
pub const DK_LEN: usize = DK_BYTES;
pub const CT_LEN: usize = CT_BYTES;
pub const SS_LEN: usize = SS_BYTES;
pub const SEED_LEN: usize = 32;

pub const MlKemError = error{
    InvalidEncapsulationKey,
    InvalidDecapsulationKey,
};

pub const KeyPair = struct {
    ek: [EK_LEN]u8,
    dk: [DK_LEN]u8,

    pub fn zeroize(self: *KeyPair) void {
        secureZeroBytes(&self.dk);
    }
};

pub const EncapsResult = struct {
    ciphertext: [CT_LEN]u8,
    shared_secret: [SS_LEN]u8,
};

const ZETAS_MONT: [128]i16 = .{
    -1044, -758, -359, -1517, 1493, 1422, 287, 202, -171, 622, 1577, 182, 962, -1202, -1474, 1468,
    573, -1325, 264, 383, -829, 1458, -1602, -130, -681, 1017, 732, 608, -1542, 411, -205, -1571,
    1223, 652, -552, 1015, -1293, 1491, -282, -1544, 516, -8, -320, -666, -1618, -1162, 126, 1469,
    -853, -90, -271, 830, 107, -1421, -247, -951, -398, 961, -1508, -725, 448, -1065, 677, -1275,
    -1103, 430, 555, 843, -1251, 871, 1550, 105, 422, 587, 177, -235, -291, -460, 1574, 1653,
    -246, 778, 1159, -147, -777, 1483, -602, 1119, -1590, 644, -872, 349, 418, 329, -156, -75,
    817, 1097, 603, 610, 1322, -1285, -1465, 384, -1215, -136, 1218, -1335, -874, 220, -1187, -1659,
    -1185, -1530, -1278, 794, -1510, -854, -870, 478, -108, -308, 996, 991, 958, -1460, 1522, 1628,
};

const KECCAK_RC: [24]u64 = .{
    0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000,
    0x000000000000808B, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008A, 0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
    0x000000008000808B, 0x800000000000008B, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800A, 0x800000008000000A,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
};

const KECCAK_ROT: [24]u6 = .{
    1,  3,  6,  10, 15, 21, 28, 36, 45, 55, 2,  14,
    27, 41, 56, 8,  25, 43, 62, 18, 39, 61, 20, 44,
};

const KECCAK_PILN: [24]usize = .{
    10, 7,  11, 17, 18, 3,  5,  16, 8,  21, 24, 4,
    15, 23, 19, 13, 12, 2,  20, 14, 22, 9,  6,  1,
};

const Poly = [N]i16;
const PolyVec = [K]Poly;

inline fn valueBarrierU8(x: u8) u8 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u8 = undefined;
    @as(*volatile u8, &tmp).* = x;
    return @as(*const volatile u8, &tmp).*;
}

inline fn valueBarrierI16(x: i16) i16 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: i16 = undefined;
    @as(*volatile i16, &tmp).* = x;
    return @as(*const volatile i16, &tmp).*;
}

inline fn valueBarrierU32(x: u32) u32 {
    if (comptime builtin.cpu.arch == .x86_64 or builtin.cpu.arch == .aarch64) {
        var v = x;
        asm volatile ("" : [out] "+r" (v) : : .{ .memory = true });
        return v;
    }
    var tmp: u32 = undefined;
    @as(*volatile u32, &tmp).* = x;
    return @as(*const volatile u32, &tmp).*;
}

inline fn ctLtU32(a: u32, b: u32) u32 {
    return valueBarrierU32(((a ^ ((a ^ b) | ((a -% b) ^ b))) >> 31) & 1);
}

inline fn ctGeU32(a: u32, b: u32) u32 {
    return valueBarrierU32(1 ^ ctLtU32(a, b));
}

inline fn ctIsZeroU8(x: u8) u8 {
    const v: u32 = @as(u32, x);
    return valueBarrierU8(@intCast(1 ^ (((v | (0 -% v)) >> 31) & 1)));
}

fn ctEqualFixed(comptime len: usize, a: *const [len]u8, b: *const [len]u8) bool {
    var diff: u8 = 0;
    var i: usize = 0;
    while (i < len) : (i += 1) {
        diff |= a[i] ^ b[i];
    }
    return valueBarrierU32(@as(u32, ctIsZeroU8(diff))) == 1;
}

pub fn secureZeroBytes(buf: []u8) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u8, &buf[i]).* = 0;
    }
}

pub fn secureZeroU64(buf: []u64) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u64, &buf[i]).* = 0;
    }
}

pub fn secureZeroI16(buf: []i16) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile i16, &buf[i]).* = 0;
    }
}

fn secureZeroPolyVec(v: *PolyVec) void {
    var p: usize = 0;
    while (p < K) : (p += 1) {
        secureZeroI16(&v[p]);
    }
}

inline fn rotl64(x: u64, s: u6) u64 {
    return std.math.rotl(u64, x, s);
}

fn loadLe64(src: []const u8) u64 {
    return @as(u64, src[0]) |
        (@as(u64, src[1]) << 8) |
        (@as(u64, src[2]) << 16) |
        (@as(u64, src[3]) << 24) |
        (@as(u64, src[4]) << 32) |
        (@as(u64, src[5]) << 40) |
        (@as(u64, src[6]) << 48) |
        (@as(u64, src[7]) << 56);
}

fn storeLe64(dst: []u8, val: u64) void {
    dst[0] = @truncate(val);
    dst[1] = @truncate(val >> 8);
    dst[2] = @truncate(val >> 16);
    dst[3] = @truncate(val >> 24);
    dst[4] = @truncate(val >> 32);
    dst[5] = @truncate(val >> 40);
    dst[6] = @truncate(val >> 48);
    dst[7] = @truncate(val >> 56);
}

fn loadLe32(src: []const u8) u32 {
    return @as(u32, src[0]) |
        (@as(u32, src[1]) << 8) |
        (@as(u32, src[2]) << 16) |
        (@as(u32, src[3]) << 24);
}

fn keccakF1600(st: *[25]u64) void {
    var bc: [5]u64 = undefined;
    defer secureZeroU64(&bc);
    var cur: u64 = 0;
    defer @as(*volatile u64, &cur).* = 0;
    var round_idx: usize = 0;
    while (round_idx < 24) : (round_idx += 1) {
        var col: usize = 0;
        while (col < 5) : (col += 1) {
            bc[col] = st[col] ^ st[col + 5] ^ st[col + 10] ^ st[col + 15] ^ st[col + 20];
        }
        col = 0;
        while (col < 5) : (col += 1) {
            const t_val: u64 = bc[(col + 4) % 5] ^ rotl64(bc[(col + 1) % 5], 1);
            var row_off: usize = 0;
            while (row_off < 25) : (row_off += 5) {
                st[row_off + col] ^= t_val;
            }
        }
        cur = st[1];
        var step: usize = 0;
        while (step < 24) : (step += 1) {
            const dst_lane: usize = KECCAK_PILN[step];
            const saved: u64 = st[dst_lane];
            st[dst_lane] = rotl64(cur, KECCAK_ROT[step]);
            cur = saved;
        }
        var chi_row: usize = 0;
        while (chi_row < 25) : (chi_row += 5) {
            var lane: usize = 0;
            while (lane < 5) : (lane += 1) {
                bc[lane] = st[chi_row + lane];
            }
            lane = 0;
            while (lane < 5) : (lane += 1) {
                st[chi_row + lane] ^= (~bc[(lane + 1) % 5]) & bc[(lane + 2) % 5];
            }
        }
        st[0] ^= KECCAK_RC[round_idx];
    }
}

fn keccakSponge(comptime rate: usize, domain_pad: u8, inp: []const u8, out: []u8) void {
    var st: [25]u64 = [_]u64{0} ** 25;
    defer secureZeroU64(&st);
    var off: usize = 0;
    while (off + rate <= inp.len) : (off += rate) {
        var w: usize = 0;
        while (w < rate / 8) : (w += 1) {
            st[w] ^= loadLe64(inp[off + w * 8 .. off + w * 8 + 8]);
        }
        keccakF1600(&st);
    }
    var block: [rate]u8 = [_]u8{0} ** rate;
    defer secureZeroBytes(&block);
    const rem: usize = inp.len - off;
    var bi: usize = 0;
    while (bi < rem) : (bi += 1) {
        block[bi] = inp[off + bi];
    }
    block[rem] ^= domain_pad;
    block[rate - 1] ^= 0x80;
    var lw: usize = 0;
    while (lw < rate / 8) : (lw += 1) {
        st[lw] ^= loadLe64(block[lw * 8 .. lw * 8 + 8]);
    }
    keccakF1600(&st);

    var out_off: usize = 0;
    while (out_off < out.len) {
        var sq_buf: [rate]u8 = undefined;
        defer secureZeroBytes(&sq_buf);
        var sw: usize = 0;
        while (sw < rate / 8) : (sw += 1) {
            storeLe64(sq_buf[sw * 8 .. sw * 8 + 8], st[sw]);
        }
        const need: usize = out.len - out_off;
        const take: usize = if (need < rate) need else rate;
        var ci: usize = 0;
        while (ci < take) : (ci += 1) {
            out[out_off + ci] = sq_buf[ci];
        }
        out_off += take;
        if (out_off < out.len) {
            keccakF1600(&st);
        }
    }
}

fn sha3_256(inp: []const u8, out: *[32]u8) void {
    keccakSponge(136, 0x06, inp, out);
}

fn sha3_512(inp: []const u8, out: *[64]u8) void {
    keccakSponge(72, 0x06, inp, out);
}

fn shake256(inp: []const u8, out: []u8) void {
    keccakSponge(136, 0x1F, inp, out);
}

pub inline fn montgomeryReduce(a: i32) i16 {
    const prod: i32 = a *% QINV;
    const t: i16 = @truncate(prod);
    const reduced: i32 = (a - (@as(i32, t) * @as(i32, Q))) >> 16;
    return @intCast(reduced);
}

pub inline fn barrettReduce(a: i16) i16 {
    const t_wide: i32 = (@as(i32, BARRETT_V) * @as(i32, a) + (@as(i32, 1) << 25)) >> 26;
    const reduced: i32 = @as(i32, a) - t_wide * @as(i32, Q);
    return @intCast(reduced);
}

inline fn fqmul(a: i16, b: i16) i16 {
    return montgomeryReduce(@as(i32, a) * @as(i32, b));
}

inline fn csubq(a: i16) u16 {
    const r: i16 = barrettReduce(a);
    const mask: i16 = valueBarrierI16(r >> 15);
    const canon: i16 = r + (mask & Q);
    return @intCast(canon);
}

inline fn compressCt(a: i16, comptime d: u6) u16 {
    const u: u64 = @as(u64, csubq(a));
    const num: u64 = (u << (d + 1)) + @as(u64, Q);
    const q_est: u64 = (num * CT_COMPRESS_MULT) >> 36;
    const mask: u64 = (@as(u64, 1) << d) - 1;
    return @intCast(q_est & mask);
}

inline fn decompressCt(y: u16, comptime d: u5) i16 {
    const num: u32 = @as(u32, y) * @as(u32, Q) + (@as(u32, 1) << (d - 1));
    return @intCast(num >> d);
}

fn polyNtt(r: *Poly) void {
    var k_idx: usize = 1;
    var len: usize = 128;
    while (len >= 2) : (len >>= 1) {
        var start: usize = 0;
        while (start < N) : (start += 2 * len) {
            const zeta_val: i16 = ZETAS_MONT[k_idx];
            k_idx += 1;
            var j: usize = start;
            while (j < start + len) : (j += 1) {
                const t: i16 = fqmul(zeta_val, r[j + len]);
                r[j + len] = r[j] - t;
                r[j] = r[j] + t;
            }
        }
    }
    var bi: usize = 0;
    while (bi < N) : (bi += 1) {
        r[bi] = barrettReduce(r[bi]);
    }
}

fn polyInvNtt(r: *Poly) void {
    var k_idx: usize = 127;
    var len: usize = 2;
    while (len <= 128) : (len <<= 1) {
        var start: usize = 0;
        while (start < N) : (start += 2 * len) {
            const zeta_val: i16 = ZETAS_MONT[k_idx];
            k_idx -= 1;
            var j: usize = start;
            while (j < start + len) : (j += 1) {
                const t: i16 = r[j];
                r[j] = barrettReduce(t + r[j + len]);
                r[j + len] = fqmul(zeta_val, r[j + len] - t);
            }
        }
    }
    var bi: usize = 0;
    while (bi < N) : (bi += 1) {
        r[bi] = fqmul(r[bi], F_INV_NTT);
    }
}

fn polyToMont(r: *Poly) void {
    var i: usize = 0;
    while (i < N) : (i += 1) {
        r[i] = fqmul(r[i], MONT2);
    }
}

fn polyAdd(dst: *Poly, a: *const Poly, b: *const Poly) void {
    var i: usize = 0;
    while (i < N) : (i += 1) {
        dst[i] = barrettReduce(a[i] + b[i]);
    }
}

fn polySub(dst: *Poly, a: *const Poly, b: *const Poly) void {
    var i: usize = 0;
    while (i < N) : (i += 1) {
        dst[i] = barrettReduce(a[i] - b[i]);
    }
}

fn polyVecBasemulAcc(dst: *Poly, a_vec: *const PolyVec, b_vec: *const PolyVec) void {
    var i: usize = 0;
    while (i < N) : (i += 1) {
        dst[i] = 0;
    }
    var p: usize = 0;
    while (p < K) : (p += 1) {
        var pair: usize = 0;
        while (pair < 64) : (pair += 1) {
            const zeta_val: i16 = ZETAS_MONT[64 + pair];
            const idx0: usize = 4 * pair;
            const idx1: usize = idx0 + 2;

            const r00: i16 = fqmul(fqmul(a_vec[p][idx0 + 1], b_vec[p][idx0 + 1]), zeta_val) +
                fqmul(a_vec[p][idx0], b_vec[p][idx0]);
            const r01: i16 = fqmul(a_vec[p][idx0], b_vec[p][idx0 + 1]) +
                fqmul(a_vec[p][idx0 + 1], b_vec[p][idx0]);
            dst[idx0] = barrettReduce(dst[idx0] + r00);
            dst[idx0 + 1] = barrettReduce(dst[idx0 + 1] + r01);

            const r10: i16 = fqmul(fqmul(a_vec[p][idx1 + 1], b_vec[p][idx1 + 1]), -zeta_val) +
                fqmul(a_vec[p][idx1], b_vec[p][idx1]);
            const r11: i16 = fqmul(a_vec[p][idx1], b_vec[p][idx1 + 1]) +
                fqmul(a_vec[p][idx1 + 1], b_vec[p][idx1]);
            dst[idx1] = barrettReduce(dst[idx1] + r10);
            dst[idx1 + 1] = barrettReduce(dst[idx1 + 1] + r11);
        }
    }
}

fn sampleNtt(rho: *const [32]u8, j_byte: u8, i_byte: u8, out: *Poly) void {
    var st: [25]u64 = [_]u64{0} ** 25;
    var block: [168]u8 = [_]u8{0} ** 168;
    var ci: usize = 0;
    while (ci < 32) : (ci += 1) {
        block[ci] = rho[ci];
    }
    block[32] = j_byte;
    block[33] = i_byte;
    block[34] = 0x1F;
    block[167] = 0x80;
    var w: usize = 0;
    while (w < 21) : (w += 1) {
        st[w] ^= loadLe64(block[w * 8 .. w * 8 + 8]);
    }
    var ctr: usize = 0;
    while (ctr < N) {
        keccakF1600(&st);
        var sq: [168]u8 = undefined;
        var sw: usize = 0;
        while (sw < 21) : (sw += 1) {
            storeLe64(sq[sw * 8 .. sw * 8 + 8], st[sw]);
        }
        var pos: usize = 0;
        while (pos + 3 <= 168 and ctr < N) : (pos += 3) {
            const b0: u16 = @as(u16, sq[pos]);
            const b1: u16 = @as(u16, sq[pos + 1]);
            const b2: u16 = @as(u16, sq[pos + 2]);
            const d1: u16 = b0 | ((b1 & 0x0F) << 8);
            const d2: u16 = (b1 >> 4) | (b2 << 4);
            if (d1 < @as(u16, Q)) {
                out[ctr] = @intCast(d1);
                ctr += 1;
            }
            if (d2 < @as(u16, Q) and ctr < N) {
                out[ctr] = @intCast(d2);
                ctr += 1;
            }
        }
    }
}

fn samplePolyCbd2(sigma: *const [32]u8, nonce: u8, out: *Poly) void {
    var seed_in: [33]u8 = undefined;
    defer secureZeroBytes(&seed_in);
    var si: usize = 0;
    while (si < 32) : (si += 1) {
        seed_in[si] = sigma[si];
    }
    seed_in[32] = nonce;
    var prf_buf: [128]u8 = undefined;
    defer secureZeroBytes(&prf_buf);
    shake256(&seed_in, &prf_buf);

    var w: usize = 0;
    while (w < 32) : (w += 1) {
        const t: u32 = loadLe32(prf_buf[4 * w .. 4 * w + 4]);
        const d: u32 = (t & 0x55555555) + ((t >> 1) & 0x55555555);
        var j: usize = 0;
        while (j < 8) : (j += 1) {
            const sh_a: u5 = @intCast(4 * j);
            const sh_b: u5 = @intCast(4 * j + 2);
            const a_val: i16 = @intCast((d >> sh_a) & 3);
            const b_val: i16 = @intCast((d >> sh_b) & 3);
            out[8 * w + j] = a_val - b_val;
        }
    }
}

fn encodePoly12(poly: *const Poly, out: []u8) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const t0: u16 = csubq(poly[2 * i]);
        const t1: u16 = csubq(poly[2 * i + 1]);
        out[3 * i] = @truncate(t0);
        out[3 * i + 1] = @truncate((t0 >> 8) | ((t1 & 0x0F) << 4));
        out[3 * i + 2] = @truncate(t1 >> 4);
    }
}

fn decodePoly12(inp: []const u8, out: *Poly) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const b0: u16 = @as(u16, inp[3 * i]);
        const b1: u16 = @as(u16, inp[3 * i + 1]);
        const b2: u16 = @as(u16, inp[3 * i + 2]);
        out[2 * i] = @intCast(b0 | ((b1 & 0x0F) << 8));
        out[2 * i + 1] = @intCast((b1 >> 4) | (b2 << 4));
    }
}

fn decodePoly12Strict(inp: []const u8, out: *Poly) MlKemError!void {
    var bad: u32 = 0;
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const b0: u16 = @as(u16, inp[3 * i]);
        const b1: u16 = @as(u16, inp[3 * i + 1]);
        const b2: u16 = @as(u16, inp[3 * i + 2]);
        const t0: u16 = b0 | ((b1 & 0x0F) << 8);
        const t1: u16 = (b1 >> 4) | (b2 << 4);
        bad |= ctGeU32(t0, @as(u32, @intCast(Q)));
        bad |= ctGeU32(t1, @as(u32, @intCast(Q)));
        out[2 * i] = @intCast(t0);
        out[2 * i + 1] = @intCast(t1);
    }
    if (valueBarrierU32(bad) != 0) {
        return MlKemError.InvalidEncapsulationKey;
    }
}

pub fn validateEncapsulationKey(ek: *const [EK_LEN]u8) MlKemError!void {
    var tmp: Poly = undefined;
    defer secureZeroI16(&tmp);
    var p: usize = 0;
    while (p < K) : (p += 1) {
        try decodePoly12Strict(ek[p * 384 .. (p + 1) * 384], &tmp);
    }
}

fn encodeVecU10(u_vec: *const PolyVec, out: []u8) void {
    var off: usize = 0;
    var p: usize = 0;
    while (p < K) : (p += 1) {
        var i: usize = 0;
        while (i < 64) : (i += 1) {
            const t0: u16 = compressCt(u_vec[p][4 * i], 10);
            const t1: u16 = compressCt(u_vec[p][4 * i + 1], 10);
            const t2: u16 = compressCt(u_vec[p][4 * i + 2], 10);
            const t3: u16 = compressCt(u_vec[p][4 * i + 3], 10);
            out[off] = @truncate(t0);
            out[off + 1] = @truncate((t0 >> 8) | ((t1 & 0x3F) << 2));
            out[off + 2] = @truncate((t1 >> 6) | ((t2 & 0x0F) << 4));
            out[off + 3] = @truncate((t2 >> 4) | ((t3 & 0x03) << 6));
            out[off + 4] = @truncate(t3 >> 2);
            off += 5;
        }
    }
}

fn decodeVecU10(inp: []const u8, out: *PolyVec) void {
    var off: usize = 0;
    var p: usize = 0;
    while (p < K) : (p += 1) {
        var i: usize = 0;
        while (i < 64) : (i += 1) {
            const b0: u16 = @as(u16, inp[off]);
            const b1: u16 = @as(u16, inp[off + 1]);
            const b2: u16 = @as(u16, inp[off + 2]);
            const b3: u16 = @as(u16, inp[off + 3]);
            const b4: u16 = @as(u16, inp[off + 4]);
            const t0: u16 = (b0 | (b1 << 8)) & 0x3FF;
            const t1: u16 = ((b1 >> 2) | (b2 << 6)) & 0x3FF;
            const t2: u16 = ((b2 >> 4) | (b3 << 4)) & 0x3FF;
            const t3: u16 = ((b3 >> 6) | (b4 << 2)) & 0x3FF;
            out[p][4 * i] = decompressCt(t0, 10);
            out[p][4 * i + 1] = decompressCt(t1, 10);
            out[p][4 * i + 2] = decompressCt(t2, 10);
            out[p][4 * i + 3] = decompressCt(t3, 10);
            off += 5;
        }
    }
}

fn encodePolyV4(v: *const Poly, out: []u8) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        const c0: u8 = @truncate(compressCt(v[2 * i], 4));
        const c1: u8 = @truncate(compressCt(v[2 * i + 1], 4));
        out[i] = c0 | (c1 << 4);
    }
}

fn decodePolyV4(inp: []const u8, out: *Poly) void {
    var i: usize = 0;
    while (i < 128) : (i += 1) {
        out[2 * i] = decompressCt(@as(u16, inp[i] & 0x0F), 4);
        out[2 * i + 1] = decompressCt(@as(u16, inp[i] >> 4), 4);
    }
}

fn pkeEncryptCore(
    t_hat: *const PolyVec,
    rho: *const [32]u8,
    msg: *const [32]u8,
    coins: *const [32]u8,
    ct: *[CT_BYTES]u8,
) void {
    var r_hat: PolyVec = undefined;
    defer secureZeroPolyVec(&r_hat);
    var e1: PolyVec = undefined;
    defer secureZeroPolyVec(&e1);
    var p: usize = 0;
    while (p < K) : (p += 1) {
        samplePolyCbd2(coins, @intCast(p), &r_hat[p]);
        polyNtt(&r_hat[p]);
        samplePolyCbd2(coins, @intCast(K + p), &e1[p]);
    }
    var e2: Poly = undefined;
    defer secureZeroI16(&e2);
    samplePolyCbd2(coins, @intCast(2 * K), &e2);

    var u_vec: PolyVec = undefined;
    defer secureZeroPolyVec(&u_vec);
    p = 0;
    while (p < K) : (p += 1) {
        var row_at: PolyVec = undefined;
        var col: usize = 0;
        while (col < K) : (col += 1) {
            sampleNtt(rho, @intCast(p), @intCast(col), &row_at[col]);
        }
        var acc: Poly = undefined;
        defer secureZeroI16(&acc);
        polyVecBasemulAcc(&acc, &row_at, &r_hat);
        polyInvNtt(&acc);
        polyAdd(&u_vec[p], &acc, &e1[p]);
    }

    var v_poly: Poly = undefined;
    defer secureZeroI16(&v_poly);
    polyVecBasemulAcc(&v_poly, t_hat, &r_hat);
    polyInvNtt(&v_poly);
    polyAdd(&v_poly, &v_poly, &e2);

    var mu: Poly = undefined;
    defer secureZeroI16(&mu);
    var bit_idx: usize = 0;
    while (bit_idx < N) : (bit_idx += 1) {
        const b_shift: u3 = @intCast(bit_idx & 7);
        const bit_val: u16 = @as(u16, (msg[bit_idx >> 3] >> b_shift) & 1);
        mu[bit_idx] = decompressCt(bit_val, 1);
    }
    polyAdd(&v_poly, &v_poly, &mu);

    encodeVecU10(&u_vec, ct[0..960]);
    encodePolyV4(&v_poly, ct[960..1088]);
}

fn pkeEncrypt(ek: *const [EK_BYTES]u8, msg: *const [32]u8, coins: *const [32]u8, ct: *[CT_BYTES]u8) void {
    var t_hat: PolyVec = undefined;
    var p: usize = 0;
    while (p < K) : (p += 1) {
        decodePoly12(ek[p * 384 .. (p + 1) * 384], &t_hat[p]);
    }
    var rho: [32]u8 = undefined;
    var ri: usize = 0;
    while (ri < 32) : (ri += 1) {
        rho[ri] = ek[1152 + ri];
    }
    pkeEncryptCore(&t_hat, &rho, msg, coins, ct);
}

fn pkeEncryptChecked(
    ek: *const [EK_BYTES]u8,
    msg: *const [32]u8,
    coins: *const [32]u8,
    ct: *[CT_BYTES]u8,
) MlKemError!void {
    var t_hat: PolyVec = undefined;
    var p: usize = 0;
    while (p < K) : (p += 1) {
        try decodePoly12Strict(ek[p * 384 .. (p + 1) * 384], &t_hat[p]);
    }
    var rho: [32]u8 = undefined;
    var ri: usize = 0;
    while (ri < 32) : (ri += 1) {
        rho[ri] = ek[1152 + ri];
    }
    pkeEncryptCore(&t_hat, &rho, msg, coins, ct);
}

fn pkeDecryptCore(s_hat: *const PolyVec, ct: *const [CT_BYTES]u8, msg_out: *[32]u8) void {
    var u_vec: PolyVec = undefined;
    decodeVecU10(ct[0..960], &u_vec);
    var v_poly: Poly = undefined;
    decodePolyV4(ct[960..1088], &v_poly);

    var p: usize = 0;
    while (p < K) : (p += 1) {
        polyNtt(&u_vec[p]);
    }

    var su: Poly = undefined;
    defer secureZeroI16(&su);
    polyVecBasemulAcc(&su, s_hat, &u_vec);
    polyInvNtt(&su);

    var w: Poly = undefined;
    defer secureZeroI16(&w);
    polySub(&w, &v_poly, &su);

    var zi: usize = 0;
    while (zi < 32) : (zi += 1) {
        msg_out[zi] = 0;
    }
    var bi: usize = 0;
    while (bi < N) : (bi += 1) {
        const bit_u8: u8 = @truncate(compressCt(w[bi], 1));
        const sh: u3 = @intCast(bi & 7);
        msg_out[bi >> 3] |= bit_u8 << sh;
    }
}

fn pkeDecrypt(dk_pke: []const u8, ct: *const [CT_BYTES]u8, msg_out: *[32]u8) void {
    var s_hat: PolyVec = undefined;
    defer secureZeroPolyVec(&s_hat);
    var p: usize = 0;
    while (p < K) : (p += 1) {
        decodePoly12(dk_pke[p * 384 .. (p + 1) * 384], &s_hat[p]);
    }
    pkeDecryptCore(&s_hat, ct, msg_out);
}

fn pkeDecryptChecked(dk_pke: []const u8, ct: *const [CT_BYTES]u8, msg_out: *[32]u8) MlKemError!void {
    var s_hat: PolyVec = undefined;
    defer secureZeroPolyVec(&s_hat);
    var p: usize = 0;
    while (p < K) : (p += 1) {
        decodePoly12Strict(dk_pke[p * 384 .. (p + 1) * 384], &s_hat[p]) catch {
            return MlKemError.InvalidDecapsulationKey;
        };
    }
    pkeDecryptCore(&s_hat, ct, msg_out);
}

pub fn keygen(
    d_seed: *const [32]u8,
    z_seed: *const [32]u8,
    ek_out: *[EK_BYTES]u8,
    dk_out: *[DK_BYTES]u8,
) void {
    var g_in: [33]u8 = undefined;
    defer secureZeroBytes(&g_in);
    var gi: usize = 0;
    while (gi < 32) : (gi += 1) {
        g_in[gi] = d_seed[gi];
    }
    g_in[32] = @intCast(K);
    var g_out: [64]u8 = undefined;
    defer secureZeroBytes(&g_out);
    sha3_512(&g_in, &g_out);

    var rho: [32]u8 = undefined;
    var sigma: [32]u8 = undefined;
    defer secureZeroBytes(&sigma);
    var si: usize = 0;
    while (si < 32) : (si += 1) {
        rho[si] = g_out[si];
        sigma[si] = g_out[32 + si];
    }

    var s_hat: PolyVec = undefined;
    defer secureZeroPolyVec(&s_hat);
    var e_hat: PolyVec = undefined;
    defer secureZeroPolyVec(&e_hat);
    var p: usize = 0;
    while (p < K) : (p += 1) {
        samplePolyCbd2(&sigma, @intCast(p), &s_hat[p]);
        polyNtt(&s_hat[p]);
        samplePolyCbd2(&sigma, @intCast(K + p), &e_hat[p]);
        polyNtt(&e_hat[p]);
    }

    p = 0;
    while (p < K) : (p += 1) {
        var row_a: PolyVec = undefined;
        var col: usize = 0;
        while (col < K) : (col += 1) {
            sampleNtt(&rho, @intCast(col), @intCast(p), &row_a[col]);
        }
        var t_poly: Poly = undefined;
        polyVecBasemulAcc(&t_poly, &row_a, &s_hat);
        polyToMont(&t_poly);
        polyAdd(&t_poly, &t_poly, &e_hat[p]);
        encodePoly12(&t_poly, ek_out[p * 384 .. (p + 1) * 384]);
        encodePoly12(&s_hat[p], dk_out[p * 384 .. (p + 1) * 384]);
    }

    var ri: usize = 0;
    while (ri < 32) : (ri += 1) {
        ek_out[1152 + ri] = rho[ri];
    }
    var ei: usize = 0;
    while (ei < EK_BYTES) : (ei += 1) {
        dk_out[1152 + ei] = ek_out[ei];
    }
    var h_ek: [32]u8 = undefined;
    sha3_256(ek_out, &h_ek);
    var hi: usize = 0;
    while (hi < 32) : (hi += 1) {
        dk_out[2336 + hi] = h_ek[hi];
        dk_out[2368 + hi] = z_seed[hi];
    }
}

pub fn encaps(
    ek: *const [EK_BYTES]u8,
    m_seed: *const [32]u8,
    ct_out: *[CT_BYTES]u8,
    ss_out: *[SS_BYTES]u8,
) void {
    var h_ek: [32]u8 = undefined;
    sha3_256(ek, &h_ek);

    var g_in: [64]u8 = undefined;
    defer secureZeroBytes(&g_in);
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        g_in[i] = m_seed[i];
        g_in[32 + i] = h_ek[i];
    }
    var kr: [64]u8 = undefined;
    defer secureZeroBytes(&kr);
    sha3_512(&g_in, &kr);

    var coins: [32]u8 = undefined;
    defer secureZeroBytes(&coins);
    i = 0;
    while (i < 32) : (i += 1) {
        ss_out[i] = kr[i];
        coins[i] = kr[32 + i];
    }
    pkeEncrypt(ek, m_seed, &coins, ct_out);
}

pub fn decaps(
    dk: *const [DK_BYTES]u8,
    ct: *const [CT_BYTES]u8,
    ss_out: *[SS_BYTES]u8,
) void {
    var m_prime: [32]u8 = undefined;
    defer secureZeroBytes(&m_prime);
    pkeDecrypt(dk[0..1152], ct, &m_prime);

    var g_in: [64]u8 = undefined;
    defer secureZeroBytes(&g_in);
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        g_in[i] = m_prime[i];
        g_in[32 + i] = dk[2336 + i];
    }
    var kr: [64]u8 = undefined;
    defer secureZeroBytes(&kr);
    sha3_512(&g_in, &kr);

    var k_prime: [32]u8 = undefined;
    defer secureZeroBytes(&k_prime);
    var coins_prime: [32]u8 = undefined;
    defer secureZeroBytes(&coins_prime);
    i = 0;
    while (i < 32) : (i += 1) {
        k_prime[i] = kr[i];
        coins_prime[i] = kr[32 + i];
    }

    var j_in: [32 + CT_BYTES]u8 = undefined;
    defer secureZeroBytes(&j_in);
    i = 0;
    while (i < 32) : (i += 1) {
        j_in[i] = dk[2368 + i];
    }
    var ci: usize = 0;
    while (ci < CT_BYTES) : (ci += 1) {
        j_in[32 + ci] = ct[ci];
    }
    var k_bar: [32]u8 = undefined;
    defer secureZeroBytes(&k_bar);
    shake256(&j_in, &k_bar);

    var ek_copy: [EK_BYTES]u8 = undefined;
    var ei: usize = 0;
    while (ei < EK_BYTES) : (ei += 1) {
        ek_copy[ei] = dk[1152 + ei];
    }
    var ct_prime: [CT_BYTES]u8 = undefined;
    pkeEncrypt(&ek_copy, &m_prime, &coins_prime, &ct_prime);

    var diff: u8 = 0;
    ci = 0;
    while (ci < CT_BYTES) : (ci += 1) {
        diff |= ct[ci] ^ ct_prime[ci];
    }
    const diff_u32: u32 = valueBarrierU32(@as(u32, diff));
    const mask_u32: u32 = valueBarrierU32(@as(u32, 0) -% ((diff_u32 | (@as(u32, 0) -% diff_u32)) >> 31));
    const mask: u8 = valueBarrierU8(@truncate(mask_u32));
    const inv_mask: u8 = valueBarrierU8(~mask);

    i = 0;
    while (i < SS_BYTES) : (i += 1) {
        ss_out[i] = (k_prime[i] & inv_mask) | (k_bar[i] & mask);
    }
}

pub fn keyGenDeterministic(d_seed: *const [SEED_LEN]u8, z_seed: *const [SEED_LEN]u8) KeyPair {
    var kp: KeyPair = undefined;
    keygen(d_seed, z_seed, &kp.ek, &kp.dk);
    return kp;
}

pub fn encapsDeterministic(
    ek: *const [EK_LEN]u8,
    m_seed: *const [SEED_LEN]u8,
) MlKemError!EncapsResult {
    try validateEncapsulationKey(ek);
    var h_ek: [32]u8 = undefined;
    sha3_256(ek, &h_ek);

    var g_in: [64]u8 = undefined;
    defer secureZeroBytes(&g_in);
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        g_in[i] = m_seed[i];
        g_in[32 + i] = h_ek[i];
    }
    var kr: [64]u8 = undefined;
    defer secureZeroBytes(&kr);
    sha3_512(&g_in, &kr);

    var coins: [32]u8 = undefined;
    defer secureZeroBytes(&coins);
    var res: EncapsResult = undefined;
    i = 0;
    while (i < 32) : (i += 1) {
        res.shared_secret[i] = kr[i];
        coins[i] = kr[32 + i];
    }
    try pkeEncryptChecked(ek, m_seed, &coins, &res.ciphertext);
    return res;
}

pub fn decapsChecked(dk: *const [DK_LEN]u8, ct: *const [CT_LEN]u8) MlKemError![SS_LEN]u8 {
    const ek_pke: *const [EK_BYTES]u8 = dk[1152..2336];
    const h_stored: *const [32]u8 = dk[2336..2368];
    var h_check: [32]u8 = undefined;
    sha3_256(ek_pke, &h_check);
    if (!ctEqualFixed(32, &h_check, h_stored)) {
        return MlKemError.InvalidDecapsulationKey;
    }

    var m_prime: [32]u8 = undefined;
    defer secureZeroBytes(&m_prime);
    try pkeDecryptChecked(dk[0..1152], ct, &m_prime);

    var g_in: [64]u8 = undefined;
    defer secureZeroBytes(&g_in);
    var i: usize = 0;
    while (i < 32) : (i += 1) {
        g_in[i] = m_prime[i];
        g_in[32 + i] = h_stored[i];
    }
    var kr: [64]u8 = undefined;
    defer secureZeroBytes(&kr);
    sha3_512(&g_in, &kr);

    var k_prime: [32]u8 = undefined;
    defer secureZeroBytes(&k_prime);
    var coins_prime: [32]u8 = undefined;
    defer secureZeroBytes(&coins_prime);
    i = 0;
    while (i < 32) : (i += 1) {
        k_prime[i] = kr[i];
        coins_prime[i] = kr[32 + i];
    }

    var j_in: [32 + CT_BYTES]u8 = undefined;
    defer secureZeroBytes(&j_in);
    i = 0;
    while (i < 32) : (i += 1) {
        j_in[i] = dk[2368 + i];
    }
    var ci: usize = 0;
    while (ci < CT_BYTES) : (ci += 1) {
        j_in[32 + ci] = ct[ci];
    }
    var k_bar: [32]u8 = undefined;
    defer secureZeroBytes(&k_bar);
    shake256(&j_in, &k_bar);

    var ct_prime: [CT_BYTES]u8 = undefined;
    pkeEncryptChecked(ek_pke, &m_prime, &coins_prime, &ct_prime) catch {
        return MlKemError.InvalidDecapsulationKey;
    };

    var diff: u8 = 0;
    ci = 0;
    while (ci < CT_BYTES) : (ci += 1) {
        diff |= ct[ci] ^ ct_prime[ci];
    }
    const diff_u32: u32 = valueBarrierU32(@as(u32, diff));
    const mask_u32: u32 = valueBarrierU32(@as(u32, 0) -% ((diff_u32 | (@as(u32, 0) -% diff_u32)) >> 31));
    const mask: u8 = valueBarrierU8(@truncate(mask_u32));
    const inv_mask: u8 = valueBarrierU8(~mask);

    var ss_out: [SS_LEN]u8 = undefined;
    i = 0;
    while (i < SS_LEN) : (i += 1) {
        ss_out[i] = (k_prime[i] & inv_mask) | (k_bar[i] & mask);
    }
    return ss_out;
}

pub export fn pm_mlkem768_keygen(
    d_seed: *const [32]u8,
    z_seed: *const [32]u8,
    ek_out: *[EK_BYTES]u8,
    dk_out: *[DK_BYTES]u8,
) i32 {
    keygen(d_seed, z_seed, ek_out, dk_out);
    return 0;
}

pub export fn pm_mlkem768_encaps(
    ek: *const [EK_BYTES]u8,
    m_seed: *const [32]u8,
    ct_out: *[CT_BYTES]u8,
    ss_out: *[SS_BYTES]u8,
) i32 {
    var res = encapsDeterministic(ek, m_seed) catch return -1;
    defer secureZeroBytes(&res.shared_secret);
    ct_out.* = res.ciphertext;
    ss_out.* = res.shared_secret;
    return 0;
}

pub export fn pm_mlkem768_decaps(
    dk: *const [DK_BYTES]u8,
    ct: *const [CT_BYTES]u8,
    ss_out: *[SS_BYTES]u8,
) i32 {
    var ss = decapsChecked(dk, ct) catch return -1;
    defer secureZeroBytes(&ss);
    ss_out.* = ss;
    return 0;
}

test "ml_kem_768_fips203_keygen_encaps_decaps_and_implicit_reject" {
    var d_seed: [32]u8 = undefined;
    var z_seed: [32]u8 = undefined;
    var m_seed: [32]u8 = undefined;
    var idx: usize = 0;
    while (idx < 32) : (idx += 1) {
        d_seed[idx] = @intCast(idx);
        z_seed[idx] = @intCast(32 + idx);
        m_seed[idx] = @intCast(64 + idx);
    }

    var ek: [EK_BYTES]u8 = undefined;
    var dk: [DK_BYTES]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_mlkem768_keygen(&d_seed, &z_seed, &ek, &dk));

    const exp_ek_prefix = [16]u8{
        0x29, 0x8a, 0xa1, 0x0d, 0x42, 0x3c, 0x8d, 0xda,
        0x06, 0x9d, 0x02, 0xbc, 0x59, 0xe6, 0xcd, 0xf0,
    };
    try std.testing.expectEqualSlices(u8, &exp_ek_prefix, ek[0..16]);

    var ct: [CT_BYTES]u8 = undefined;
    var ss_enc: [SS_BYTES]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_mlkem768_encaps(&ek, &m_seed, &ct, &ss_enc));

    const exp_ct_prefix = [16]u8{
        0x69, 0x5a, 0x60, 0xd9, 0xc7, 0x9f, 0x08, 0x34,
        0x3e, 0xd9, 0xff, 0x58, 0x02, 0x58, 0x20, 0x63,
    };
    const exp_ss = [32]u8{
        0x9c, 0xdd, 0xd0, 0x89, 0xff, 0xe7, 0x0e, 0x39,
        0x96, 0xe7, 0x6f, 0x7c, 0x8d, 0x06, 0x74, 0x6d,
        0xf3, 0x4d, 0x07, 0xe8, 0x65, 0x7b, 0xc0, 0xfc,
        0xf2, 0xbb, 0x0e, 0x1c, 0x30, 0x84, 0xae, 0xa1,
    };
    try std.testing.expectEqualSlices(u8, &exp_ct_prefix, ct[0..16]);
    try std.testing.expectEqualSlices(u8, &exp_ss, &ss_enc);

    var ss_dec: [SS_BYTES]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_mlkem768_decaps(&dk, &ct, &ss_dec));
    try std.testing.expectEqualSlices(u8, &ss_enc, &ss_dec);

    var ct_tampered: [CT_BYTES]u8 = ct;
    ct_tampered[500] ^= 0x01;
    var ss_bad: [SS_BYTES]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_mlkem768_decaps(&dk, &ct_tampered, &ss_bad));

    var any_diff: u8 = 0;
    idx = 0;
    while (idx < SS_BYTES) : (idx += 1) {
        any_diff |= ss_enc[idx] ^ ss_bad[idx];
    }
    try std.testing.expect(any_diff != 0);

    var bad_ek: [EK_BYTES]u8 = ek;
    bad_ek[0] = 0x01;
    bad_ek[1] = 0x0D;
    try std.testing.expectError(MlKemError.InvalidEncapsulationKey, validateEncapsulationKey(&bad_ek));
    try std.testing.expectError(MlKemError.InvalidEncapsulationKey, encapsDeterministic(&bad_ek, &m_seed));
    try std.testing.expectEqual(@as(i32, -1), pm_mlkem768_encaps(&bad_ek, &m_seed, &ct, &ss_bad));

    var bad_dk: [DK_BYTES]u8 = dk;
    bad_dk[2336] ^= 0xFF;
    try std.testing.expectError(MlKemError.InvalidDecapsulationKey, decapsChecked(&bad_dk, &ct));
    try std.testing.expectEqual(@as(i32, -1), pm_mlkem768_decaps(&bad_dk, &ct, &ss_bad));

    var kp = keyGenDeterministic(&d_seed, &z_seed);
    try std.testing.expectEqualSlices(u8, &exp_ek_prefix, kp.ek[0..16]);
    kp.zeroize();
    for (kp.dk) |b| try std.testing.expectEqual(@as(u8, 0), b);

    var z_u64 = [_]u64{0xCAFE_BABE_DEAD_BEEF} ** 4;
    secureZeroU64(&z_u64);
    for (z_u64) |v| try std.testing.expectEqual(@as(u64, 0), v);

    var z_i16 = [_]i16{-1664} ** 8;
    secureZeroI16(&z_i16);
    for (z_i16) |v| try std.testing.expectEqual(@as(i16, 0), v);
}

test "ml_kem_768_barrett_and_ct_compress_bounds" {
    var v: i32 = -32768;
    while (v <= 32767) : (v += 1) {
        const a: i16 = @intCast(v);
        const r: i16 = barrettReduce(a);
        try std.testing.expect(r >= -1664 and r <= 1664);
    }
    var x: i16 = 0;
    while (x < Q) : (x += 1) {
        const c1: u16 = compressCt(x, 1);
        const c4: u16 = compressCt(x, 4);
        const c10: u16 = compressCt(x, 10);
        try std.testing.expect(c1 < 2 and c4 < 16 and c10 < 1024);
    }
}
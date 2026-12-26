const std = @import("std");
const builtin = @import("builtin");
const mlkem = @import("ml_kem_768_fips203.zig");

pub const EPOCH_LEN: usize = 8;
pub const NONCE_LEN: usize = 16;
pub const HEADER_BIND_TAG_LEN: usize = 8;
pub const KEY_LEN: usize = 32;
pub const PAYLOAD_LEN: usize = EPOCH_LEN + NONCE_LEN + mlkem.CT_BYTES + HEADER_BIND_TAG_LEN;
pub const MAX_WIRE_HEADER_LEN: usize = 32;
pub const MAX_WIRE_FRAME_LEN: usize = MAX_WIRE_HEADER_LEN + PAYLOAD_LEN;
pub const IPV6_MIN_MTU: usize = 1280;

pub const EPOCH_OFFSET: usize = 0;
pub const NONCE_OFFSET: usize = EPOCH_LEN;
pub const CT_OFFSET: usize = NONCE_OFFSET + NONCE_LEN;
pub const TAG_OFFSET: usize = CT_OFFSET + mlkem.CT_BYTES;

pub const DOMAIN_TR = "PM-PQRATCHET-TR-v1.2";
pub const DOMAIN_KDF = "PM-PQRATCHET-KDF-v1.2";
pub const DOMAIN_TAG = "PM-PQRATCHET-TAG-v1.2";

const TR_PREV_OFF: usize = DOMAIN_TR.len;
const TR_EPOCH_OFF: usize = TR_PREV_OFF + KEY_LEN;
const TR_NONCE_OFF: usize = TR_EPOCH_OFF + EPOCH_LEN;
const TR_CT_OFF: usize = TR_NONCE_OFF + NONCE_LEN;
const TR_IN_LEN: usize = TR_CT_OFF + mlkem.CT_BYTES;

const KDF_CK_OFF: usize = DOMAIN_KDF.len;
const KDF_SS_OFF: usize = KDF_CK_OFF + KEY_LEN;
const KDF_TR_OFF: usize = KDF_SS_OFF + mlkem.SS_BYTES;
const KDF_IN_LEN: usize = KDF_TR_OFF + KEY_LEN;

const TAG_KEY_OFF: usize = DOMAIN_TAG.len;
const TAG_TR_OFF: usize = TAG_KEY_OFF + KEY_LEN;
const TAG_IN_LEN: usize = TAG_TR_OFF + KEY_LEN;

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

const MOD5_P1: [5]usize = .{ 1, 2, 3, 4, 0 };
const MOD5_P2: [5]usize = .{ 2, 3, 4, 0, 1 };
const MOD5_P4: [5]usize = .{ 4, 0, 1, 2, 3 };

pub const RatchetState = extern struct {
    chain_key: [KEY_LEN]u8,
    transcript: [KEY_LEN]u8,
    epoch: u64,
    initialized: u8,
    reserved: [7]u8,
};

comptime {
    if (PAYLOAD_LEN != 1120) {
        @compileError("PQ ratchet payload length must be 1120 bytes");
    }
    if (MAX_WIRE_FRAME_LEN != 1152) {
        @compileError("PQ ratchet wire frame length must be 1152 bytes");
    }
    if (MAX_WIRE_FRAME_LEN >= IPV6_MIN_MTU) {
        @compileError("PQ ratchet wire frame exceeds IPv6 Min MTU");
    }
}

inline fn rotl64(x: u64, s: u6) u64 {
    return std.math.rotl(u64, x, s);
}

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

fn copyBytes(dst: []u8, src: []const u8) void {
    var idx: usize = 0;
    while (idx < dst.len) : (idx += 1) {
        dst[idx] = src[idx];
    }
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

fn loadBe64(src: []const u8) u64 {
    return (@as(u64, src[0]) << 56) |
        (@as(u64, src[1]) << 48) |
        (@as(u64, src[2]) << 40) |
        (@as(u64, src[3]) << 32) |
        (@as(u64, src[4]) << 24) |
        (@as(u64, src[5]) << 16) |
        (@as(u64, src[6]) << 8) |
        @as(u64, src[7]);
}

fn storeBe64(dst: []u8, val: u64) void {
    dst[0] = @truncate(val >> 56);
    dst[1] = @truncate(val >> 48);
    dst[2] = @truncate(val >> 40);
    dst[3] = @truncate(val >> 32);
    dst[4] = @truncate(val >> 24);
    dst[5] = @truncate(val >> 16);
    dst[6] = @truncate(val >> 8);
    dst[7] = @truncate(val);
}

fn keccakF1600(st: *[25]u64) void {
    var bc: [5]u64 = undefined;
    defer mlkem.secureZeroU64(&bc);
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
            const t_val: u64 = bc[MOD5_P4[col]] ^ rotl64(bc[MOD5_P1[col]], 1);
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
                st[chi_row + lane] ^= (~bc[MOD5_P1[lane]]) & bc[MOD5_P2[lane]];
            }
        }
        st[0] ^= KECCAK_RC[round_idx];
    }
}

fn keccakSponge(comptime rate_words: usize, domain_pad: u8, inp: []const u8, out: []u8) void {
    const rate: usize = rate_words * 8;
    var st: [25]u64 = [_]u64{0} ** 25;
    defer mlkem.secureZeroU64(&st);
    var off: usize = 0;
    while (off + rate <= inp.len) : (off += rate) {
        var w: usize = 0;
        while (w < rate_words) : (w += 1) {
            st[w] ^= loadLe64(inp[off + w * 8 .. off + w * 8 + 8]);
        }
        keccakF1600(&st);
    }
    var block: [rate]u8 = [_]u8{0} ** rate;
    defer mlkem.secureZeroBytes(&block);
    const rem: usize = inp.len - off;
    var bi: usize = 0;
    while (bi < rem) : (bi += 1) {
        block[bi] = inp[off + bi];
    }
    block[rem] ^= domain_pad;
    block[rate - 1] ^= 0x80;
    var lw: usize = 0;
    while (lw < rate_words) : (lw += 1) {
        st[lw] ^= loadLe64(block[lw * 8 .. lw * 8 + 8]);
    }
    keccakF1600(&st);

    var out_off: usize = 0;
    var sq_buf: [rate]u8 = undefined;
    defer mlkem.secureZeroBytes(&sq_buf);
    while (out_off < out.len) {
        var sw: usize = 0;
        while (sw < rate_words) : (sw += 1) {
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

pub fn sha3_256(inp: []const u8, out: *[KEY_LEN]u8) void {
    keccakSponge(17, 0x06, inp, out);
}

pub fn shake256(inp: []const u8, out: []u8) void {
    keccakSponge(17, 0x1F, inp, out);
}

fn ctEqual8(a: *const [HEADER_BIND_TAG_LEN]u8, b: *const [HEADER_BIND_TAG_LEN]u8) u8 {
    var diff: u8 = 0;
    var idx: usize = 0;
    while (idx < HEADER_BIND_TAG_LEN) : (idx += 1) {
        diff |= a[idx] ^ b[idx];
    }
    const v: u32 = @as(u32, valueBarrierU8(diff));
    const is_zero: u32 = 1 ^ (((v | (@as(u32, 0) -% v)) >> 31) & 1);
    return valueBarrierU8(@intCast(is_zero));
}

fn computeNextTranscript(
    prev_tr: *const [KEY_LEN]u8,
    epoch_be: *const [EPOCH_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    ct: *const [mlkem.CT_BYTES]u8,
    next_tr_out: *[KEY_LEN]u8,
) void {
    var tr_in: [TR_IN_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&tr_in);
    copyBytes(tr_in[0..TR_PREV_OFF], DOMAIN_TR);
    copyBytes(tr_in[TR_PREV_OFF..TR_EPOCH_OFF], prev_tr);
    copyBytes(tr_in[TR_EPOCH_OFF..TR_NONCE_OFF], epoch_be);
    copyBytes(tr_in[TR_NONCE_OFF..TR_CT_OFF], nonce);
    copyBytes(tr_in[TR_CT_OFF..TR_IN_LEN], ct);
    sha3_256(&tr_in, next_tr_out);
}

fn computeRatchetKdf(
    chain_key: *const [KEY_LEN]u8,
    ss_ct: *const [mlkem.SS_BYTES]u8,
    next_tr: *const [KEY_LEN]u8,
    next_chain_out: *[KEY_LEN]u8,
    aead_key_out: *[KEY_LEN]u8,
) void {
    var kdf_in: [KDF_IN_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&kdf_in);
    copyBytes(kdf_in[0..KDF_CK_OFF], DOMAIN_KDF);
    copyBytes(kdf_in[KDF_CK_OFF..KDF_SS_OFF], chain_key);
    copyBytes(kdf_in[KDF_SS_OFF..KDF_TR_OFF], ss_ct);
    copyBytes(kdf_in[KDF_TR_OFF..KDF_IN_LEN], next_tr);
    var okm: [KEY_LEN * 2]u8 = undefined;
    defer mlkem.secureZeroBytes(&okm);
    shake256(&kdf_in, &okm);
    copyBytes(next_chain_out, okm[0..KEY_LEN]);
    copyBytes(aead_key_out, okm[KEY_LEN .. KEY_LEN * 2]);
}

fn computeHeaderBindTag(
    aead_key: *const [KEY_LEN]u8,
    next_tr: *const [KEY_LEN]u8,
    tag_out: *[HEADER_BIND_TAG_LEN]u8,
) void {
    var tag_in: [TAG_IN_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&tag_in);
    copyBytes(tag_in[0..TAG_KEY_OFF], DOMAIN_TAG);
    copyBytes(tag_in[TAG_KEY_OFF..TAG_TR_OFF], aead_key);
    copyBytes(tag_in[TAG_TR_OFF..TAG_IN_LEN], next_tr);
    var digest: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&digest);
    sha3_256(&tag_in, &digest);
    copyBytes(tag_out, digest[0..HEADER_BIND_TAG_LEN]);
}

pub export fn pm_zig_pq_ratchet_zeroize(state: *RatchetState) void {
    mlkem.secureZeroBytes(&state.chain_key);
    mlkem.secureZeroBytes(&state.transcript);
    @as(*volatile u64, &state.epoch).* = 0;
    @as(*volatile u8, &state.initialized).* = 0;
    mlkem.secureZeroBytes(&state.reserved);
}

pub export fn pm_zig_pq_ratchet_init(
    state: *RatchetState,
    root_key: *const [KEY_LEN]u8,
    init_tr: *const [KEY_LEN]u8,
    start_epoch: u64,
) i32 {
    copyBytes(&state.chain_key, root_key);
    copyBytes(&state.transcript, init_tr);
    state.epoch = start_epoch;
    state.initialized = 1;
    var zi: usize = 0;
    while (zi < 7) : (zi += 1) {
        state.reserved[zi] = 0;
    }
    return 0;
}

pub export fn pm_zig_pq_ratchet_advance_send(
    state: *RatchetState,
    peer_ek: *const [mlkem.EK_BYTES]u8,
    m_seed: *const [32]u8,
    nonce: *const [NONCE_LEN]u8,
    payload_out: *[PAYLOAD_LEN]u8,
    aead_key_out: *[KEY_LEN]u8,
) i32 {
    if (state.initialized != 1) {
        return -1;
    }
    if (state.epoch == std.math.maxInt(u64)) {
        return -2;
    }
    var enc_res = mlkem.encapsDeterministic(peer_ek, m_seed) catch return -3;
    defer mlkem.secureZeroBytes(&enc_res.shared_secret);

    const epoch_id: u64 = state.epoch;
    var epoch_be: [EPOCH_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&epoch_be);
    storeBe64(&epoch_be, epoch_id);

    var next_tr: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&next_tr);
    var next_chain: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&next_chain);
    var epoch_key: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&epoch_key);
    var tag: [HEADER_BIND_TAG_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&tag);

    computeNextTranscript(&state.transcript, &epoch_be, nonce, &enc_res.ciphertext, &next_tr);
    computeRatchetKdf(&state.chain_key, &enc_res.shared_secret, &next_tr, &next_chain, &epoch_key);
    computeHeaderBindTag(&epoch_key, &next_tr, &tag);

    storeBe64(payload_out[EPOCH_OFFSET..NONCE_OFFSET], epoch_id);
    copyBytes(payload_out[NONCE_OFFSET..CT_OFFSET], nonce);
    copyBytes(payload_out[CT_OFFSET..TAG_OFFSET], &enc_res.ciphertext);
    copyBytes(payload_out[TAG_OFFSET..PAYLOAD_LEN], &tag);
    copyBytes(aead_key_out, &epoch_key);

    mlkem.secureZeroBytes(&state.chain_key);
    copyBytes(&state.chain_key, &next_chain);
    copyBytes(&state.transcript, &next_tr);
    state.epoch = epoch_id + 1;
    return 0;
}

pub export fn pm_zig_pq_ratchet_advance_recv(
    state: *RatchetState,
    self_dk: *const [mlkem.DK_BYTES]u8,
    payload_in: *const [PAYLOAD_LEN]u8,
    aead_key_out: *[KEY_LEN]u8,
) i32 {
    if (state.initialized != 1) {
        return -1;
    }
    if (state.epoch == std.math.maxInt(u64)) {
        return -2;
    }
    const epoch_id: u64 = loadBe64(payload_in[EPOCH_OFFSET..NONCE_OFFSET]);
    if (epoch_id == std.math.maxInt(u64)) {
        return -2;
    }
    if (epoch_id != state.epoch) {
        return -3;
    }

    var epoch_be: [EPOCH_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&epoch_be);
    copyBytes(&epoch_be, payload_in[EPOCH_OFFSET..NONCE_OFFSET]);
    var nonce: [NONCE_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&nonce);
    copyBytes(&nonce, payload_in[NONCE_OFFSET..CT_OFFSET]);
    var ct: [mlkem.CT_BYTES]u8 = undefined;
    copyBytes(&ct, payload_in[CT_OFFSET..TAG_OFFSET]);
    var rx_tag: [HEADER_BIND_TAG_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&rx_tag);
    copyBytes(&rx_tag, payload_in[TAG_OFFSET..PAYLOAD_LEN]);

    var ss_ct: [mlkem.SS_BYTES]u8 = undefined;
    defer mlkem.secureZeroBytes(&ss_ct);
    mlkem.decaps(self_dk, &ct, &ss_ct);

    var next_tr: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&next_tr);
    var next_chain: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&next_chain);
    var epoch_key: [KEY_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&epoch_key);
    var expected_tag: [HEADER_BIND_TAG_LEN]u8 = undefined;
    defer mlkem.secureZeroBytes(&expected_tag);

    computeNextTranscript(&state.transcript, &epoch_be, &nonce, &ct, &next_tr);
    computeRatchetKdf(&state.chain_key, &ss_ct, &next_tr, &next_chain, &epoch_key);
    computeHeaderBindTag(&epoch_key, &next_tr, &expected_tag);

    const tag_ok: u8 = valueBarrierU8(ctEqual8(&rx_tag, &expected_tag));
    copyBytes(aead_key_out, &epoch_key);

    const keep_mask: u8 = valueBarrierU8(@as(u8, 0) -% tag_ok);
    const old_mask: u8 = valueBarrierU8(~keep_mask);
    var ki: usize = 0;
    while (ki < KEY_LEN) : (ki += 1) {
        const merged_c: u8 = (next_chain[ki] & keep_mask) | (state.chain_key[ki] & old_mask);
        const merged_t: u8 = (next_tr[ki] & keep_mask) | (state.transcript[ki] & old_mask);
        @as(*volatile u8, &state.chain_key[ki]).* = merged_c;
        @as(*volatile u8, &state.transcript[ki]).* = merged_t;
    }
    state.epoch = epoch_id + @as(u64, tag_ok);

    const tag_bad: i32 = @as(i32, 1 ^ tag_ok);
    return -4 * tag_bad;
}

test "pq_epoch_ratchet_multi_epoch_round_trip" {
    const d_seed = [_]u8{0x11} ** 32;
    const z_seed = [_]u8{0x22} ** 32;
    var ek: [mlkem.EK_BYTES]u8 = undefined;
    var dk: [mlkem.DK_BYTES]u8 = undefined;
    mlkem.keygen(&d_seed, &z_seed, &ek, &dk);
    defer mlkem.secureZeroBytes(&dk);

    const root_key = [_]u8{0xA5} ** KEY_LEN;
    const init_tr = [_]u8{0x5A} ** KEY_LEN;
    var sender: RatchetState = undefined;
    var receiver: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&sender, &root_key, &init_tr, 0));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&receiver, &root_key, &init_tr, 0));

    var prev_key = [_]u8{0} ** KEY_LEN;
    var ep: u64 = 0;
    while (ep < 5) : (ep += 1) {
        var m_seed: [32]u8 = undefined;
        var mi: usize = 0;
        while (mi < 32) : (mi += 1) {
            m_seed[mi] = @truncate(0x30 + ep);
        }
        var nonce: [NONCE_LEN]u8 = undefined;
        var ni: usize = 0;
        while (ni < NONCE_LEN) : (ni += 1) {
            nonce[ni] = @truncate(0x80 + ep);
        }
        var payload: [PAYLOAD_LEN]u8 = undefined;
        var send_key: [KEY_LEN]u8 = undefined;
        var recv_key: [KEY_LEN]u8 = undefined;

        try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_send(&sender, &ek, &m_seed, &nonce, &payload, &send_key));
        try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &payload, &recv_key));
        try std.testing.expectEqualSlices(u8, &send_key, &recv_key);
        try std.testing.expectEqualSlices(u8, &sender.transcript, &receiver.transcript);
        try std.testing.expectEqual(ep + 1, sender.epoch);
        try std.testing.expectEqual(ep + 1, receiver.epoch);

        var diff: u8 = 0;
        for (send_key, prev_key) |a, b| {
            diff |= a ^ b;
        }
        try std.testing.expectEqual(true, diff != 0);
        prev_key = send_key;
    }
    pm_zig_pq_ratchet_zeroize(&sender);
    pm_zig_pq_ratchet_zeroize(&receiver);
}

test "pq_epoch_ratchet_1bit_ct_tamper_implicit_reject" {
    const d_seed = [_]u8{0x41} ** 32;
    const z_seed = [_]u8{0x42} ** 32;
    var ek: [mlkem.EK_BYTES]u8 = undefined;
    var dk: [mlkem.DK_BYTES]u8 = undefined;
    mlkem.keygen(&d_seed, &z_seed, &ek, &dk);
    defer mlkem.secureZeroBytes(&dk);

    const root_key = [_]u8{0x12} ** KEY_LEN;
    const init_tr = [_]u8{0x34} ** KEY_LEN;
    var sender: RatchetState = undefined;
    var receiver: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&sender, &root_key, &init_tr, 7));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&receiver, &root_key, &init_tr, 7));

    const m_seed = [_]u8{0x99} ** 32;
    const nonce = [_]u8{0x77} ** NONCE_LEN;
    var payload: [PAYLOAD_LEN]u8 = undefined;
    var send_key: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_send(&sender, &ek, &m_seed, &nonce, &payload, &send_key));

    var tampered: [PAYLOAD_LEN]u8 = payload;
    tampered[CT_OFFSET + 100] ^= 0x01;
    var bad_key: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, -4), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &tampered, &bad_key));
    try std.testing.expectEqual(@as(u64, 7), receiver.epoch);

    var diff: u8 = 0;
    var nonzero: u8 = 0;
    for (send_key, bad_key) |s_byte, b_byte| {
        diff |= s_byte ^ b_byte;
        nonzero |= b_byte;
    }
    try std.testing.expectEqual(true, diff != 0);
    try std.testing.expectEqual(true, nonzero != 0);

    var good_key: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &payload, &good_key));
    try std.testing.expectEqualSlices(u8, &send_key, &good_key);
    try std.testing.expectEqual(@as(u64, 8), receiver.epoch);
}

test "pq_epoch_ratchet_pcs_recovery_next_epoch" {
    const d_seed = [_]u8{0x51} ** 32;
    const z_seed = [_]u8{0x52} ** 32;
    var ek: [mlkem.EK_BYTES]u8 = undefined;
    var dk: [mlkem.DK_BYTES]u8 = undefined;
    mlkem.keygen(&d_seed, &z_seed, &ek, &dk);
    defer mlkem.secureZeroBytes(&dk);

    const root_key = [_]u8{0x66} ** KEY_LEN;
    const init_tr = [_]u8{0x88} ** KEY_LEN;
    var sender: RatchetState = undefined;
    var receiver: RatchetState = undefined;
    var attacker: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&sender, &root_key, &init_tr, 0));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&receiver, &root_key, &init_tr, 0));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&attacker, &root_key, &init_tr, 0));

    const m0 = [_]u8{0x10} ** 32;
    const n0 = [_]u8{0x20} ** NONCE_LEN;
    var p0: [PAYLOAD_LEN]u8 = undefined;
    var k0_s: [KEY_LEN]u8 = undefined;
    var k0_r: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_send(&sender, &ek, &m0, &n0, &p0, &k0_s));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &p0, &k0_r));
    try std.testing.expectEqualSlices(u8, &k0_s, &k0_r);

    attacker = receiver;

    const m1 = [_]u8{0xE1} ** 32;
    const n1 = [_]u8{0xE2} ** NONCE_LEN;
    var p1: [PAYLOAD_LEN]u8 = undefined;
    var k1_s: [KEY_LEN]u8 = undefined;
    var k1_r: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_send(&sender, &ek, &m1, &n1, &p1, &k1_s));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &p1, &k1_r));
    try std.testing.expectEqualSlices(u8, &k1_s, &k1_r);

    const fake_dk = [_]u8{0x03} ** mlkem.DK_BYTES;
    var k1_atk: [KEY_LEN]u8 = undefined;
    try std.testing.expectEqual(@as(i32, -4), pm_zig_pq_ratchet_advance_recv(&attacker, &fake_dk, &p1, &k1_atk));
    var diff: u8 = 0;
    for (k1_s, k1_atk) |a, b| {
        diff |= a ^ b;
    }
    try std.testing.expectEqual(true, diff != 0);
}

test "pq_epoch_ratchet_monotonicity_downgrade_overflow" {
    const d_seed = [_]u8{0x61} ** 32;
    const z_seed = [_]u8{0x62} ** 32;
    var ek: [mlkem.EK_BYTES]u8 = undefined;
    var dk: [mlkem.DK_BYTES]u8 = undefined;
    mlkem.keygen(&d_seed, &z_seed, &ek, &dk);
    defer mlkem.secureZeroBytes(&dk);

    const root_key = [_]u8{0xAA} ** KEY_LEN;
    const init_tr = [_]u8{0xBB} ** KEY_LEN;
    const m_seed = [_]u8{0xCC} ** 32;
    const nonce = [_]u8{0xDD} ** NONCE_LEN;
    var payload: [PAYLOAD_LEN]u8 = undefined;
    var key_out: [KEY_LEN]u8 = undefined;

    var uninit: RatchetState = undefined;
    uninit.initialized = 0;
    try std.testing.expectEqual(@as(i32, -1), pm_zig_pq_ratchet_advance_send(&uninit, &ek, &m_seed, &nonce, &payload, &key_out));
    try std.testing.expectEqual(@as(i32, -1), pm_zig_pq_ratchet_advance_recv(&uninit, &dk, &payload, &key_out));

    var sender: RatchetState = undefined;
    var receiver: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&sender, &root_key, &init_tr, 0));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&receiver, &root_key, &init_tr, 0));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_send(&sender, &ek, &m_seed, &nonce, &payload, &key_out));
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &payload, &key_out));

    try std.testing.expectEqual(@as(i32, -3), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &payload, &key_out));

    var future_payload: [PAYLOAD_LEN]u8 = payload;
    storeBe64(future_payload[EPOCH_OFFSET..NONCE_OFFSET], 5);
    try std.testing.expectEqual(@as(i32, -3), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &future_payload, &key_out));

    var overflow_state: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&overflow_state, &root_key, &init_tr, std.math.maxInt(u64)));
    try std.testing.expectEqual(@as(i32, -2), pm_zig_pq_ratchet_advance_send(&overflow_state, &ek, &m_seed, &nonce, &payload, &key_out));
    try std.testing.expectEqual(@as(i32, -2), pm_zig_pq_ratchet_advance_recv(&overflow_state, &dk, &payload, &key_out));

    var max_payload: [PAYLOAD_LEN]u8 = payload;
    storeBe64(max_payload[EPOCH_OFFSET..NONCE_OFFSET], std.math.maxInt(u64));
    try std.testing.expectEqual(@as(i32, -2), pm_zig_pq_ratchet_advance_recv(&receiver, &dk, &max_payload, &key_out));
}

test "pq_epoch_ratchet_volatile_zeroize" {
    const root_key = [_]u8{0xF0} ** KEY_LEN;
    const init_tr = [_]u8{0x0F} ** KEY_LEN;
    var state: RatchetState = undefined;
    try std.testing.expectEqual(@as(i32, 0), pm_zig_pq_ratchet_init(&state, &root_key, &init_tr, 42));
    pm_zig_pq_ratchet_zeroize(&state);
    for (state.chain_key) |b| {
        try std.testing.expectEqual(@as(u8, 0), b);
    }
    for (state.transcript) |b| {
        try std.testing.expectEqual(@as(u8, 0), b);
    }
    try std.testing.expectEqual(@as(u64, 0), state.epoch);
    try std.testing.expectEqual(@as(u8, 0), state.initialized);
    for (state.reserved) |b| {
        try std.testing.expectEqual(@as(u8, 0), b);
    }
}

test "pq_epoch_ratchet_ct_tag_and_sha3_shake_kats" {
    const empty_in: [0]u8 = .{};
    var sha3_out: [32]u8 = undefined;
    sha3_256(&empty_in, &sha3_out);
    const exp_sha3 = [32]u8{
        0xa7, 0xff, 0xc6, 0xf8, 0xbf, 0x1e, 0xd7, 0x66,
        0x51, 0xc1, 0x47, 0x56, 0xa0, 0x61, 0xd6, 0x62,
        0xf5, 0x80, 0xff, 0x4d, 0xe4, 0x3b, 0x49, 0xfa,
        0x82, 0xd8, 0x0a, 0x4b, 0x80, 0xf8, 0x43, 0x4a,
    };
    try std.testing.expectEqualSlices(u8, &exp_sha3, &sha3_out);

    var shake_out: [32]u8 = undefined;
    shake256(&empty_in, &shake_out);
    const exp_shake = [32]u8{
        0x46, 0xb9, 0xdd, 0x2b, 0x0b, 0xa8, 0x8d, 0x13,
        0x23, 0x3b, 0x3f, 0xeb, 0x74, 0x3e, 0xeb, 0x24,
        0x3f, 0xcd, 0x52, 0xea, 0x62, 0xb8, 0x1b, 0x82,
        0xb5, 0x0c, 0x27, 0x64, 0x6e, 0xd5, 0x76, 0x2f,
    };
    try std.testing.expectEqualSlices(u8, &exp_shake, &shake_out);

    const tag_a = [HEADER_BIND_TAG_LEN]u8{ 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88 };
    try std.testing.expectEqual(@as(u8, 1), ctEqual8(&tag_a, &tag_a));
    var idx: usize = 0;
    while (idx < HEADER_BIND_TAG_LEN) : (idx += 1) {
        var tag_b: [HEADER_BIND_TAG_LEN]u8 = tag_a;
        tag_b[idx] ^= 0x01;
        try std.testing.expectEqual(@as(u8, 0), ctEqual8(&tag_a, &tag_b));
    }
}

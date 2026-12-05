const std = @import("std");
const ct = @import("../constant_time.zig");

pub const ARGON2_VERSION: u32 = 0x13;
pub const ARGON2_TYPE_ID: u32 = 2;
pub const SYNC_POINTS: u32 = 4;
pub const BLOCK_QWORDS: usize = 128;
pub const BLOCK_BYTES: usize = 1_024;
pub const GATE_MEMORY_KIB: u32 = 65_536;
pub const GATE_TIME_COST: u32 = 3;
pub const GATE_LANES: u32 = 1;
pub const GATE_TAG_LEN: usize = 32;

pub const Block = [BLOCK_QWORDS]u64;

pub const Argon2Error = error{
    InvalidParameters,
    InsufficientWorkspace,
    OutputTooShort,
};

pub const Params = struct {
    m_cost_kib: u32 = GATE_MEMORY_KIB,
    t_cost: u32 = GATE_TIME_COST,
    lanes: u32 = GATE_LANES,
};

const BLAKE2B_IV: [8]u64 = .{
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
};

const BLAKE2B_SIGMA: [12][16]usize = .{
    .{ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 },
    .{ 14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3 },
    .{ 11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4 },
    .{ 7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8 },
    .{ 9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13 },
    .{ 2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9 },
    .{ 12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11 },
    .{ 13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10 },
    .{ 6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5 },
    .{ 10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0 },
    .{ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 },
    .{ 14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3 },
};

inline fn rotr64(x: u64, comptime n: u6) u64 {
    return (x >> n) | (x << @intCast(64 - @as(u7, n)));
}

const Blake2b = struct {
    h: [8]u64,
    t: u128,
    buf: [128]u8,
    buf_len: usize,
    out_len: usize,

    fn init(out_len: usize) Blake2b {
        var h = BLAKE2B_IV;
        h[0] ^= 0x0101_0000 ^ @as(u64, out_len);
        return .{
            .h = h,
            .t = 0,
            .buf = [_]u8{0} ** 128,
            .buf_len = 0,
            .out_len = out_len,
        };
    }

    inline fn mix(v: *[16]u64, a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) void {
        v[a] = v[a] +% v[b] +% x;
        v[d] = rotr64(v[d] ^ v[a], 32);
        v[c] = v[c] +% v[d];
        v[b] = rotr64(v[b] ^ v[c], 24);
        v[a] = v[a] +% v[b] +% y;
        v[d] = rotr64(v[d] ^ v[a], 16);
        v[c] = v[c] +% v[d];
        v[b] = rotr64(v[b] ^ v[c], 63);
    }

    fn compress(self: *Blake2b, block: *const [128]u8, last: bool) void {
        var m: [16]u64 = undefined;
        inline for (0..16) |i| {
            m[i] = std.mem.readInt(u64, block[i * 8 ..][0..8], .little);
        }
        var v: [16]u64 = undefined;
        inline for (0..8) |i| {
            v[i] = self.h[i];
            v[8 + i] = BLAKE2B_IV[i];
        }
        v[12] ^= @truncate(self.t);
        v[13] ^= @truncate(self.t >> 64);
        if (last) {
            v[14] = ~v[14];
        }
        inline for (0..12) |r| {
            const s = BLAKE2B_SIGMA[r];
            mix(&v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
            mix(&v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
            mix(&v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
            mix(&v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
            mix(&v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
            mix(&v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
            mix(&v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
            mix(&v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
        }
        inline for (0..8) |i| {
            self.h[i] ^= v[i] ^ v[8 + i];
        }
    }

    fn update(self: *Blake2b, input: []const u8) void {
        var pos: usize = 0;
        while (pos < input.len) {
            if (self.buf_len == 128) {
                self.t += 128;
                self.compress(&self.buf, false);
                self.buf_len = 0;
            }
            const take = @min(128 - self.buf_len, input.len - pos);
            @memcpy(self.buf[self.buf_len .. self.buf_len + take], input[pos .. pos + take]);
            self.buf_len += take;
            pos += take;
        }
    }

    fn updateU32Le(self: *Blake2b, val: u32) void {
        var b: [4]u8 = undefined;
        std.mem.writeInt(u32, &b, val, .little);
        self.update(&b);
    }

    fn finalize(self: *Blake2b, out: []u8) void {
        self.t += @intCast(self.buf_len);
        @memset(self.buf[self.buf_len..128], 0);
        self.compress(&self.buf, true);
        var full: [64]u8 = undefined;
        inline for (0..8) |i| {
            std.mem.writeInt(u64, full[i * 8 ..][0..8], self.h[i], .little);
        }
        @memcpy(out[0..self.out_len], full[0..self.out_len]);
    }
};

fn hPrime(out: []u8, chunks: []const []const u8) void {
    var len_le: [4]u8 = undefined;
    std.mem.writeInt(u32, &len_le, @intCast(out.len), .little);
    if (out.len <= 64) {
        var b2 = Blake2b.init(out.len);
        b2.update(&len_le);
        for (chunks) |ch| b2.update(ch);
        b2.finalize(out);
        return;
    }

    var v_prev: [64]u8 = undefined;
    {
        var b2 = Blake2b.init(64);
        b2.update(&len_le);
        for (chunks) |ch| b2.update(ch);
        b2.finalize(&v_prev);
    }
    @memcpy(out[0..32], v_prev[0..32]);

    var pos: usize = 32;
    while (out.len - pos > 64) {
        var v_next: [64]u8 = undefined;
        var b2 = Blake2b.init(64);
        b2.update(&v_prev);
        b2.finalize(&v_next);
        @memcpy(out[pos .. pos + 32], v_next[0..32]);
        v_prev = v_next;
        pos += 32;
    }

    const rem = out.len - pos;
    var b2_last = Blake2b.init(rem);
    b2_last.update(&v_prev);
    b2_last.finalize(out[pos..]);
}

inline fn fBlaMka(x: u64, y: u64) u64 {
    const x_lo: u64 = x & 0xFFFF_FFFF;
    const y_lo: u64 = y & 0xFFFF_FFFF;
    return x +% y +% (2 *% x_lo *% y_lo);
}

inline fn gRound(a: *u64, b: *u64, c: *u64, d: *u64) void {
    a.* = fBlaMka(a.*, b.*);
    d.* = rotr64(d.* ^ a.*, 32);
    c.* = fBlaMka(c.*, d.*);
    b.* = rotr64(b.* ^ c.*, 24);
    a.* = fBlaMka(a.*, b.*);
    d.* = rotr64(d.* ^ a.*, 16);
    c.* = fBlaMka(c.*, d.*);
    b.* = rotr64(b.* ^ c.*, 63);
}

inline fn permuteP(
    v0: *u64,
    v1: *u64,
    v2: *u64,
    v3: *u64,
    v4: *u64,
    v5: *u64,
    v6: *u64,
    v7: *u64,
    v8: *u64,
    v9: *u64,
    v10: *u64,
    v11: *u64,
    v12: *u64,
    v13: *u64,
    v14: *u64,
    v15: *u64,
) void {
    gRound(v0, v4, v8, v12);
    gRound(v1, v5, v9, v13);
    gRound(v2, v6, v10, v14);
    gRound(v3, v7, v11, v15);
    gRound(v0, v5, v10, v15);
    gRound(v1, v6, v11, v12);
    gRound(v2, v7, v8, v13);
    gRound(v3, v4, v9, v14);
}

fn fillBlock(prev: *const Block, ref: *const Block, dst: *Block, with_xor: bool) void {
    var r: Block = undefined;
    var z: Block = undefined;
    var i: usize = 0;
    while (i < BLOCK_QWORDS) : (i += 1) {
        r[i] = prev[i] ^ ref[i];
        z[i] = r[i];
    }

    var row: usize = 0;
    while (row < 8) : (row += 1) {
        const b = row * 16;
        permuteP(
            &z[b + 0], &z[b + 1], &z[b + 2], &z[b + 3],
            &z[b + 4], &z[b + 5], &z[b + 6], &z[b + 7],
            &z[b + 8], &z[b + 9], &z[b + 10], &z[b + 11],
            &z[b + 12], &z[b + 13], &z[b + 14], &z[b + 15],
        );
    }

    var col: usize = 0;
    while (col < 8) : (col += 1) {
        const c = col * 2;
        permuteP(
            &z[c + 0], &z[c + 1], &z[c + 16], &z[c + 17],
            &z[c + 32], &z[c + 33], &z[c + 48], &z[c + 49],
            &z[c + 64], &z[c + 65], &z[c + 80], &z[c + 81],
            &z[c + 96], &z[c + 97], &z[c + 112], &z[c + 113],
        );
    }

    if (with_xor) {
        var k: usize = 0;
        while (k < BLOCK_QWORDS) : (k += 1) {
            dst[k] ^= r[k] ^ z[k];
        }
    } else {
        var k: usize = 0;
        while (k < BLOCK_QWORDS) : (k += 1) {
            dst[k] = r[k] ^ z[k];
        }
    }
}

fn nextAddresses(address_block: *Block, input_block: *Block) void {
    const zero_block = [_]u64{0} ** BLOCK_QWORDS;
    input_block[6] +%= 1;
    var tmp: Block = undefined;
    fillBlock(&zero_block, input_block, &tmp, false);
    fillBlock(&zero_block, &tmp, address_block, false);
}

fn mapRefIndex(
    pass: u32,
    slice: u32,
    index: u32,
    same_lane: bool,
    lane_length: u32,
    segment_length: u32,
    j1: u32,
) u32 {
    var ref_area_size: u32 = undefined;
    if (pass == 0) {
        if (slice == 0) {
            ref_area_size = index - 1;
        } else if (same_lane) {
            ref_area_size = slice * segment_length + index - 1;
        } else {
            ref_area_size = slice * segment_length - @as(u32, if (index == 0) 1 else 0);
        }
    } else {
        if (same_lane) {
            ref_area_size = lane_length - segment_length + index - 1;
        } else {
            ref_area_size = lane_length - segment_length - @as(u32, if (index == 0) 1 else 0);
        }
    }

    var rel_pos: u64 = j1;
    rel_pos = (rel_pos * rel_pos) >> 32;
    rel_pos = @as(u64, ref_area_size) - 1 - ((@as(u64, ref_area_size) * rel_pos) >> 32);

    var start_pos: u32 = 0;
    if (pass != 0) {
        start_pos = if (slice == SYNC_POINTS - 1) 0 else (slice + 1) * segment_length;
    }
    return @intCast((@as(u64, start_pos) + rel_pos) % @as(u64, lane_length));
}

pub fn requiredBlocks(params: Params) Argon2Error!usize {
    if (params.lanes == 0 or params.t_cost == 0 or params.m_cost_kib < 8 * params.lanes) {
        return Argon2Error.InvalidParameters;
    }
    const q: u32 = params.m_cost_kib - (params.m_cost_kib % (4 * params.lanes));
    return @intCast(q);
}

pub fn hashWithWorkspace(
    password: []const u8,
    salt: []const u8,
    secret: []const u8,
    associated_data: []const u8,
    params: Params,
    workspace: []Block,
    out: []u8,
) Argon2Error!void {
    if (out.len < 4) {
        return Argon2Error.OutputTooShort;
    }
    const total_blocks = try requiredBlocks(params);
    if (workspace.len < total_blocks) {
        return Argon2Error.InsufficientWorkspace;
    }

    const lanes: u32 = params.lanes;
    const lane_length: u32 = @intCast(total_blocks / @as(usize, lanes));
    const segment_length: u32 = lane_length / SYNC_POINTS;

    var h0: [64]u8 = undefined;
    defer ct.secureZero(&h0);
    {
        var b2 = Blake2b.init(64);
        b2.updateU32Le(lanes);
        b2.updateU32Le(@intCast(out.len));
        b2.updateU32Le(params.m_cost_kib);
        b2.updateU32Le(params.t_cost);
        b2.updateU32Le(ARGON2_VERSION);
        b2.updateU32Le(ARGON2_TYPE_ID);
        b2.updateU32Le(@intCast(password.len));
        b2.update(password);
        b2.updateU32Le(@intCast(salt.len));
        b2.update(salt);
        b2.updateU32Le(@intCast(secret.len));
        b2.update(secret);
        b2.updateU32Le(@intCast(associated_data.len));
        b2.update(associated_data);
        b2.finalize(&h0);
    }

    var block_bytes: [BLOCK_BYTES]u8 = undefined;
    defer ct.secureZero(&block_bytes);
    var lane: u32 = 0;
    while (lane < lanes) : (lane += 1) {
        var col: u32 = 0;
        while (col < 2) : (col += 1) {
            var suffix: [8]u8 = undefined;
            std.mem.writeInt(u32, suffix[0..4], col, .little);
            std.mem.writeInt(u32, suffix[4..8], lane, .little);
            hPrime(&block_bytes, &.{ &h0, &suffix });
            const dst_idx = @as(usize, lane) * @as(usize, lane_length) + @as(usize, col);
            var w: usize = 0;
            while (w < BLOCK_QWORDS) : (w += 1) {
                workspace[dst_idx][w] = std.mem.readInt(u64, block_bytes[w * 8 ..][0..8], .little);
            }
        }
    }

    var pass: u32 = 0;
    while (pass < params.t_cost) : (pass += 1) {
        var slice: u32 = 0;
        while (slice < SYNC_POINTS) : (slice += 1) {
            var cur_lane: u32 = 0;
            while (cur_lane < lanes) : (cur_lane += 1) {
                const data_independent = (pass == 0) and (slice < 2);
                var addr_block = [_]u64{0} ** BLOCK_QWORDS;
                var input_block = [_]u64{0} ** BLOCK_QWORDS;
                if (data_independent) {
                    input_block[0] = pass;
                    input_block[1] = cur_lane;
                    input_block[2] = slice;
                    input_block[3] = @intCast(total_blocks);
                    input_block[4] = params.t_cost;
                    input_block[5] = ARGON2_TYPE_ID;
                    nextAddresses(&addr_block, &input_block);
                }

                const start_index: u32 = if (pass == 0 and slice == 0) 2 else 0;
                var index: u32 = start_index;
                while (index < segment_length) : (index += 1) {
                    const curr_offset = slice * segment_length + index;
                    const prev_offset = if (curr_offset == 0) lane_length - 1 else curr_offset - 1;
                    const lane_base = @as(usize, cur_lane) * @as(usize, lane_length);
                    const prev_idx = lane_base + @as(usize, prev_offset);
                    const curr_idx = lane_base + @as(usize, curr_offset);

                    var pseudo_rand: u64 = undefined;
                    if (data_independent) {
                        const addr_slot = index % BLOCK_QWORDS;
                        if (addr_slot == 0 and index > 0) {
                            nextAddresses(&addr_block, &input_block);
                        }
                        pseudo_rand = addr_block[addr_slot];
                    } else {
                        pseudo_rand = workspace[prev_idx][0];
                    }

                    const j1: u32 = @truncate(pseudo_rand);
                    const j2: u32 = @truncate(pseudo_rand >> 32);
                    const ref_lane: u32 = if (pass == 0 and slice == 0) cur_lane else j2 % lanes;
                    const same_lane = (ref_lane == cur_lane);
                    const ref_offset = mapRefIndex(
                        pass,
                        slice,
                        index,
                        same_lane,
                        lane_length,
                        segment_length,
                        j1,
                    );
                    const ref_idx = @as(usize, ref_lane) * @as(usize, lane_length) + @as(usize, ref_offset);
                    fillBlock(&workspace[prev_idx], &workspace[ref_idx], &workspace[curr_idx], pass != 0);
                }
            }
        }
    }

    var final_block = workspace[@as(usize, lane_length - 1)];
    var l_idx: u32 = 1;
    while (l_idx < lanes) : (l_idx += 1) {
        const last_idx = @as(usize, l_idx) * @as(usize, lane_length) + @as(usize, lane_length - 1);
        var w: usize = 0;
        while (w < BLOCK_QWORDS) : (w += 1) {
            final_block[w] ^= workspace[last_idx][w];
        }
    }

    var final_bytes: [BLOCK_BYTES]u8 = undefined;
    defer ct.secureZero(&final_bytes);
    var w: usize = 0;
    while (w < BLOCK_QWORDS) : (w += 1) {
        std.mem.writeInt(u64, final_bytes[w * 8 ..][0..8], final_block[w], .little);
    }
    hPrime(out, &.{&final_bytes});
}

pub fn meetsLeadingZeroBits(digest: []const u8, required_bits: u32) bool {
    const full_bytes = required_bits / 8;
    const rem_bits: u3 = @intCast(required_bits % 8);
    if (full_bytes > digest.len) {
        return false;
    }
    var acc: u8 = 0;
    var i: usize = 0;
    while (i < full_bytes) : (i += 1) {
        acc |= digest[i];
    }
    if (rem_bits > 0) {
        if (full_bytes >= digest.len) {
            return false;
        }
        const mask: u8 = @as(u8, 0xFF) << @intCast(8 - @as(u4, rem_bits));
        acc |= digest[full_bytes] & mask;
    }
    return ct.valueBarrierU8(ct.ctIsZeroU8(acc)) == 1;
}

pub export fn pm_argon2id_hash_with_workspace(
    password: [*]const u8,
    password_len: usize,
    salt: [*]const u8,
    salt_len: usize,
    m_cost_kib: u32,
    t_cost: u32,
    lanes: u32,
    workspace: [*]Block,
    workspace_blocks: usize,
    out: [*]u8,
    out_len: usize,
) u32 {
    hashWithWorkspace(
        password[0..password_len],
        salt[0..salt_len],
        &.{},
        &.{},
        .{ .m_cost_kib = m_cost_kib, .t_cost = t_cost, .lanes = lanes },
        workspace[0..workspace_blocks],
        out[0..out_len],
    ) catch return 0;
    return 1;
}

test "argon2id_64mib_gate RFC 9106 Section 5.3 official test vector and PoW difficulty check" {
    const password = [_]u8{0x01} ** 32;
    const salt = [_]u8{0x02} ** 16;
    const secret = [_]u8{0x03} ** 8;
    const ad = [_]u8{0x04} ** 12;

    var workspace: [32]Block = undefined;
    var tag: [32]u8 = undefined;
    try hashWithWorkspace(
        &password,
        &salt,
        &secret,
        &ad,
        .{ .m_cost_kib = 32, .t_cost = 3, .lanes = 4 },
        &workspace,
        &tag,
    );

    const expected = [32]u8{
        0x0d, 0x64, 0x0d, 0xf5, 0x8d, 0x78, 0x76, 0x6c,
        0x08, 0xc0, 0x37, 0xa3, 0x4a, 0x8b, 0x53, 0xc9,
        0xd0, 0x1e, 0xf0, 0x45, 0x2d, 0x75, 0xb6, 0x5e,
        0xb5, 0x25, 0x20, 0xe9, 0x6b, 0x01, 0xe6, 0x59,
    };
    try std.testing.expectEqual(expected, tag);

    const pow_ok = [4]u8{ 0x00, 0x0F, 0xFF, 0xFF };
    try std.testing.expect(meetsLeadingZeroBits(&pow_ok, 12));
    try std.testing.expect(!meetsLeadingZeroBits(&pow_ok, 13));
}

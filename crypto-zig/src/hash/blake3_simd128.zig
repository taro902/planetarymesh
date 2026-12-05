const std = @import("std");

pub const OUT_LEN: usize = 32;
pub const KEY_LEN: usize = 32;
pub const BLOCK_LEN: usize = 64;
pub const CHUNK_LEN: usize = 1_024;
pub const MAX_STACK_DEPTH: usize = 54;

pub const IV: [8]u32 = .{
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
};

const MSG_PERM: [16]usize = .{ 2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8 };

const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const PARENT: u32 = 1 << 2;
const ROOT: u32 = 1 << 3;
const KEYED_HASH: u32 = 1 << 4;
const DERIVE_KEY_CONTEXT: u32 = 1 << 5;
const DERIVE_KEY_MATERIAL: u32 = 1 << 6;

const Vec4 = @Vector(4, u32);
const Shift4 = @Vector(4, u5);

inline fn rotrVec4(v: Vec4, comptime n: u5) Vec4 {
    const rshift: Shift4 = @splat(n);
    const lshift: Shift4 = @splat(@intCast(32 - @as(u6, n)));
    return (v >> rshift) | (v << lshift);
}

inline fn permuteSchedule(m: [16]u32) [16]u32 {
    var next: [16]u32 = undefined;
    inline for (0..16) |i| {
        next[i] = m[MSG_PERM[i]];
    }
    return next;
}

pub fn compress(
    cv: [8]u32,
    block_words: [16]u32,
    counter: u64,
    block_len: u32,
    flags: u32,
) [16]u32 {
    var r0: Vec4 = .{ cv[0], cv[1], cv[2], cv[3] };
    var r1: Vec4 = .{ cv[4], cv[5], cv[6], cv[7] };
    var r2: Vec4 = .{ IV[0], IV[1], IV[2], IV[3] };
    var r3: Vec4 = .{
        @truncate(counter),
        @truncate(counter >> 32),
        block_len,
        flags,
    };

    var m = block_words;
    inline for (0..7) |round_idx| {
        const mx0: Vec4 = .{ m[0], m[2], m[4], m[6] };
        const my0: Vec4 = .{ m[1], m[3], m[5], m[7] };
        r0 = r0 +% r1 +% mx0;
        r3 = rotrVec4(r3 ^ r0, 16);
        r2 = r2 +% r3;
        r1 = rotrVec4(r1 ^ r2, 12);
        r0 = r0 +% r1 +% my0;
        r3 = rotrVec4(r3 ^ r0, 8);
        r2 = r2 +% r3;
        r1 = rotrVec4(r1 ^ r2, 7);

        r1 = @shuffle(u32, r1, undefined, [4]i32{ 1, 2, 3, 0 });
        r2 = @shuffle(u32, r2, undefined, [4]i32{ 2, 3, 0, 1 });
        r3 = @shuffle(u32, r3, undefined, [4]i32{ 3, 0, 1, 2 });

        const mx1: Vec4 = .{ m[8], m[10], m[12], m[14] };
        const my1: Vec4 = .{ m[9], m[11], m[13], m[15] };
        r0 = r0 +% r1 +% mx1;
        r3 = rotrVec4(r3 ^ r0, 16);
        r2 = r2 +% r3;
        r1 = rotrVec4(r1 ^ r2, 12);
        r0 = r0 +% r1 +% my1;
        r3 = rotrVec4(r3 ^ r0, 8);
        r2 = r2 +% r3;
        r1 = rotrVec4(r1 ^ r2, 7);

        r1 = @shuffle(u32, r1, undefined, [4]i32{ 3, 0, 1, 2 });
        r2 = @shuffle(u32, r2, undefined, [4]i32{ 2, 3, 0, 1 });
        r3 = @shuffle(u32, r3, undefined, [4]i32{ 1, 2, 3, 0 });

        if (round_idx < 6) {
            m = permuteSchedule(m);
        }
    }

    const cv0: Vec4 = .{ cv[0], cv[1], cv[2], cv[3] };
    const cv1: Vec4 = .{ cv[4], cv[5], cv[6], cv[7] };
    const o0: [4]u32 = r0 ^ r2;
    const o1: [4]u32 = r1 ^ r3;
    const o2: [4]u32 = r2 ^ cv0;
    const o3: [4]u32 = r3 ^ cv1;
    return .{
        o0[0], o0[1], o0[2], o0[3],
        o1[0], o1[1], o1[2], o1[3],
        o2[0], o2[1], o2[2], o2[3],
        o3[0], o3[1], o3[2], o3[3],
    };
}

fn wordsFromLeBytes(comptime N: usize, bytes: *const [N * 4]u8) [N]u32 {
    var out: [N]u32 = undefined;
    inline for (0..N) |i| {
        out[i] = std.mem.readInt(u32, bytes[i * 4 ..][0..4], .little);
    }
    return out;
}

fn first8Words(state: [16]u32) [8]u32 {
    return .{
        state[0], state[1], state[2], state[3],
        state[4], state[5], state[6], state[7],
    };
}

pub const Output = struct {
    input_cv: [8]u32,
    block_words: [16]u32,
    counter: u64,
    block_len: u32,
    flags: u32,

    pub fn chainingValue(self: Output) [8]u32 {
        return first8Words(compress(
            self.input_cv,
            self.block_words,
            self.counter,
            self.block_len,
            self.flags,
        ));
    }

    pub fn rootOutputBytes(self: Output, out: []u8) void {
        var block_counter: u64 = 0;
        var offset: usize = 0;
        while (offset < out.len) {
            const words = compress(
                self.input_cv,
                self.block_words,
                block_counter,
                self.block_len,
                self.flags | ROOT,
            );
            var block_bytes: [64]u8 = undefined;
            inline for (0..16) |i| {
                std.mem.writeInt(u32, block_bytes[i * 4 ..][0..4], words[i], .little);
            }
            const take = @min(64, out.len - offset);
            @memcpy(out[offset .. offset + take], block_bytes[0..take]);
            offset += take;
            block_counter += 1;
        }
    }
};

const ChunkState = struct {
    cv: [8]u32,
    chunk_counter: u64,
    block: [BLOCK_LEN]u8,
    block_len: u8,
    blocks_compressed: u8,
    flags: u32,

    fn init(key_words: [8]u32, chunk_counter: u64, flags: u32) ChunkState {
        return .{
            .cv = key_words,
            .chunk_counter = chunk_counter,
            .block = [_]u8{0} ** BLOCK_LEN,
            .block_len = 0,
            .blocks_compressed = 0,
            .flags = flags,
        };
    }

    fn len(self: *const ChunkState) usize {
        return @as(usize, self.blocks_compressed) * BLOCK_LEN + @as(usize, self.block_len);
    }

    fn startFlag(self: *const ChunkState) u32 {
        return if (self.blocks_compressed == 0) CHUNK_START else 0;
    }

    fn update(self: *ChunkState, input: []const u8) void {
        var pos: usize = 0;
        while (pos < input.len) {
            if (self.block_len == BLOCK_LEN) {
                const bw = wordsFromLeBytes(16, &self.block);
                self.cv = first8Words(compress(
                    self.cv,
                    bw,
                    self.chunk_counter,
                    BLOCK_LEN,
                    self.flags | self.startFlag(),
                ));
                self.blocks_compressed += 1;
                self.block = [_]u8{0} ** BLOCK_LEN;
                self.block_len = 0;
            }
            const want = BLOCK_LEN - @as(usize, self.block_len);
            const take = @min(want, input.len - pos);
            @memcpy(self.block[self.block_len .. self.block_len + take], input[pos .. pos + take]);
            self.block_len += @intCast(take);
            pos += take;
        }
    }

    fn output(self: *const ChunkState) Output {
        return .{
            .input_cv = self.cv,
            .block_words = wordsFromLeBytes(16, &self.block),
            .counter = self.chunk_counter,
            .block_len = self.block_len,
            .flags = self.flags | self.startFlag() | CHUNK_END,
        };
    }
};

fn parentOutput(left_cv: [8]u32, right_cv: [8]u32, key_words: [8]u32, flags: u32) Output {
    var block_words: [16]u32 = undefined;
    inline for (0..8) |i| {
        block_words[i] = left_cv[i];
        block_words[8 + i] = right_cv[i];
    }
    return .{
        .input_cv = key_words,
        .block_words = block_words,
        .counter = 0,
        .block_len = BLOCK_LEN,
        .flags = PARENT | flags,
    };
}

pub fn parentChainingValue(left_cv: [8]u32, right_cv: [8]u32) [8]u32 {
    return parentOutput(left_cv, right_cv, IV, 0).chainingValue();
}

pub fn parentRootHash(left_cv: [8]u32, right_cv: [8]u32) [OUT_LEN]u8 {
    var out: [OUT_LEN]u8 = undefined;
    parentOutput(left_cv, right_cv, IV, 0).rootOutputBytes(&out);
    return out;
}

pub const Hasher = struct {
    chunk: ChunkState,
    key_words: [8]u32,
    cv_stack: [MAX_STACK_DEPTH][8]u32,
    cv_stack_len: usize,
    flags: u32,

    pub fn init() Hasher {
        return initInternal(IV, 0);
    }

    pub fn initKeyed(key: *const [KEY_LEN]u8) Hasher {
        return initInternal(wordsFromLeBytes(8, key), KEYED_HASH);
    }

    pub fn initDeriveKey(context: []const u8) Hasher {
        var ctx_hasher = initInternal(IV, DERIVE_KEY_CONTEXT);
        ctx_hasher.update(context);
        var ctx_key: [KEY_LEN]u8 = undefined;
        ctx_hasher.finalize(&ctx_key);
        return initInternal(wordsFromLeBytes(8, &ctx_key), DERIVE_KEY_MATERIAL);
    }

    fn initInternal(key_words: [8]u32, flags: u32) Hasher {
        return .{
            .chunk = ChunkState.init(key_words, 0, flags),
            .key_words = key_words,
            .cv_stack = undefined,
            .cv_stack_len = 0,
            .flags = flags,
        };
    }

    fn addChunkChainingValue(self: *Hasher, new_cv: [8]u32, total_chunks_in: u64) void {
        var cv = new_cv;
        var total_chunks = total_chunks_in;
        while ((total_chunks & 1) == 0) {
            self.cv_stack_len -= 1;
            const left = self.cv_stack[self.cv_stack_len];
            cv = parentOutput(left, cv, self.key_words, self.flags).chainingValue();
            total_chunks >>= 1;
        }
        self.cv_stack[self.cv_stack_len] = cv;
        self.cv_stack_len += 1;
    }

    pub fn update(self: *Hasher, input: []const u8) void {
        var pos: usize = 0;
        while (pos < input.len) {
            if (self.chunk.len() == CHUNK_LEN) {
                const chunk_cv = self.chunk.output().chainingValue();
                const total_chunks = self.chunk.chunk_counter + 1;
                self.addChunkChainingValue(chunk_cv, total_chunks);
                self.chunk = ChunkState.init(self.key_words, total_chunks, self.flags);
            }
            const want = CHUNK_LEN - self.chunk.len();
            const take = @min(want, input.len - pos);
            self.chunk.update(input[pos .. pos + take]);
            pos += take;
        }
    }

    pub fn finalize(self: *const Hasher, out: []u8) void {
        var out_node = self.chunk.output();
        var parent_nodes = self.cv_stack_len;
        while (parent_nodes > 0) {
            parent_nodes -= 1;
            out_node = parentOutput(
                self.cv_stack[parent_nodes],
                out_node.chainingValue(),
                self.key_words,
                self.flags,
            );
        }
        out_node.rootOutputBytes(out);
    }
};

pub fn hash(data: []const u8) [OUT_LEN]u8 {
    var h = Hasher.init();
    h.update(data);
    var out: [OUT_LEN]u8 = undefined;
    h.finalize(&out);
    return out;
}

pub fn hashXof(data: []const u8, out: []u8) void {
    var h = Hasher.init();
    h.update(data);
    h.finalize(out);
}

pub fn hashKeyed(key: *const [KEY_LEN]u8, data: []const u8) [OUT_LEN]u8 {
    var h = Hasher.initKeyed(key);
    h.update(data);
    var out: [OUT_LEN]u8 = undefined;
    h.finalize(&out);
    return out;
}

pub fn deriveKey(context: []const u8, material: []const u8, out: []u8) void {
    var h = Hasher.initDeriveKey(context);
    h.update(material);
    h.finalize(out);
}

pub export fn pm_blake3_hash(input: [*]const u8, len: usize, out: *[OUT_LEN]u8) void {
    out.* = hash(input[0..len]);
}

pub export fn pm_blake3_hash_xof(
    input: [*]const u8,
    in_len: usize,
    out: [*]u8,
    out_len: usize,
) void {
    hashXof(input[0..in_len], out[0..out_len]);
}

pub export fn pm_blake3_keyed_hash(
    key: *const [KEY_LEN]u8,
    input: [*]const u8,
    len: usize,
    out: *[OUT_LEN]u8,
) void {
    out.* = hashKeyed(key, input[0..len]);
}

test "blake3_simd128 official vectors across single-block, multi-chunk, keyed, and derive_key" {
    const exp_empty = [32]u8{
        0xaf, 0x13, 0x49, 0xb9, 0xf5, 0xf9, 0xa1, 0xa6,
        0xa0, 0x40, 0x4d, 0xea, 0x36, 0xdc, 0xc9, 0x49,
        0x9b, 0xcb, 0x25, 0xc9, 0xad, 0xc1, 0x12, 0xb7,
        0xcc, 0x9a, 0x93, 0xca, 0xe4, 0x1f, 0x32, 0x62,
    };
    try std.testing.expectEqual(exp_empty, hash(&.{}));

    var buf: [2049]u8 = undefined;
    for (&buf, 0..) |*b, idx| {
        b.* = @intCast(idx % 251);
    }

    const exp_1 = [32]u8{
        0x2d, 0x3a, 0xde, 0xdf, 0xf1, 0x1b, 0x61, 0xf1,
        0x4c, 0x88, 0x6e, 0x35, 0xaf, 0xa0, 0x36, 0x73,
        0x6d, 0xcd, 0x87, 0xa7, 0x4d, 0x27, 0xb5, 0xc1,
        0x51, 0x02, 0x25, 0xd0, 0xf5, 0x92, 0xe2, 0x13,
    };
    try std.testing.expectEqual(exp_1, hash(buf[0..1]));

    const exp_1024 = [32]u8{
        0x42, 0x21, 0x47, 0x39, 0xf0, 0x95, 0xa4, 0x06,
        0xf3, 0xfc, 0x83, 0xde, 0xb8, 0x89, 0x74, 0x4a,
        0xc0, 0x0d, 0xf8, 0x31, 0xc1, 0x0d, 0xaa, 0x55,
        0x18, 0x9b, 0x5d, 0x12, 0x1c, 0x85, 0x5a, 0xf7,
    };
    try std.testing.expectEqual(exp_1024, hash(buf[0..1024]));

    const exp_1025 = [32]u8{
        0xd0, 0x02, 0x78, 0xae, 0x47, 0xeb, 0x27, 0xb3,
        0x4f, 0xae, 0xcf, 0x67, 0xb4, 0xfe, 0x26, 0x3f,
        0x82, 0xd5, 0x41, 0x29, 0x16, 0xc1, 0xff, 0xd9,
        0x7c, 0x8c, 0xb7, 0xfb, 0x81, 0x4b, 0x84, 0x44,
    };
    try std.testing.expectEqual(exp_1025, hash(buf[0..1025]));

    const exp_2049 = [32]u8{
        0x5f, 0x4d, 0x72, 0xf4, 0x0d, 0x7a, 0x5f, 0x82,
        0xb1, 0x5c, 0xa2, 0xb2, 0xe4, 0x4b, 0x1d, 0xe3,
        0xc2, 0xef, 0x86, 0xc4, 0x26, 0xc9, 0x5c, 0x1a,
        0xf0, 0xb6, 0x87, 0x95, 0x22, 0x56, 0x30, 0x30,
    };
    try std.testing.expectEqual(exp_2049, hash(buf[0..2049]));

    const test_key = "whats the Elvish word for friend".*;
    const exp_keyed = [32]u8{
        0xba, 0x8c, 0xed, 0x36, 0xf3, 0x27, 0x70, 0x0d,
        0x21, 0x3f, 0x12, 0x0b, 0x1a, 0x20, 0x7a, 0x3b,
        0x8c, 0x04, 0x33, 0x05, 0x28, 0x58, 0x6f, 0x41,
        0x4d, 0x09, 0xf2, 0xf7, 0xd9, 0xcc, 0xb7, 0xe6,
    };
    try std.testing.expectEqual(exp_keyed, hashKeyed(&test_key, buf[0..64]));

    var dk_out: [32]u8 = undefined;
    deriveKey("BLAKE3 2019-12-27 16:29:52 test vectors context", buf[0..64], &dk_out);
    const exp_dk = [32]u8{
        0xa5, 0xc4, 0xa7, 0x05, 0x3f, 0xa8, 0x6b, 0x64,
        0x74, 0x6d, 0x4b, 0xb6, 0x88, 0xd0, 0x6a, 0xd1,
        0xf0, 0x2a, 0x18, 0xfc, 0xe9, 0xaf, 0xd3, 0xe8,
        0x18, 0xfe, 0xfa, 0xa7, 0x12, 0x6b, 0xf7, 0x3e,
    };
    try std.testing.expectEqual(exp_dk, dk_out);
}
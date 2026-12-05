const std = @import("std");
const ct = @import("../constant_time.zig");

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;
pub const BLOCK_LEN: usize = 64;

pub const AeadError = error{
    AuthenticationFailed,
    OutputBufferMismatch,
};

const Vec4 = @Vector(4, u32);
const Shift4 = @Vector(4, u5);

const SIGMA: [4]u32 = .{ 0x61707865, 0x3320646e, 0x79622d32, 0x6b206574 };

inline fn rotlVec4(v: Vec4, comptime n: u5) Vec4 {
    const lshift: Shift4 = @splat(n);
    const rshift: Shift4 = @splat(@intCast(32 - @as(u6, n)));
    return (v << lshift) | (v >> rshift);
}

pub fn chacha20Block(key: *const [KEY_LEN]u8, counter: u32, nonce: *const [NONCE_LEN]u8) [BLOCK_LEN]u8 {
    const init_r0: Vec4 = SIGMA;
    const init_r1: Vec4 = .{
        std.mem.readInt(u32, key[0..4], .little),
        std.mem.readInt(u32, key[4..8], .little),
        std.mem.readInt(u32, key[8..12], .little),
        std.mem.readInt(u32, key[12..16], .little),
    };
    const init_r2: Vec4 = .{
        std.mem.readInt(u32, key[16..20], .little),
        std.mem.readInt(u32, key[20..24], .little),
        std.mem.readInt(u32, key[24..28], .little),
        std.mem.readInt(u32, key[28..32], .little),
    };
    const init_r3: Vec4 = .{
        counter,
        std.mem.readInt(u32, nonce[0..4], .little),
        std.mem.readInt(u32, nonce[4..8], .little),
        std.mem.readInt(u32, nonce[8..12], .little),
    };

    var r0 = init_r0;
    var r1 = init_r1;
    var r2 = init_r2;
    var r3 = init_r3;

    inline for (0..10) |_| {
        r0 +%= r1;
        r3 = rotlVec4(r3 ^ r0, 16);
        r2 +%= r3;
        r1 = rotlVec4(r1 ^ r2, 12);
        r0 +%= r1;
        r3 = rotlVec4(r3 ^ r0, 8);
        r2 +%= r3;
        r1 = rotlVec4(r1 ^ r2, 7);

        r1 = @shuffle(u32, r1, undefined, [4]i32{ 1, 2, 3, 0 });
        r2 = @shuffle(u32, r2, undefined, [4]i32{ 2, 3, 0, 1 });
        r3 = @shuffle(u32, r3, undefined, [4]i32{ 3, 0, 1, 2 });

        r0 +%= r1;
        r3 = rotlVec4(r3 ^ r0, 16);
        r2 +%= r3;
        r1 = rotlVec4(r1 ^ r2, 12);
        r0 +%= r1;
        r3 = rotlVec4(r3 ^ r0, 8);
        r2 +%= r3;
        r1 = rotlVec4(r1 ^ r2, 7);

        r1 = @shuffle(u32, r1, undefined, [4]i32{ 3, 0, 1, 2 });
        r2 = @shuffle(u32, r2, undefined, [4]i32{ 2, 3, 0, 1 });
        r3 = @shuffle(u32, r3, undefined, [4]i32{ 1, 2, 3, 0 });
    }

    const out_rows = [4][4]u32{
        r0 +% init_r0,
        r1 +% init_r1,
        r2 +% init_r2,
        r3 +% init_r3,
    };

    var out: [BLOCK_LEN]u8 = undefined;
    inline for (0..4) |row| {
        inline for (0..4) |col| {
            const off = (row * 4 + col) * 4;
            std.mem.writeInt(u32, out[off..][0..4], out_rows[row][col], .little);
        }
    }
    return out;
}

pub fn xorKeystream(
    key: *const [KEY_LEN]u8,
    initial_counter: u32,
    nonce: *const [NONCE_LEN]u8,
    dst: []u8,
    src: []const u8,
) void {
    const len = @min(dst.len, src.len);
    var counter = initial_counter;
    var pos: usize = 0;
    while (pos < len) {
        var block = chacha20Block(key, counter, nonce);
        defer ct.secureZero(&block);
        const take = @min(BLOCK_LEN, len - pos);
        var i: usize = 0;
        while (i + 16 <= take) : (i += 16) {
            const sv: @Vector(16, u8) = src[pos + i ..][0..16].*;
            const bv: @Vector(16, u8) = block[i..][0..16].*;
            dst[pos + i ..][0..16].* = sv ^ bv;
        }
        while (i < take) : (i += 1) {
            dst[pos + i] = src[pos + i] ^ block[i];
        }
        pos += take;
        counter +%= 1;
    }
}

pub const Poly1305 = struct {
    r: [5]u32,
    pad: [4]u32,
    h: [5]u32,
    buf: [16]u8,
    buf_len: usize,

    pub fn init(key: *const [32]u8) Poly1305 {
        const t0 = std.mem.readInt(u32, key[0..4], .little);
        const t1 = std.mem.readInt(u32, key[4..8], .little);
        const t2 = std.mem.readInt(u32, key[8..12], .little);
        const t3 = std.mem.readInt(u32, key[12..16], .little);

        return .{
            .r = .{
                t0 & 0x03FF_FFFF,
                ((t0 >> 26) | (t1 << 6)) & 0x03FF_FF03,
                ((t1 >> 20) | (t2 << 12)) & 0x03FF_C0FF,
                ((t2 >> 14) | (t3 << 18)) & 0x03F0_3FFF,
                (t3 >> 8) & 0x000F_FFFF,
            },
            .pad = .{
                std.mem.readInt(u32, key[16..20], .little),
                std.mem.readInt(u32, key[20..24], .little),
                std.mem.readInt(u32, key[24..28], .little),
                std.mem.readInt(u32, key[28..32], .little),
            },
            .h = .{ 0, 0, 0, 0, 0 },
            .buf = [_]u8{0} ** 16,
            .buf_len = 0,
        };
    }

    fn processBlock(self: *Poly1305, block: *const [16]u8, hibit: u32) void {
        const w0 = std.mem.readInt(u32, block[0..4], .little);
        const w1 = std.mem.readInt(u32, block[4..8], .little);
        const w2 = std.mem.readInt(u32, block[8..12], .little);
        const w3 = std.mem.readInt(u32, block[12..16], .little);

        const h0: u64 = @as(u64, self.h[0]) + @as(u64, w0 & 0x03FF_FFFF);
        const h1: u64 = @as(u64, self.h[1]) + @as(u64, ((w0 >> 26) | (w1 << 6)) & 0x03FF_FFFF);
        const h2: u64 = @as(u64, self.h[2]) + @as(u64, ((w1 >> 20) | (w2 << 12)) & 0x03FF_FFFF);
        const h3: u64 = @as(u64, self.h[3]) + @as(u64, ((w2 >> 14) | (w3 << 18)) & 0x03FF_FFFF);
        const h4: u64 = @as(u64, self.h[4]) + @as(u64, (w3 >> 8) | hibit);

        const r0: u64 = self.r[0];
        const r1: u64 = self.r[1];
        const r2: u64 = self.r[2];
        const r3: u64 = self.r[3];
        const r4: u64 = self.r[4];

        const s1: u64 = r1 * 5;
        const s2: u64 = r2 * 5;
        const s3: u64 = r3 * 5;
        const s4: u64 = r4 * 5;

        const d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
        var d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
        var d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
        var d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
        var d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;

        var c: u64 = d0 >> 26;
        var nh0: u32 = @truncate(d0 & 0x03FF_FFFF);
        d1 += c;
        c = d1 >> 26;
        var nh1: u32 = @truncate(d1 & 0x03FF_FFFF);
        d2 += c;
        c = d2 >> 26;
        const nh2: u32 = @truncate(d2 & 0x03FF_FFFF);
        d3 += c;
        c = d3 >> 26;
        const nh3: u32 = @truncate(d3 & 0x03FF_FFFF);
        d4 += c;
        c = d4 >> 26;
        const nh4: u32 = @truncate(d4 & 0x03FF_FFFF);
        const wrap: u64 = @as(u64, nh0) + c * 5;
        nh0 = @truncate(wrap & 0x03FF_FFFF);
        nh1 += @truncate(wrap >> 26);

        self.h = .{ nh0, nh1, nh2, nh3, nh4 };
    }

    pub fn update(self: *Poly1305, input: []const u8) void {
        var pos: usize = 0;
        if (self.buf_len > 0) {
            const need = 16 - self.buf_len;
            const take = @min(need, input.len);
            @memcpy(self.buf[self.buf_len .. self.buf_len + take], input[0..take]);
            self.buf_len += take;
            pos += take;
            if (self.buf_len == 16) {
                self.processBlock(&self.buf, 1 << 24);
                self.buf_len = 0;
            }
        }
        while (pos + 16 <= input.len) : (pos += 16) {
            self.processBlock(input[pos..][0..16], 1 << 24);
        }
        const rem = input.len - pos;
        if (rem > 0) {
            @memcpy(self.buf[0..rem], input[pos..]);
            self.buf_len = rem;
        }
    }

    pub fn padTo16(self: *Poly1305) void {
        if (self.buf_len > 0) {
            @memset(self.buf[self.buf_len..16], 0);
            self.processBlock(&self.buf, 1 << 24);
            self.buf_len = 0;
        }
    }

    pub fn finalize(self: *Poly1305) [TAG_LEN]u8 {
        if (self.buf_len > 0) {
            self.buf[self.buf_len] = 1;
            @memset(self.buf[self.buf_len + 1 .. 16], 0);
            self.processBlock(&self.buf, 0);
            self.buf_len = 0;
        }

        var h0 = self.h[0];
        var h1 = self.h[1];
        var h2 = self.h[2];
        var h3 = self.h[3];
        var h4 = self.h[4];

        var c: u32 = h1 >> 26;
        h1 &= 0x03FF_FFFF;
        h2 += c;
        c = h2 >> 26;
        h2 &= 0x03FF_FFFF;
        h3 += c;
        c = h3 >> 26;
        h3 &= 0x03FF_FFFF;
        h4 += c;
        c = h4 >> 26;
        h4 &= 0x03FF_FFFF;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= 0x03FF_FFFF;
        h1 += c;

        var g0 = h0 +% 5;
        c = g0 >> 26;
        g0 &= 0x03FF_FFFF;
        var g1 = h1 +% c;
        c = g1 >> 26;
        g1 &= 0x03FF_FFFF;
        var g2 = h2 +% c;
        c = g2 >> 26;
        g2 &= 0x03FF_FFFF;
        var g3 = h3 +% c;
        c = g3 >> 26;
        g3 &= 0x03FF_FFFF;
        const g4 = h4 +% c -% (@as(u32, 1) << 26);

        const select_g: u32 = ct.valueBarrierU32((g4 >> 31) -% 1);
        const keep_h: u32 = ~select_g;
        h0 = (h0 & keep_h) | (g0 & select_g);
        h1 = (h1 & keep_h) | (g1 & select_g);
        h2 = (h2 & keep_h) | (g2 & select_g);
        h3 = (h3 & keep_h) | (g3 & select_g);
        h4 = (h4 & keep_h) | (g4 & select_g);

        const f0: u64 = @as(u64, h0 | (h1 << 26)) + @as(u64, self.pad[0]);
        const f1: u64 = @as(u64, (h1 >> 6) | (h2 << 20)) + @as(u64, self.pad[1]) + (f0 >> 32);
        const f2: u64 = @as(u64, (h2 >> 12) | (h3 << 14)) + @as(u64, self.pad[2]) + (f1 >> 32);
        const f3: u64 = @as(u64, (h3 >> 18) | (h4 << 8)) + @as(u64, self.pad[3]) + (f2 >> 32);

        var tag: [TAG_LEN]u8 = undefined;
        std.mem.writeInt(u32, tag[0..4], @truncate(f0), .little);
        std.mem.writeInt(u32, tag[4..8], @truncate(f1), .little);
        std.mem.writeInt(u32, tag[8..12], @truncate(f2), .little);
        std.mem.writeInt(u32, tag[12..16], @truncate(f3), .little);

        ct.secureZeroU32(&self.r);
        ct.secureZeroU32(&self.pad);
        ct.secureZeroU32(&self.h);
        ct.secureZero(&self.buf);
        return tag;
    }
};

fn computeTag(
    key: *const [KEY_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    aad: []const u8,
    ciphertext: []const u8,
) [TAG_LEN]u8 {
    var otk_block = chacha20Block(key, 0, nonce);
    defer ct.secureZero(&otk_block);

    var poly = Poly1305.init(otk_block[0..32]);
    poly.update(aad);
    poly.padTo16();
    poly.update(ciphertext);
    poly.padTo16();

    var lengths: [16]u8 = undefined;
    std.mem.writeInt(u64, lengths[0..8], @intCast(aad.len), .little);
    std.mem.writeInt(u64, lengths[8..16], @intCast(ciphertext.len), .little);
    poly.update(&lengths);
    return poly.finalize();
}

pub fn encrypt(
    key: *const [KEY_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    aad: []const u8,
    plaintext: []const u8,
    ciphertext_out: []u8,
) AeadError![TAG_LEN]u8 {
    if (ciphertext_out.len != plaintext.len) {
        return AeadError.OutputBufferMismatch;
    }
    xorKeystream(key, 1, nonce, ciphertext_out, plaintext);
    return computeTag(key, nonce, aad, ciphertext_out);
}

pub fn decrypt(
    key: *const [KEY_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    aad: []const u8,
    ciphertext: []const u8,
    tag: *const [TAG_LEN]u8,
    plaintext_out: []u8,
) AeadError!void {
    if (plaintext_out.len != ciphertext.len) {
        return AeadError.OutputBufferMismatch;
    }
    const expected = computeTag(key, nonce, aad, ciphertext);
    if (!ct.ctEqualFixed(TAG_LEN, &expected, tag)) {
        ct.secureZero(plaintext_out);
        return AeadError.AuthenticationFailed;
    }
    xorKeystream(key, 1, nonce, plaintext_out, ciphertext);
}

pub export fn pm_aead_chacha20_poly1305_encrypt(
    key: *const [KEY_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    aad: [*]const u8,
    aad_len: usize,
    pt: [*]const u8,
    pt_len: usize,
    ct_out: [*]u8,
    tag_out: *[TAG_LEN]u8,
) u32 {
    const tag = encrypt(
        key,
        nonce,
        aad[0..aad_len],
        pt[0..pt_len],
        ct_out[0..pt_len],
    ) catch return 0;
    tag_out.* = tag;
    return 1;
}

pub export fn pm_aead_chacha20_poly1305_decrypt(
    key: *const [KEY_LEN]u8,
    nonce: *const [NONCE_LEN]u8,
    aad: [*]const u8,
    aad_len: usize,
    ct_in: [*]const u8,
    ct_len: usize,
    tag: *const [TAG_LEN]u8,
    pt_out: [*]u8,
) u32 {
    decrypt(
        key,
        nonce,
        aad[0..aad_len],
        ct_in[0..ct_len],
        tag,
        pt_out[0..ct_len],
    ) catch return 0;
    return 1;
}

test "chacha20_poly1305_simd RFC 8439 Section 2.8.2 vector and tamper rejection" {
    const key = [32]u8{
        0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
        0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x8e, 0x8f,
        0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97,
        0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f,
    };
    const nonce = [12]u8{ 0x07, 0x00, 0x00, 0x00, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47 };
    const aad = [12]u8{ 0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7 };
    const pt = "Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

    var out_ct: [pt.len]u8 = undefined;
    const tag = try encrypt(&key, &nonce, &aad, pt, &out_ct);

    const expected_tag = [16]u8{
        0x1a, 0xe1, 0x0b, 0x59, 0x4f, 0x09, 0xe2, 0x6a,
        0x7e, 0x90, 0x2e, 0xcb, 0xd0, 0x60, 0x06, 0x91,
    };
    const expected_ct_prefix = [16]u8{
        0xd3, 0x1a, 0x8d, 0x34, 0x64, 0x8e, 0x60, 0xdb,
        0x7b, 0x86, 0xaf, 0xbc, 0x53, 0xef, 0x7e, 0xc2,
    };
    try std.testing.expectEqual(expected_tag, tag);
    try std.testing.expectEqualSlices(u8, &expected_ct_prefix, out_ct[0..16]);

    var recovered: [pt.len]u8 = undefined;
    try decrypt(&key, &nonce, &aad, &out_ct, &tag, &recovered);
    try std.testing.expectEqualSlices(u8, pt, &recovered);

    var bad_tag = tag;
    bad_tag[15] ^= 1;
    try std.testing.expectError(
        AeadError.AuthenticationFailed,
        decrypt(&key, &nonce, &aad, &out_ct, &bad_tag, &recovered),
    );
}

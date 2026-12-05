const std = @import("std");
const ct = @import("../constant_time.zig");

pub const KEY_LEN: usize = 16;
pub const WIRE_AUTH_PREFIX_LEN: usize = 24;

const INIT_V0: u64 = 0x736f6d6570736575;
const INIT_V1: u64 = 0x646f72616e646f6d;
const INIT_V2: u64 = 0x6c7967656e657261;
const INIT_V3: u64 = 0x7465646279746573;

inline fn rotl64(x: u64, comptime n: u6) u64 {
    return (x << n) | (x >> @intCast(64 - @as(u7, n)));
}

pub const State = struct {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    buf: [8]u8,
    buf_len: usize,
    total_len: u64,

    pub fn init(key: *const [KEY_LEN]u8) State {
        const k0 = std.mem.readInt(u64, key[0..8], .little);
        const k1 = std.mem.readInt(u64, key[8..16], .little);
        return .{
            .v0 = INIT_V0 ^ k0,
            .v1 = INIT_V1 ^ k1,
            .v2 = INIT_V2 ^ k0,
            .v3 = INIT_V3 ^ k1,
            .buf = [_]u8{0} ** 8,
            .buf_len = 0,
            .total_len = 0,
        };
    }

    inline fn sipRound(self: *State) void {
        self.v0 +%= self.v1;
        self.v1 = rotl64(self.v1, 13);
        self.v1 ^= self.v0;
        self.v0 = rotl64(self.v0, 32);
        self.v2 +%= self.v3;
        self.v3 = rotl64(self.v3, 16);
        self.v3 ^= self.v2;
        self.v0 +%= self.v3;
        self.v3 = rotl64(self.v3, 21);
        self.v3 ^= self.v0;
        self.v2 +%= self.v1;
        self.v1 = rotl64(self.v1, 17);
        self.v1 ^= self.v2;
        self.v2 = rotl64(self.v2, 32);
    }

    inline fn absorbWord(self: *State, m: u64) void {
        self.v3 ^= m;
        self.sipRound();
        self.sipRound();
        self.v0 ^= m;
    }

    pub fn update(self: *State, input: []const u8) void {
        self.total_len +%= @intCast(input.len);
        var pos: usize = 0;

        if (self.buf_len > 0) {
            const need = 8 - self.buf_len;
            const take = @min(need, input.len);
            @memcpy(self.buf[self.buf_len .. self.buf_len + take], input[0..take]);
            self.buf_len += take;
            pos += take;
            if (self.buf_len == 8) {
                self.absorbWord(std.mem.readInt(u64, &self.buf, .little));
                self.buf_len = 0;
            }
        }

        while (pos + 8 <= input.len) : (pos += 8) {
            self.absorbWord(std.mem.readInt(u64, input[pos..][0..8], .little));
        }

        const rem = input.len - pos;
        if (rem > 0) {
            @memcpy(self.buf[0..rem], input[pos..]);
            self.buf_len = rem;
        }
    }

    pub fn finalize(self: *State) u64 {
        var b: u64 = (self.total_len & 0xFF) << 56;
        var i: usize = 0;
        while (i < self.buf_len) : (i += 1) {
            b |= @as(u64, self.buf[i]) << @intCast(i * 8);
        }
        self.absorbWord(b);
        self.v2 ^= 0xFF;
        self.sipRound();
        self.sipRound();
        self.sipRound();
        self.sipRound();
        const tag = self.v0 ^ self.v1 ^ self.v2 ^ self.v3;
        ct.secureZero(&self.buf);
        self.v0 = 0;
        self.v1 = 0;
        self.v2 = 0;
        self.v3 = 0;
        return tag;
    }
};

pub fn mac(key: *const [KEY_LEN]u8, msg: []const u8) u64 {
    var st = State.init(key);
    st.update(msg);
    return st.finalize();
}

pub fn macWirePacket(
    key: *const [KEY_LEN]u8,
    header_prefix_24: *const [WIRE_AUTH_PREFIX_LEN]u8,
    payload: []const u8,
) u64 {
    var st = State.init(key);
    st.update(header_prefix_24);
    st.update(payload);
    return st.finalize();
}

pub fn verifyWirePacket(
    key: *const [KEY_LEN]u8,
    header_prefix_24: *const [WIRE_AUTH_PREFIX_LEN]u8,
    payload: []const u8,
    expected_mac: u64,
) bool {
    const computed = macWirePacket(key, header_prefix_24, payload);
    return ct.valueBarrierU64(ct.ctEqU64(computed, expected_mac)) == 1;
}

pub export fn pm_siphash24_mac(key: *const [KEY_LEN]u8, msg: [*]const u8, len: usize) u64 {
    return mac(key, msg[0..len]);
}

pub export fn pm_siphash24_wire_mac(
    key: *const [KEY_LEN]u8,
    header_prefix_24: *const [WIRE_AUTH_PREFIX_LEN]u8,
    payload: [*]const u8,
    payload_len: usize,
) u64 {
    return macWirePacket(key, header_prefix_24, payload[0..payload_len]);
}

pub export fn pm_siphash24_wire_verify(
    key: *const [KEY_LEN]u8,
    header_prefix_24: *const [WIRE_AUTH_PREFIX_LEN]u8,
    payload: [*]const u8,
    payload_len: usize,
    expected_mac: u64,
) u32 {
    return if (verifyWirePacket(key, header_prefix_24, payload[0..payload_len], expected_mac)) 1 else 0;
}

test "siphash24_fast_mac Aumasson-Bernstein reference vectors and wire packet streaming" {
    const key = [16]u8{
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
        0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    };
    const msg = [15]u8{
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
        0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
    };

    try std.testing.expectEqual(@as(u64, 0x726fdb47dd0e0e31), mac(&key, msg[0..0]));
    try std.testing.expectEqual(@as(u64, 0x74f839c593dc67fd), mac(&key, msg[0..1]));
    try std.testing.expectEqual(@as(u64, 0xab0200f58b01d137), mac(&key, msg[0..7]));
    try std.testing.expectEqual(@as(u64, 0x93f5f5799a932462), mac(&key, msg[0..8]));
    try std.testing.expectEqual(@as(u64, 0xa129ca6149be45e5), mac(&key, &msg));

    var prefix: [24]u8 = undefined;
    for (&prefix, 0..) |*b, i| {
        b.* = @intCast(i + 1);
    }
    const payload = "PlanetaryMesh-256bit-Header-Body";
    var combined: [24 + payload.len]u8 = undefined;
    @memcpy(combined[0..24], &prefix);
    @memcpy(combined[24..], payload);

    const tag = macWirePacket(&key, &prefix, payload);
    try std.testing.expectEqual(mac(&key, &combined), tag);
    try std.testing.expect(verifyWirePacket(&key, &prefix, payload, tag));
    try std.testing.expect(!verifyWirePacket(&key, &prefix, payload, tag ^ 1));
}
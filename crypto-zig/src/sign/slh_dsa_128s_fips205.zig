pub const N: usize = 16;
pub const H_FULL: usize = 63;
pub const D_FULL: usize = 7;
pub const HP_FULL: usize = 9;
pub const A_FULL: usize = 12;
pub const K_FULL: usize = 14;
pub const WOTS_W: usize = 16;
pub const WOTS_LEN1: usize = 32;
pub const WOTS_LEN2: usize = 3;
pub const WOTS_LEN: usize = 35;

pub const PK_BYTES: usize = 2 * N;
pub const SK_BYTES: usize = 4 * N;
pub const SIG_BYTES: usize = (1 + K_FULL * (1 + A_FULL) + H_FULL + D_FULL * WOTS_LEN) * N;
pub const MD_BYTES_FULL: usize = 21;
pub const TREE_BYTES_FULL: usize = 7;
pub const LEAF_BYTES_FULL: usize = 2;
pub const HMSG_BYTES_FULL: usize = MD_BYTES_FULL + TREE_BYTES_FULL + LEAF_BYTES_FULL;

const ADRS_WOTS_HASH: u32 = 0;
const ADRS_WOTS_PK: u32 = 1;
const ADRS_TREE: u32 = 2;
const ADRS_FORS_TREE: u32 = 3;
const ADRS_FORS_ROOTS: u32 = 4;
const ADRS_WOTS_PRF: u32 = 5;
const ADRS_FORS_PRF: u32 = 6;

const KECCAK_RATE: usize = 136;

const KECCAK_RC: [24]u64 = .{
    0x0000000000000001, 0x0000000000008082, 0x800000000000808a, 0x8000000080008000,
    0x000000000000808b, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008a, 0x0000000000000088, 0x0000000080008009, 0x000000008000000a,
    0x000000008000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800a, 0x800000008000000a,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
};

const KECCAK_ROT: [25]u6 = .{
    0,  1,  62, 28, 27,
    36, 44, 6,  55, 20,
    3,  10, 43, 25, 39,
    41, 45, 15, 21, 8,
    18, 2,  61, 56, 14,
};

fn rotl64(val: u64, rot: u6) u64 {
    if (rot == 0) return val;
    return (val << rot) | (val >> (@as(u6, 0) -% rot));
}

fn keccakF1600(st: *[25]u64) void {
    for (0..24) |rnd| {
        var col: [5]u64 = undefined;
        for (0..5) |cx| {
            col[cx] = st[cx] ^ st[cx + 5] ^ st[cx + 10] ^ st[cx + 15] ^ st[cx + 20];
        }
        var dvec: [5]u64 = undefined;
        for (0..5) |dx| {
            dvec[dx] = col[(dx + 4) % 5] ^ rotl64(col[(dx + 1) % 5], 1);
        }
        for (0..5) |tx| {
            for (0..5) |ty| {
                st[tx + 5 * ty] ^= dvec[tx];
            }
        }
        var bmat: [25]u64 = undefined;
        for (0..5) |rx| {
            for (0..5) |ry| {
                const nx = ry;
                const ny = (2 * rx + 3 * ry) % 5;
                bmat[nx + 5 * ny] = rotl64(st[rx + 5 * ry], KECCAK_ROT[rx + 5 * ry]);
            }
        }
        for (0..5) |cy| {
            const row = 5 * cy;
            for (0..5) |cx| {
                st[row + cx] = bmat[row + cx] ^ ((~bmat[row + ((cx + 1) % 5)]) & bmat[row + ((cx + 2) % 5)]);
            }
        }
        st[0] ^= KECCAK_RC[rnd];
    }
}

const Shake256 = struct {
    st: [25]u64,
    buf: [KECCAK_RATE]u8,
    pos: usize,

    fn init() Shake256 {
        return .{
            .st = [_]u64{0} ** 25,
            .buf = [_]u8{0} ** KECCAK_RATE,
            .pos = 0,
        };
    }

    fn absorbBlock(self: *Shake256) void {
        for (0..(KECCAK_RATE / 8)) |lane_i| {
            const off = lane_i * 8;
            const word: u64 =
                (@as(u64, self.buf[off])) |
                (@as(u64, self.buf[off + 1]) << 8) |
                (@as(u64, self.buf[off + 2]) << 16) |
                (@as(u64, self.buf[off + 3]) << 24) |
                (@as(u64, self.buf[off + 4]) << 32) |
                (@as(u64, self.buf[off + 5]) << 40) |
                (@as(u64, self.buf[off + 6]) << 48) |
                (@as(u64, self.buf[off + 7]) << 56);
            self.st[lane_i] ^= word;
        }
        keccakF1600(&self.st);
        self.pos = 0;
    }

    fn update(self: *Shake256, input: []const u8) void {
        var idx: usize = 0;
        while (idx < input.len) {
            const take = @min(KECCAK_RATE - self.pos, input.len - idx);
            @memcpy(self.buf[self.pos .. self.pos + take], input[idx .. idx + take]);
            self.pos += take;
            idx += take;
            if (self.pos == KECCAK_RATE) {
                self.absorbBlock();
            }
        }
    }

    fn finalizeSqueeze(self: *Shake256, out: []u8) void {
        self.buf[self.pos] = 0x1F;
        if (self.pos + 1 < KECCAK_RATE) {
            @memset(self.buf[self.pos + 1 .. KECCAK_RATE], 0);
        }
        self.buf[KECCAK_RATE - 1] ^= 0x80;
        self.absorbBlock();

        var produced: usize = 0;
        while (produced < out.len) {
            var block_bytes: [KECCAK_RATE]u8 = undefined;
            for (0..(KECCAK_RATE / 8)) |lane_i| {
                const off = lane_i * 8;
                const lane = self.st[lane_i];
                block_bytes[off] = @truncate(lane);
                block_bytes[off + 1] = @truncate(lane >> 8);
                block_bytes[off + 2] = @truncate(lane >> 16);
                block_bytes[off + 3] = @truncate(lane >> 24);
                block_bytes[off + 4] = @truncate(lane >> 32);
                block_bytes[off + 5] = @truncate(lane >> 40);
                block_bytes[off + 6] = @truncate(lane >> 48);
                block_bytes[off + 7] = @truncate(lane >> 56);
            }
            const chunk = @min(KECCAK_RATE, out.len - produced);
            @memcpy(out[produced .. produced + chunk], block_bytes[0..chunk]);
            produced += chunk;
            if (produced < out.len) {
                keccakF1600(&self.st);
            }
        }
    }

    fn zeroize(self: *Shake256) void {
        secureZeroU64(&self.st);
        secureZeroBytes(&self.buf);
        @as(*volatile usize, &self.pos).* = 0;
    }
};

fn secureZeroBytes(buf: []u8) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u8, &buf[i]).* = 0;
    }
}

fn secureZeroU64(buf: []u64) void {
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        @as(*volatile u64, &buf[i]).* = 0;
    }
}

fn putBe32(dst: *[4]u8, val: u32) void {
    dst[0] = @truncate(val >> 24);
    dst[1] = @truncate(val >> 16);
    dst[2] = @truncate(val >> 8);
    dst[3] = @truncate(val);
}

fn adrsSetLayer(adrs: *[32]u8, layer: u32) void {
    putBe32(adrs[0..4], layer);
}

fn adrsSetTree(adrs: *[32]u8, tree_val: u64) void {
    @memset(adrs[4..8], 0);
    putBe32(adrs[8..12], @truncate(tree_val >> 32));
    putBe32(adrs[12..16], @truncate(tree_val));
}

fn adrsSetTypeClear(adrs: *[32]u8, typ: u32) void {
    putBe32(adrs[16..20], typ);
    @memset(adrs[20..32], 0);
}

fn adrsSetKeypair(adrs: *[32]u8, kp: u32) void {
    putBe32(adrs[20..24], kp);
}

fn adrsCopyKeypair(dst: *[32]u8, src: *const [32]u8) void {
    @memcpy(dst[20..24], src[20..24]);
}

fn adrsSetChainOrHeight(adrs: *[32]u8, val: u32) void {
    putBe32(adrs[24..28], val);
}

fn adrsSetHashOrIndex(adrs: *[32]u8, val: u32) void {
    putBe32(adrs[28..32], val);
}

fn hashF(pk_seed: *const [N]u8, adrs: *const [32]u8, m1: *const [N]u8, out: *[N]u8) void {
    var sh = Shake256.init();
    defer sh.zeroize();
    sh.update(pk_seed);
    sh.update(adrs);
    sh.update(m1);
    sh.finalizeSqueeze(out);
}

fn hashH(
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    left: *const [N]u8,
    right: *const [N]u8,
    out: *[N]u8,
) void {
    var sh = Shake256.init();
    sh.update(pk_seed);
    sh.update(adrs);
    sh.update(left);
    sh.update(right);
    sh.finalizeSqueeze(out);
}

fn hashPrf(pk_seed: *const [N]u8, sk_seed: *const [N]u8, adrs: *const [32]u8, out: *[N]u8) void {
    var sh = Shake256.init();
    defer sh.zeroize();
    sh.update(pk_seed);
    sh.update(adrs);
    sh.update(sk_seed);
    sh.finalizeSqueeze(out);
}

fn hashPrfMsg(sk_prf: *const [N]u8, opt_rand: *const [N]u8, msg: []const u8, out: *[N]u8) void {
    var sh = Shake256.init();
    defer sh.zeroize();
    sh.update(sk_prf);
    sh.update(opt_rand);
    sh.update(msg);
    sh.finalizeSqueeze(out);
}

fn hashHMsg(
    rand_r: *const [N]u8,
    pk_seed: *const [N]u8,
    pk_root: *const [N]u8,
    msg: []const u8,
    out: []u8,
) void {
    var sh = Shake256.init();
    sh.update(rand_r);
    sh.update(pk_seed);
    sh.update(pk_root);
    sh.update(msg);
    sh.finalizeSqueeze(out);
}

fn wotsChain(
    inp: *const [N]u8,
    start: usize,
    steps: usize,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    out: *[N]u8,
) void {
    @memcpy(out, inp);
    var local_adrs = adrs.*;
    var step_i: usize = 0;
    while (step_i < steps) : (step_i += 1) {
        adrsSetHashOrIndex(&local_adrs, @intCast(start + step_i));
        var next_buf: [N]u8 = undefined;
        defer secureZeroBytes(&next_buf);
        hashF(pk_seed, &local_adrs, out, &next_buf);
        @memcpy(out, &next_buf);
    }
}

fn wotsMsgDigits(msg16: *const [N]u8) [WOTS_LEN]u8 {
    var digits: [WOTS_LEN]u8 = undefined;
    var csum: u32 = 0;
    for (0..N) |bi| {
        const hi: u8 = (msg16[bi] >> 4) & 0x0F;
        const lo: u8 = msg16[bi] & 0x0F;
        digits[2 * bi] = hi;
        digits[2 * bi + 1] = lo;
        csum += @as(u32, 15 - hi) + @as(u32, 15 - lo);
    }
    digits[32] = @truncate((csum >> 8) & 0x0F);
    digits[33] = @truncate((csum >> 4) & 0x0F);
    digits[34] = @truncate(csum & 0x0F);
    return digits;
}

fn wotsPkGen(sk_seed: *const [N]u8, pk_seed: *const [N]u8, adrs: *const [32]u8, out: *[N]u8) void {
    var sk_adrs = adrs.*;
    adrsSetTypeClear(&sk_adrs, ADRS_WOTS_PRF);
    adrsCopyKeypair(&sk_adrs, adrs);

    var chain_adrs = adrs.*;
    adrsSetTypeClear(&chain_adrs, ADRS_WOTS_HASH);
    adrsCopyKeypair(&chain_adrs, adrs);

    var pk_adrs = adrs.*;
    adrsSetTypeClear(&pk_adrs, ADRS_WOTS_PK);
    adrsCopyKeypair(&pk_adrs, adrs);

    var sh = Shake256.init();
    defer sh.zeroize();
    sh.update(pk_seed);
    sh.update(&pk_adrs);
    for (0..WOTS_LEN) |ci| {
        adrsSetChainOrHeight(&sk_adrs, @intCast(ci));
        var sk_i: [N]u8 = undefined;
        defer secureZeroBytes(&sk_i);
        hashPrf(pk_seed, sk_seed, &sk_adrs, &sk_i);
        adrsSetChainOrHeight(&chain_adrs, @intCast(ci));
        var end_i: [N]u8 = undefined;
        wotsChain(&sk_i, 0, WOTS_W - 1, pk_seed, &chain_adrs, &end_i);
        sh.update(&end_i);
    }
    sh.finalizeSqueeze(out);
}

fn wotsSign(
    msg16: *const [N]u8,
    sk_seed: *const [N]u8,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    sig_out: []u8,
) void {
    const digits = wotsMsgDigits(msg16);
    var sk_adrs = adrs.*;
    adrsSetTypeClear(&sk_adrs, ADRS_WOTS_PRF);
    adrsCopyKeypair(&sk_adrs, adrs);

    var chain_adrs = adrs.*;
    adrsSetTypeClear(&chain_adrs, ADRS_WOTS_HASH);
    adrsCopyKeypair(&chain_adrs, adrs);

    for (0..WOTS_LEN) |ci| {
        adrsSetChainOrHeight(&sk_adrs, @intCast(ci));
        var sk_i: [N]u8 = undefined;
        defer secureZeroBytes(&sk_i);
        hashPrf(pk_seed, sk_seed, &sk_adrs, &sk_i);
        adrsSetChainOrHeight(&chain_adrs, @intCast(ci));
        var sig_i: [N]u8 = undefined;
        wotsChain(&sk_i, 0, digits[ci], pk_seed, &chain_adrs, &sig_i);
        @memcpy(sig_out[ci * N .. (ci + 1) * N], &sig_i);
    }
}

fn wotsPkFromSig(
    sig_in: []const u8,
    msg16: *const [N]u8,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    out: *[N]u8,
) void {
    const digits = wotsMsgDigits(msg16);
    var chain_adrs = adrs.*;
    adrsSetTypeClear(&chain_adrs, ADRS_WOTS_HASH);
    adrsCopyKeypair(&chain_adrs, adrs);

    var pk_adrs = adrs.*;
    adrsSetTypeClear(&pk_adrs, ADRS_WOTS_PK);
    adrsCopyKeypair(&pk_adrs, adrs);

    var sh = Shake256.init();
    sh.update(pk_seed);
    sh.update(&pk_adrs);
    for (0..WOTS_LEN) |ci| {
        adrsSetChainOrHeight(&chain_adrs, @intCast(ci));
        var s_part: [N]u8 = undefined;
        @memcpy(&s_part, sig_in[ci * N .. (ci + 1) * N]);
        var end_i: [N]u8 = undefined;
        wotsChain(&s_part, digits[ci], (WOTS_W - 1) - digits[ci], pk_seed, &chain_adrs, &end_i);
        sh.update(&end_i);
    }
    sh.finalizeSqueeze(out);
}

fn xmssNode(
    sk_seed: *const [N]u8,
    node_idx: u32,
    height: u32,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    out: *[N]u8,
) void {
    if (height == 0) {
        var leaf_adrs = adrs.*;
        adrsSetTypeClear(&leaf_adrs, ADRS_WOTS_HASH);
        adrsSetKeypair(&leaf_adrs, node_idx);
        wotsPkGen(sk_seed, pk_seed, &leaf_adrs, out);
        return;
    }
    var left_node: [N]u8 = undefined;
    var right_node: [N]u8 = undefined;
    xmssNode(sk_seed, 2 * node_idx, height - 1, pk_seed, adrs, &left_node);
    xmssNode(sk_seed, 2 * node_idx + 1, height - 1, pk_seed, adrs, &right_node);
    var tree_adrs = adrs.*;
    adrsSetTypeClear(&tree_adrs, ADRS_TREE);
    adrsSetChainOrHeight(&tree_adrs, height);
    adrsSetHashOrIndex(&tree_adrs, node_idx);
    hashH(pk_seed, &tree_adrs, &left_node, &right_node, out);
}

fn xmssSign(
    msg16: *const [N]u8,
    sk_seed: *const [N]u8,
    leaf_idx: u32,
    hp: usize,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    sig_out: []u8,
) void {
    var wots_adrs = adrs.*;
    adrsSetTypeClear(&wots_adrs, ADRS_WOTS_HASH);
    adrsSetKeypair(&wots_adrs, leaf_idx);
    wotsSign(msg16, sk_seed, pk_seed, &wots_adrs, sig_out[0 .. WOTS_LEN * N]);

    for (0..hp) |lvl| {
        const sh_amt: u5 = @intCast(lvl);
        const sib_idx: u32 = (leaf_idx >> sh_amt) ^ 1;
        var auth_node: [N]u8 = undefined;
        xmssNode(sk_seed, sib_idx, @intCast(lvl), pk_seed, adrs, &auth_node);
        const off = (WOTS_LEN + lvl) * N;
        @memcpy(sig_out[off .. off + N], &auth_node);
    }
}

fn xmssPkFromSig(
    leaf_idx: u32,
    sig_in: []const u8,
    msg16: *const [N]u8,
    hp: usize,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    out: *[N]u8,
) void {
    var wots_adrs = adrs.*;
    adrsSetTypeClear(&wots_adrs, ADRS_WOTS_HASH);
    adrsSetKeypair(&wots_adrs, leaf_idx);
    wotsPkFromSig(sig_in[0 .. WOTS_LEN * N], msg16, pk_seed, &wots_adrs, out);

    var tree_adrs = adrs.*;
    adrsSetTypeClear(&tree_adrs, ADRS_TREE);
    var cur_idx = leaf_idx;
    for (0..hp) |lvl| {
        const off = (WOTS_LEN + lvl) * N;
        var sib: [N]u8 = undefined;
        @memcpy(&sib, sig_in[off .. off + N]);
        adrsSetChainOrHeight(&tree_adrs, @intCast(lvl + 1));
        adrsSetHashOrIndex(&tree_adrs, cur_idx >> 1);
        var parent: [N]u8 = undefined;
        if ((cur_idx & 1) == 0) {
            hashH(pk_seed, &tree_adrs, out, &sib, &parent);
        } else {
            hashH(pk_seed, &tree_adrs, &sib, out, &parent);
        }
        @memcpy(out, &parent);
        cur_idx >>= 1;
    }
}

fn forsSkGen(
    sk_seed: *const [N]u8,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    idx: u32,
    out: *[N]u8,
) void {
    var prf_adrs = adrs.*;
    adrsSetTypeClear(&prf_adrs, ADRS_FORS_PRF);
    adrsCopyKeypair(&prf_adrs, adrs);
    adrsSetHashOrIndex(&prf_adrs, idx);
    hashPrf(pk_seed, sk_seed, &prf_adrs, out);
}

fn forsNode(
    sk_seed: *const [N]u8,
    node_idx: u32,
    height: u32,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    out: *[N]u8,
) void {
    if (height == 0) {
        var sk_leaf: [N]u8 = undefined;
        defer secureZeroBytes(&sk_leaf);
        forsSkGen(sk_seed, pk_seed, adrs, node_idx, &sk_leaf);
        var leaf_adrs = adrs.*;
        adrsSetTypeClear(&leaf_adrs, ADRS_FORS_TREE);
        adrsCopyKeypair(&leaf_adrs, adrs);
        adrsSetHashOrIndex(&leaf_adrs, node_idx);
        hashF(pk_seed, &leaf_adrs, &sk_leaf, out);
        return;
    }
    var left_n: [N]u8 = undefined;
    var right_n: [N]u8 = undefined;
    forsNode(sk_seed, 2 * node_idx, height - 1, pk_seed, adrs, &left_n);
    forsNode(sk_seed, 2 * node_idx + 1, height - 1, pk_seed, adrs, &right_n);
    var tree_adrs = adrs.*;
    adrsSetTypeClear(&tree_adrs, ADRS_FORS_TREE);
    adrsCopyKeypair(&tree_adrs, adrs);
    adrsSetChainOrHeight(&tree_adrs, height);
    adrsSetHashOrIndex(&tree_adrs, node_idx);
    hashH(pk_seed, &tree_adrs, &left_n, &right_n, out);
}

fn extractForsIndices(md: []const u8, a_h: usize, k_trees: usize, out_indices: []u32) void {
    var in_pos: usize = 0;
    var bits_avail: u5 = 0;
    var acc: u32 = 0;
    const mask: u32 = (@as(u32, 1) << @as(u5, @intCast(a_h))) - 1;
    for (0..k_trees) |ti| {
        while (bits_avail < a_h) {
            acc = (acc << 8) | @as(u32, md[in_pos]);
            in_pos += 1;
            bits_avail += 8;
        }
        bits_avail -= @as(u5, @intCast(a_h));
        out_indices[ti] = (acc >> bits_avail) & mask;
    }
}

fn forsSign(
    md: []const u8,
    sk_seed: *const [N]u8,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    a_h: usize,
    k_trees: usize,
    sig_out: []u8,
) void {
    var indices: [K_FULL]u32 = [_]u32{0} ** K_FULL;
    extractForsIndices(md, a_h, k_trees, indices[0..k_trees]);
    const tree_stride: usize = (1 + a_h) * N;
    const leaves_per_tree: u32 = @as(u32, 1) << @as(u5, @intCast(a_h));

    for (0..k_trees) |ti| {
        const idx = indices[ti];
        const base = @as(u32, @intCast(ti)) * leaves_per_tree;
        var sk_val: [N]u8 = undefined;
        defer secureZeroBytes(&sk_val);
        forsSkGen(sk_seed, pk_seed, adrs, base + idx, &sk_val);
        const out_base = ti * tree_stride;
        @memcpy(sig_out[out_base .. out_base + N], &sk_val);

        for (0..a_h) |lvl| {
            const sib_idx = (idx >> @as(u5, @intCast(lvl))) ^ 1;
            const tree_off = @as(u32, @intCast(ti)) << @as(u5, @intCast(a_h - lvl));
            var auth_n: [N]u8 = undefined;
            forsNode(sk_seed, tree_off + sib_idx, @intCast(lvl), pk_seed, adrs, &auth_n);
            const a_off = out_base + (1 + lvl) * N;
            @memcpy(sig_out[a_off .. a_off + N], &auth_n);
        }
    }
}

fn forsPkFromSig(
    sig_in: []const u8,
    md: []const u8,
    pk_seed: *const [N]u8,
    adrs: *const [32]u8,
    a_h: usize,
    k_trees: usize,
    pk_out: *[N]u8,
) void {
    var indices: [K_FULL]u32 = [_]u32{0} ** K_FULL;
    extractForsIndices(md, a_h, k_trees, indices[0..k_trees]);
    const tree_stride: usize = (1 + a_h) * N;
    const leaves_per_tree: u32 = @as(u32, 1) << @as(u5, @intCast(a_h));

    var root_adrs = adrs.*;
    adrsSetTypeClear(&root_adrs, ADRS_FORS_ROOTS);
    adrsCopyKeypair(&root_adrs, adrs);

    var sh = Shake256.init();
    sh.update(pk_seed);
    sh.update(&root_adrs);

    for (0..k_trees) |ti| {
        const idx = indices[ti];
        const in_base = ti * tree_stride;
        var sk_val: [N]u8 = undefined;
        @memcpy(&sk_val, sig_in[in_base .. in_base + N]);

        var cur_idx: u32 = @as(u32, @intCast(ti)) * leaves_per_tree + idx;
        var node_adrs = adrs.*;
        adrsSetTypeClear(&node_adrs, ADRS_FORS_TREE);
        adrsCopyKeypair(&node_adrs, adrs);
        adrsSetHashOrIndex(&node_adrs, cur_idx);

        var node_val: [N]u8 = undefined;
        hashF(pk_seed, &node_adrs, &sk_val, &node_val);

        for (0..a_h) |lvl| {
            const a_off = in_base + (1 + lvl) * N;
            var sib: [N]u8 = undefined;
            @memcpy(&sib, sig_in[a_off .. a_off + N]);
            adrsSetChainOrHeight(&node_adrs, @intCast(lvl + 1));
            adrsSetHashOrIndex(&node_adrs, cur_idx >> 1);
            var parent: [N]u8 = undefined;
            if ((cur_idx & 1) == 0) {
                hashH(pk_seed, &node_adrs, &node_val, &sib, &parent);
            } else {
                hashH(pk_seed, &node_adrs, &sib, &node_val, &parent);
            }
            @memcpy(&node_val, &parent);
            cur_idx >>= 1;
        }
        sh.update(&node_val);
    }
    sh.finalizeSqueeze(pk_out);
}

fn ctEqual(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) return false;
    var diff: u8 = 0;
    for (0..a.len) |i| {
        diff |= a[i] ^ b[i];
    }
    return diff == 0;
}

fn readBeU64Mask(bytes: []const u8, bit_count: usize) u64 {
    var acc: u64 = 0;
    for (bytes) |byte_val| {
        acc = (acc << 8) | @as(u64, byte_val);
    }
    if (bit_count >= 64) return acc;
    const mask: u64 = (@as(u64, 1) << @as(u6, @intCast(bit_count))) - 1;
    return acc & mask;
}

fn slhKeygenParam(
    seed48: *const [3 * N]u8,
    d_layers: usize,
    hp: usize,
    pk_out: *[PK_BYTES]u8,
    sk_out: *[SK_BYTES]u8,
) void {
    var sk_seed: [N]u8 = undefined;
    defer secureZeroBytes(&sk_seed);
    var sk_prf: [N]u8 = undefined;
    defer secureZeroBytes(&sk_prf);
    var pk_seed: [N]u8 = undefined;
    @memcpy(&sk_seed, seed48[0..N]);
    @memcpy(&sk_prf, seed48[N .. 2 * N]);
    @memcpy(&pk_seed, seed48[2 * N .. 3 * N]);

    var top_adrs: [32]u8 = [_]u8{0} ** 32;
    adrsSetLayer(&top_adrs, @intCast(d_layers - 1));
    var pk_root: [N]u8 = undefined;
    xmssNode(&sk_seed, 0, @intCast(hp), &pk_seed, &top_adrs, &pk_root);

    @memcpy(pk_out[0..N], &pk_seed);
    @memcpy(pk_out[N .. 2 * N], &pk_root);
    @memcpy(sk_out[0..N], &sk_seed);
    @memcpy(sk_out[N .. 2 * N], &sk_prf);
    @memcpy(sk_out[2 * N .. 3 * N], &pk_seed);
    @memcpy(sk_out[3 * N .. 4 * N], &pk_root);
}

fn slhSignParam(
    msg: []const u8,
    sk: *const [SK_BYTES]u8,
    opt_rand: *const [N]u8,
    d_layers: usize,
    hp: usize,
    a_h: usize,
    k_trees: usize,
    sig_out: []u8,
) void {
    var sk_seed: [N]u8 = undefined;
    defer secureZeroBytes(&sk_seed);
    var sk_prf: [N]u8 = undefined;
    defer secureZeroBytes(&sk_prf);
    var pk_seed: [N]u8 = undefined;
    var pk_root: [N]u8 = undefined;
    @memcpy(&sk_seed, sk[0..N]);
    @memcpy(&sk_prf, sk[N .. 2 * N]);
    @memcpy(&pk_seed, sk[2 * N .. 3 * N]);
    @memcpy(&pk_root, sk[3 * N .. 4 * N]);

    var rand_r: [N]u8 = undefined;
    defer secureZeroBytes(&rand_r);
    hashPrfMsg(&sk_prf, opt_rand, msg, &rand_r);
    @memcpy(sig_out[0..N], &rand_r);

    const md_len: usize = (k_trees * a_h + 7) >> 3;
    const h_total: usize = d_layers * hp;
    const tree_bits: usize = h_total - hp;
    const tree_len: usize = (tree_bits + 7) >> 3;
    const leaf_len: usize = (hp + 7) >> 3;
    const digest_len: usize = md_len + tree_len + leaf_len;

    var digest_buf: [64]u8 = [_]u8{0} ** 64;
    defer secureZeroBytes(&digest_buf);
    hashHMsg(&rand_r, &pk_seed, &pk_root, msg, digest_buf[0..digest_len]);

    const md_slice = digest_buf[0..md_len];
    var tree_idx: u64 = readBeU64Mask(digest_buf[md_len .. md_len + tree_len], tree_bits);
    var leaf_idx: u32 = @truncate(readBeU64Mask(digest_buf[md_len + tree_len .. digest_len], hp));

    var fors_adrs: [32]u8 = [_]u8{0} ** 32;
    adrsSetLayer(&fors_adrs, 0);
    adrsSetTree(&fors_adrs, tree_idx);
    adrsSetTypeClear(&fors_adrs, ADRS_FORS_TREE);
    adrsSetKeypair(&fors_adrs, leaf_idx);

    const fors_sig_len: usize = k_trees * (1 + a_h) * N;
    forsSign(md_slice, &sk_seed, &pk_seed, &fors_adrs, a_h, k_trees, sig_out[N .. N + fors_sig_len]);

    var cur_root: [N]u8 = undefined;
    forsPkFromSig(
        sig_out[N .. N + fors_sig_len],
        md_slice,
        &pk_seed,
        &fors_adrs,
        a_h,
        k_trees,
        &cur_root,
    );

    const xmss_sig_len: usize = (WOTS_LEN + hp) * N;
    const leaf_mask: u64 = (@as(u64, 1) << @as(u6, @intCast(hp))) - 1;
    var sig_pos: usize = N + fors_sig_len;
    for (0..d_layers) |layer_i| {
        var ht_adrs: [32]u8 = [_]u8{0} ** 32;
        adrsSetLayer(&ht_adrs, @intCast(layer_i));
        adrsSetTree(&ht_adrs, tree_idx);
        xmssSign(&cur_root, &sk_seed, leaf_idx, hp, &pk_seed, &ht_adrs, sig_out[sig_pos .. sig_pos + xmss_sig_len]);
        if (layer_i + 1 < d_layers) {
            var next_root: [N]u8 = undefined;
            xmssPkFromSig(
                leaf_idx,
                sig_out[sig_pos .. sig_pos + xmss_sig_len],
                &cur_root,
                hp,
                &pk_seed,
                &ht_adrs,
                &next_root,
            );
            @memcpy(&cur_root, &next_root);
            leaf_idx = @truncate(tree_idx & leaf_mask);
            tree_idx >>= @as(u6, @intCast(hp));
        }
        sig_pos += xmss_sig_len;
    }
}

fn slhVerifyParam(
    msg: []const u8,
    sig_in: []const u8,
    pk: *const [PK_BYTES]u8,
    d_layers: usize,
    hp: usize,
    a_h: usize,
    k_trees: usize,
) bool {
    const fors_sig_len: usize = k_trees * (1 + a_h) * N;
    const xmss_sig_len: usize = (WOTS_LEN + hp) * N;
    const expected_sig_len: usize = N + fors_sig_len + d_layers * xmss_sig_len;
    if (sig_in.len != expected_sig_len) return false;

    var pk_seed: [N]u8 = undefined;
    var pk_root: [N]u8 = undefined;
    var rand_r: [N]u8 = undefined;
    @memcpy(&pk_seed, pk[0..N]);
    @memcpy(&pk_root, pk[N .. 2 * N]);
    @memcpy(&rand_r, sig_in[0..N]);

    const md_len: usize = (k_trees * a_h + 7) >> 3;
    const h_total: usize = d_layers * hp;
    const tree_bits: usize = h_total - hp;
    const tree_len: usize = (tree_bits + 7) >> 3;
    const leaf_len: usize = (hp + 7) >> 3;
    const digest_len: usize = md_len + tree_len + leaf_len;

    var digest_buf: [64]u8 = [_]u8{0} ** 64;
    hashHMsg(&rand_r, &pk_seed, &pk_root, msg, digest_buf[0..digest_len]);

    const md_slice = digest_buf[0..md_len];
    var tree_idx: u64 = readBeU64Mask(digest_buf[md_len .. md_len + tree_len], tree_bits);
    var leaf_idx: u32 = @truncate(readBeU64Mask(digest_buf[md_len + tree_len .. digest_len], hp));

    var fors_adrs: [32]u8 = [_]u8{0} ** 32;
    adrsSetLayer(&fors_adrs, 0);
    adrsSetTree(&fors_adrs, tree_idx);
    adrsSetTypeClear(&fors_adrs, ADRS_FORS_TREE);
    adrsSetKeypair(&fors_adrs, leaf_idx);

    var cur_root: [N]u8 = undefined;
    forsPkFromSig(
        sig_in[N .. N + fors_sig_len],
        md_slice,
        &pk_seed,
        &fors_adrs,
        a_h,
        k_trees,
        &cur_root,
    );

    const leaf_mask: u64 = (@as(u64, 1) << @as(u6, @intCast(hp))) - 1;
    var sig_pos: usize = N + fors_sig_len;
    for (0..d_layers) |layer_i| {
        var ht_adrs: [32]u8 = [_]u8{0} ** 32;
        adrsSetLayer(&ht_adrs, @intCast(layer_i));
        adrsSetTree(&ht_adrs, tree_idx);
        var next_root: [N]u8 = undefined;
        xmssPkFromSig(
            leaf_idx,
            sig_in[sig_pos .. sig_pos + xmss_sig_len],
            &cur_root,
            hp,
            &pk_seed,
            &ht_adrs,
            &next_root,
        );
        @memcpy(&cur_root, &next_root);
        leaf_idx = @truncate(tree_idx & leaf_mask);
        tree_idx >>= @as(u6, @intCast(hp));
        sig_pos += xmss_sig_len;
    }

    return ctEqual(&cur_root, &pk_root);
}

export fn pm_slhdsa128s_keygen(
    seed_ptr: ?[*]const u8,
    pk_out_ptr: ?[*]u8,
    sk_out_ptr: ?[*]u8,
) i32 {
    const s_ptr = seed_ptr orelse return -2;
    const pk_ptr = pk_out_ptr orelse return -2;
    const sk_ptr = sk_out_ptr orelse return -2;
    var seed48: [3 * N]u8 = undefined;
    defer secureZeroBytes(&seed48);
    @memcpy(&seed48, s_ptr[0 .. 3 * N]);
    var pk: [PK_BYTES]u8 = undefined;
    var sk: [SK_BYTES]u8 = undefined;
    defer secureZeroBytes(&sk);
    slhKeygenParam(&seed48, D_FULL, HP_FULL, &pk, &sk);
    @memcpy(pk_ptr[0..PK_BYTES], &pk);
    @memcpy(sk_ptr[0..SK_BYTES], &sk);
    return 0;
}

export fn pm_slhdsa128s_sign(
    msg_ptr: ?[*]const u8,
    msg_len: usize,
    sk_ptr: ?[*]const u8,
    opt_rand_ptr: ?[*]const u8,
    sig_out_ptr: ?[*]u8,
) i32 {
    const sk_raw = sk_ptr orelse return -2;
    const opt_raw = opt_rand_ptr orelse return -2;
    const sig_raw = sig_out_ptr orelse return -2;
    const msg_slice: []const u8 = if (msg_len == 0)
        &[_]u8{}
    else blk: {
        const m_raw = msg_ptr orelse return -2;
        break :blk m_raw[0..msg_len];
    };
    var sk: [SK_BYTES]u8 = undefined;
    defer secureZeroBytes(&sk);
    var opt_rand: [N]u8 = undefined;
    defer secureZeroBytes(&opt_rand);
    @memcpy(&sk, sk_raw[0..SK_BYTES]);
    @memcpy(&opt_rand, opt_raw[0..N]);
    slhSignParam(msg_slice, &sk, &opt_rand, D_FULL, HP_FULL, A_FULL, K_FULL, sig_raw[0..SIG_BYTES]);
    return 0;
}

export fn pm_slhdsa128s_verify(
    msg_ptr: ?[*]const u8,
    msg_len: usize,
    sig_ptr: ?[*]const u8,
    pk_ptr: ?[*]const u8,
) i32 {
    const sig_raw = sig_ptr orelse return -2;
    const pk_raw = pk_ptr orelse return -2;
    const msg_slice: []const u8 = if (msg_len == 0)
        &[_]u8{}
    else blk: {
        const m_raw = msg_ptr orelse return -2;
        break :blk m_raw[0..msg_len];
    };
    var pk: [PK_BYTES]u8 = undefined;
    @memcpy(&pk, pk_raw[0..PK_BYTES]);
    const ok = slhVerifyParam(msg_slice, sig_raw[0..SIG_BYTES], &pk, D_FULL, HP_FULL, A_FULL, K_FULL);
    return if (ok) 0 else -1;
}

test "fips202 shake256 kat vectors" {
    const testing = @import("std").testing;
    var out_empty: [16]u8 = undefined;
    var sh0 = Shake256.init();
    sh0.finalizeSqueeze(&out_empty);
    const exp_empty = [16]u8{
        0x46, 0xb9, 0xdd, 0x2b, 0x0b, 0xa8, 0x8d, 0x13,
        0x23, 0x3b, 0x3f, 0xeb, 0x74, 0x3e, 0xeb, 0x24,
    };
    try testing.expectEqualSlices(u8, &exp_empty, &out_empty);

    var out_abc: [16]u8 = undefined;
    var sh1 = Shake256.init();
    sh1.update("abc");
    sh1.finalizeSqueeze(&out_abc);
    const exp_abc = [16]u8{
        0x48, 0x33, 0x66, 0x60, 0x13, 0x60, 0xa8, 0x77,
        0x1c, 0x68, 0x63, 0x08, 0x0c, 0xc4, 0x11, 0x4d,
    };
    try testing.expectEqualSlices(u8, &exp_abc, &out_abc);
}

test "fips205 slh-dsa-128s constants wots fors and hypertree roundtrip" {
    const testing = @import("std").testing;
    try testing.expectEqual(@as(usize, 32), PK_BYTES);
    try testing.expectEqual(@as(usize, 64), SK_BYTES);
    try testing.expectEqual(@as(usize, 7856), SIG_BYTES);
    try testing.expectEqual(@as(usize, 30), HMSG_BYTES_FULL);

    const seed48: [3 * N]u8 = .{
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
        0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10,
        0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18,
        0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20,
        0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
        0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
    };
    var pk: [PK_BYTES]u8 = undefined;
    var sk: [SK_BYTES]u8 = undefined;
    slhKeygenParam(&seed48, 2, 3, &pk, &sk);

    const opt_rand: [N]u8 = [_]u8{0x5A} ** N;
    const msg = "PlanetaryMesh-Epoch-Checkpoint-43";
    const red_sig_len: usize = (1 + 4 * (1 + 4) + 2 * (WOTS_LEN + 3)) * N;
    var sig_buf: [red_sig_len]u8 = undefined;
    slhSignParam(msg, &sk, &opt_rand, 2, 3, 4, 4, &sig_buf);

    try testing.expectEqual(true, slhVerifyParam(msg, &sig_buf, &pk, 2, 3, 4, 4));

    sig_buf[N + 3] ^= 0x01;
    try testing.expectEqual(false, slhVerifyParam(msg, &sig_buf, &pk, 2, 3, 4, 4));

    var zero_sig: [SIG_BYTES]u8 = [_]u8{0} ** SIG_BYTES;
    const full_rc = pm_slhdsa128s_verify(msg.ptr, msg.len, &zero_sig, &pk);
    try testing.expectEqual(@as(i32, -1), full_rc);
}

test "slh_dsa_128s_volatile_zeroization" {
    const testing = @import("std").testing;
    var b = [_]u8{0x5C} ** 32;
    secureZeroBytes(&b);
    for (b) |v| try testing.expectEqual(@as(u8, 0), v);

    var u = [_]u64{0x0123_4567_89AB_CDEF} ** 4;
    secureZeroU64(&u);
    for (u) |v| try testing.expectEqual(@as(u64, 0), v);

    var sh = Shake256.init();
    sh.update("secret-slh-seed");
    var digest: [16]u8 = undefined;
    sh.finalizeSqueeze(&digest);
    sh.zeroize();
    for (sh.st) |v| try testing.expectEqual(@as(u64, 0), v);
    for (sh.buf) |v| try testing.expectEqual(@as(u8, 0), v);
    try testing.expectEqual(@as(usize, 0), sh.pos);
}

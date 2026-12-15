struct MerkleConfig {
    num_pairs: u32,
    is_root_level: u32,
    level_index: u32,
    pad0: u32,
}

@group(0) @binding(0) var<uniform> cfg: MerkleConfig;
@group(0) @binding(1) var<storage, read> src_nodes: array<u32>;

@group(1) @binding(0) var<storage, read_write> dst_nodes: array<u32>;
@group(1) @binding(1) var<storage, read_write> merkle_stats: array<u32>;

const IV0: u32 = 0x6A09E667u;
const IV1: u32 = 0xBB67AE85u;
const IV2: u32 = 0x3C6EF372u;
const IV3: u32 = 0xA54FF53Au;
const IV4: u32 = 0x510E527Fu;
const IV5: u32 = 0x9B05688Cu;
const IV6: u32 = 0x1F83D9ABu;
const IV7: u32 = 0x5BE0CD19u;

const FLAG_PARENT: u32 = 4u;
const FLAG_ROOT: u32 = 8u;

fn rotr32(x: u32, n: u32) -> u32 {
    return (x >> n) | (x << (32u - n));
}

fn blake3_g(va: u32, vb: u32, vc: u32, vd: u32, mx: u32, my: u32) -> vec4<u32> {
    var a: u32 = va + vb + mx;
    var d: u32 = rotr32(vd ^ a, 16u);
    var c: u32 = vc + d;
    var b: u32 = rotr32(vb ^ c, 12u);
    a = a + b + my;
    d = rotr32(d ^ a, 8u);
    c = c + d;
    b = rotr32(b ^ c, 7u);
    return vec4<u32>(a, b, c, d);
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let pair_idx: u32 = global_id.x;
    if (pair_idx >= cfg.num_pairs) {
        return;
    }

    let src_base: u32 = pair_idx * 16u;
    var m0: u32 = src_nodes[src_base];
    var m1: u32 = src_nodes[src_base + 1u];
    var m2: u32 = src_nodes[src_base + 2u];
    var m3: u32 = src_nodes[src_base + 3u];
    var m4: u32 = src_nodes[src_base + 4u];
    var m5: u32 = src_nodes[src_base + 5u];
    var m6: u32 = src_nodes[src_base + 6u];
    var m7: u32 = src_nodes[src_base + 7u];
    var m8: u32 = src_nodes[src_base + 8u];
    var m9: u32 = src_nodes[src_base + 9u];
    var m10: u32 = src_nodes[src_base + 10u];
    var m11: u32 = src_nodes[src_base + 11u];
    var m12: u32 = src_nodes[src_base + 12u];
    var m13: u32 = src_nodes[src_base + 13u];
    var m14: u32 = src_nodes[src_base + 14u];
    var m15: u32 = src_nodes[src_base + 15u];

    var s0: u32 = IV0;
    var s1: u32 = IV1;
    var s2: u32 = IV2;
    var s3: u32 = IV3;
    var s4: u32 = IV4;
    var s5: u32 = IV5;
    var s6: u32 = IV6;
    var s7: u32 = IV7;
    var s8: u32 = IV0;
    var s9: u32 = IV1;
    var s10: u32 = IV2;
    var s11: u32 = IV3;
    var s12: u32 = 0u;
    var s13: u32 = 0u;
    var s14: u32 = 64u;
    var s15: u32 = select(FLAG_PARENT, FLAG_PARENT | FLAG_ROOT, cfg.is_root_level != 0u);

    for (var r_idx: u32 = 0u; r_idx < 7u; r_idx = r_idx + 1u) {
        let g0: vec4<u32> = blake3_g(s0, s4, s8, s12, m0, m1);
        s0 = g0.x; s4 = g0.y; s8 = g0.z; s12 = g0.w;
        let g1: vec4<u32> = blake3_g(s1, s5, s9, s13, m2, m3);
        s1 = g1.x; s5 = g1.y; s9 = g1.z; s13 = g1.w;
        let g2: vec4<u32> = blake3_g(s2, s6, s10, s14, m4, m5);
        s2 = g2.x; s6 = g2.y; s10 = g2.z; s14 = g2.w;
        let g3: vec4<u32> = blake3_g(s3, s7, s11, s15, m6, m7);
        s3 = g3.x; s7 = g3.y; s11 = g3.z; s15 = g3.w;

        let g4: vec4<u32> = blake3_g(s0, s5, s10, s15, m8, m9);
        s0 = g4.x; s5 = g4.y; s10 = g4.z; s15 = g4.w;
        let g5: vec4<u32> = blake3_g(s1, s6, s11, s12, m10, m11);
        s1 = g5.x; s6 = g5.y; s11 = g5.z; s12 = g5.w;
        let g6: vec4<u32> = blake3_g(s2, s7, s8, s13, m12, m13);
        s2 = g6.x; s7 = g6.y; s8 = g6.z; s13 = g6.w;
        let g7: vec4<u32> = blake3_g(s3, s4, s9, s14, m14, m15);
        s3 = g7.x; s4 = g7.y; s9 = g7.z; s14 = g7.w;

        if (r_idx < 6u) {
            let n0: u32 = m2;
            let n1: u32 = m6;
            let n2: u32 = m3;
            let n3: u32 = m10;
            let n4: u32 = m7;
            let n5: u32 = m0;
            let n6: u32 = m4;
            let n7: u32 = m13;
            let n8: u32 = m1;
            let n9: u32 = m11;
            let n10: u32 = m12;
            let n11: u32 = m5;
            let n12: u32 = m9;
            let n13: u32 = m14;
            let n14: u32 = m15;
            let n15: u32 = m8;
            m0 = n0; m1 = n1; m2 = n2; m3 = n3;
            m4 = n4; m5 = n5; m6 = n6; m7 = n7;
            m8 = n8; m9 = n9; m10 = n10; m11 = n11;
            m12 = n12; m13 = n13; m14 = n14; m15 = n15;
        }
    }

    let dst_base: u32 = pair_idx * 8u;
    dst_nodes[dst_base] = s0 ^ s8;
    dst_nodes[dst_base + 1u] = s1 ^ s9;
    dst_nodes[dst_base + 2u] = s2 ^ s10;
    dst_nodes[dst_base + 3u] = s3 ^ s11;
    dst_nodes[dst_base + 4u] = s4 ^ s12;
    dst_nodes[dst_base + 5u] = s5 ^ s13;
    dst_nodes[dst_base + 6u] = s6 ^ s14;
    dst_nodes[dst_base + 7u] = s7 ^ s15;

    if (pair_idx == 0u) {
        merkle_stats[0] = cfg.num_pairs;
        merkle_stats[1] = cfg.level_index;
        merkle_stats[2] = cfg.is_root_level;
        merkle_stats[3] = 8u;
    }
}
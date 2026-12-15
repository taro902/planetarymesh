struct MlaQ2Config {
    seq_len: u32,
    num_heads: u32,
    q_stride: u32,
    layer_id: u32,
    softmax_inv_temp: f32,
    kv_scale: f32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<uniform> cfg: MlaQ2Config;
@group(0) @binding(1) var<storage, read> q_rotated: array<f32>;
@group(0) @binding(2) var<storage, read> kv_packed_q2: array<u32>;
@group(0) @binding(3) var<storage, read> v_scales: array<f32>;

@group(1) @binding(0) var<storage, read_write> out_latent: array<f32>;
@group(1) @binding(1) var<storage, read_write> out_stats: array<u32>;

var<workgroup> wg_q: array<f32, 576>;
var<workgroup> wg_scores: array<f32, 64>;
var<workgroup> wg_weights: array<f32, 64>;
var<workgroup> wg_running_max: f32;
var<workgroup> wg_running_sum: f32;
var<workgroup> wg_rescale: f32;

const MLA_DIM: u32 = 576u;
const MLA_WORDS: u32 = 36u;
const TILE_TOKENS: u32 = 64u;

fn dequant_q2_lane(word: u32, lane: u32) -> f32 {
    let q: u32 = (word >> (lane * 2u)) & 3u;
    return f32(i32(q * 2u) - 3i);
}

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(local_invocation_id) local_id: vec3<u32>,
    @builtin(workgroup_id) group_id: vec3<u32>,
) {
    let head_idx: u32 = group_id.x;
    if (head_idx >= cfg.num_heads) {
        return;
    }
    let lid: u32 = local_id.x;
    let q_base: u32 = head_idx * MLA_DIM;

    var acc: array<f32, 9>;
    for (var s: u32 = 0u; s < 9u; s = s + 1u) {
        let d: u32 = lid + s * TILE_TOKENS;
        wg_q[d] = q_rotated[q_base + d];
        acc[s] = 0.0;
    }
    if (lid == 0u) {
        wg_running_max = -1.0e30;
        wg_running_sum = 0.0;
        wg_rescale = 1.0;
    }
    workgroupBarrier();

    var tile_start: u32 = 0u;
    loop {
        if (tile_start >= cfg.seq_len) {
            break;
        }
        let tok_idx: u32 = tile_start + lid;
        var score: f32 = -1.0e30;
        if (tok_idx < cfg.seq_len) {
            let kv_word_base: u32 = tok_idx * MLA_WORDS;
            var dot_acc: f32 = 0.0;
            for (var w: u32 = 0u; w < MLA_WORDS; w = w + 1u) {
                let packed: u32 = kv_packed_q2[kv_word_base + w];
                let d_base: u32 = w * 16u;
                for (var lane: u32 = 0u; lane < 16u; lane = lane + 1u) {
                    dot_acc = dot_acc + wg_q[d_base + lane] * dequant_q2_lane(packed, lane);
                }
            }
            score = dot_acc * cfg.kv_scale * cfg.softmax_inv_temp * 0.125;
        }
        wg_scores[lid] = score;
        workgroupBarrier();

        if (lid == 0u) {
            var tile_max: f32 = wg_running_max;
            for (var t: u32 = 0u; t < TILE_TOKENS; t = t + 1u) {
                if (tile_start + t < cfg.seq_len) {
                    tile_max = max(tile_max, wg_scores[t]);
                }
            }
            let rescale: f32 = exp(wg_running_max - tile_max);
            var tile_sum: f32 = 0.0;
            for (var t: u32 = 0u; t < TILE_TOKENS; t = t + 1u) {
                if (tile_start + t < cfg.seq_len) {
                    let wt: f32 = exp(wg_scores[t] - tile_max);
                    wg_weights[t] = wt;
                    tile_sum = tile_sum + wt;
                } else {
                    wg_weights[t] = 0.0;
                }
            }
            wg_rescale = rescale;
            wg_running_max = tile_max;
            wg_running_sum = wg_running_sum * rescale + tile_sum;
        }
        workgroupBarrier();

        let local_rescale: f32 = wg_rescale;
        for (var s: u32 = 0u; s < 9u; s = s + 1u) {
            let d: u32 = lid + s * TILE_TOKENS;
            let word_off: u32 = d >> 4u;
            let lane_off: u32 = d & 15u;
            var val_acc: f32 = acc[s] * local_rescale;
            for (var t: u32 = 0u; t < TILE_TOKENS; t = t + 1u) {
                let tok: u32 = tile_start + t;
                if (tok < cfg.seq_len) {
                    let packed: u32 = kv_packed_q2[tok * MLA_WORDS + word_off];
                    let v_deq: f32 = dequant_q2_lane(packed, lane_off) * v_scales[tok];
                    val_acc = val_acc + wg_weights[t] * v_deq;
                }
            }
            acc[s] = val_acc;
        }
        workgroupBarrier();
        tile_start = tile_start + TILE_TOKENS;
    }

    let inv_sum: f32 = select(0.0, 1.0 / wg_running_sum, wg_running_sum > 0.0);
    for (var s: u32 = 0u; s < 9u; s = s + 1u) {
        let d: u32 = lid + s * TILE_TOKENS;
        out_latent[q_base + d] = acc[s] * inv_sum;
    }
    if (lid == 0u && head_idx == 0u) {
        out_stats[0] = cfg.seq_len;
        out_stats[1] = MLA_WORDS * 4u;
        out_stats[2] = cfg.layer_id;
        out_stats[3] = 256u;
    }
}
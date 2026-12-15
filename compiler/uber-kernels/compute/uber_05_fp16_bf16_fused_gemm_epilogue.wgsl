struct FusedGemmParams {
  m: u32,
  n: u32,
  k: u32,
  stride_a_u32: u32,
  stride_b_u32: u32,
  stride_c: u32,
  is_bf16: u32,
  epilogue_kind: u32,
};

@group(0) @binding(0) var<uniform> params: FusedGemmParams;
@group(0) @binding(1) var<storage, read> lhs_packed: array<u32>;
@group(0) @binding(2) var<storage, read> rhs_packed: array<u32>;
@group(0) @binding(3) var<storage, read> bias_buf: array<f32>;
@group(0) @binding(4) var<storage, read_write> out_buf: array<f32>;

var<workgroup> smem_a: array<vec4<f32>, 128u>;
var<workgroup> smem_b: array<vec4<f32>, 128u>;

fn unpack_pair(word: u32, is_bf16: u32) -> vec2<f32> {
  if (is_bf16 != 0u) {
    let lo = bitcast<f32>((word & 0xFFFFu) << 16u);
    let hi = bitcast<f32>(word & 0xFFFF0000u);
    return vec2<f32>(lo, hi);
  }
  return unpack2x16float(word);
}

fn swizzle_tk16_v4(row: u32, col_v4: u32) -> u32 {
  return col_v4 ^ ((row >> 1u) & 3u);
}

fn apply_epilogue(x: f32, kind: u32) -> f32 {
  if (kind == 1u) {
    return max(x, 0.0);
  }
  if (kind == 2u) {
    let x3 = x * x * x;
    let t = tanh(0.79788456 * (x + 0.044715 * x3));
    return 0.5 * x * (1.0 + t);
  }
  if (kind == 3u) {
    return x / (1.0 + exp(-clamp(x, -18.0, 18.0)));
  }
  if (kind == 4u) {
    return tanh(clamp(x, -10.0, 10.0));
  }
  return x;
}

@compute @workgroup_size(16u, 16u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let row_base = wgid.y * 32u + lid.y * 2u;
  let col_base = wgid.x * 32u + lid.x * 2u;
  let flat_lid = lid.y * 16u + lid.x;
  let k_blocks = (params.k + 15u) / 16u;

  var acc00: f32 = 0.0;
  var acc01: f32 = 0.0;
  var acc10: f32 = 0.0;
  var acc11: f32 = 0.0;

  for (var kb: u32 = 0u; kb < k_blocks; kb = kb + 1u) {
    let k_start = kb * 16u;
    if (flat_lid < 128u) {
      let a_row = flat_lid / 4u;
      let a_col_v4 = flat_lid & 3u;
      let g_row = wgid.y * 32u + a_row;
      let g_k_pair = (k_start + a_col_v4 * 4u) >> 1u;
      var v = vec4<f32>(0.0);
      if (g_row < params.m && g_k_pair + 1u < params.stride_a_u32) {
        let p0 = unpack_pair(lhs_packed[g_row * params.stride_a_u32 + g_k_pair], params.is_bf16);
        let p1 = unpack_pair(lhs_packed[g_row * params.stride_a_u32 + g_k_pair + 1u], params.is_bf16);
        v = vec4<f32>(p0.x, p0.y, p1.x, p1.y);
      }
      let swiz = swizzle_tk16_v4(a_row, a_col_v4);
      smem_a[a_row * 4u + swiz] = v;
    } else {
      let b_idx = flat_lid - 128u;
      let b_row = b_idx / 8u;
      let b_col_v4 = b_idx & 7u;
      let g_k = k_start + b_row;
      let g_n_pair = (wgid.x * 32u + b_col_v4 * 4u) >> 1u;
      var v = vec4<f32>(0.0);
      if (g_k < params.k && g_n_pair + 1u < params.stride_b_u32) {
        let p0 = unpack_pair(rhs_packed[g_k * params.stride_b_u32 + g_n_pair], params.is_bf16);
        let p1 = unpack_pair(rhs_packed[g_k * params.stride_b_u32 + g_n_pair + 1u], params.is_bf16);
        v = vec4<f32>(p0.x, p0.y, p1.x, p1.y);
      }
      smem_b[b_row * 8u + b_col_v4] = v;
    }

    workgroupBarrier();

    for (var kk: u32 = 0u; kk < 16u; kk = kk + 1u) {
      let a_col_v4 = kk >> 2u;
      let a_lane = kk & 3u;
      let s0 = swizzle_tk16_v4(lid.y * 2u, a_col_v4);
      let s1 = swizzle_tk16_v4(lid.y * 2u + 1u, a_col_v4);
      let a0 = smem_a[(lid.y * 2u) * 4u + s0][a_lane];
      let a1 = smem_a[(lid.y * 2u + 1u) * 4u + s1][a_lane];

      let b_col_v4 = (lid.x * 2u) >> 2u;
      let b_lane = (lid.x * 2u) & 3u;
      let vb = smem_b[kk * 8u + b_col_v4];
      acc00 = fma(a0, vb[b_lane], acc00);
      acc01 = fma(a0, vb[b_lane + 1u], acc01);
      acc10 = fma(a1, vb[b_lane], acc10);
      acc11 = fma(a1, vb[b_lane + 1u], acc11);
    }

    workgroupBarrier();
  }

  let b0 = select(0.0, bias_buf[col_base], col_base < params.n);
  let b1 = select(0.0, bias_buf[col_base + 1u], col_base + 1u < params.n);

  if (row_base < params.m && col_base < params.n) {
    out_buf[row_base * params.stride_c + col_base] = apply_epilogue(acc00 + b0, params.epilogue_kind);
  }
  if (row_base < params.m && col_base + 1u < params.n) {
    out_buf[row_base * params.stride_c + col_base + 1u] = apply_epilogue(acc01 + b1, params.epilogue_kind);
  }
  if (row_base + 1u < params.m && col_base < params.n) {
    out_buf[(row_base + 1u) * params.stride_c + col_base] = apply_epilogue(acc10 + b0, params.epilogue_kind);
  }
  if (row_base + 1u < params.m && col_base + 1u < params.n) {
    out_buf[(row_base + 1u) * params.stride_c + col_base + 1u] = apply_epilogue(acc11 + b1, params.epilogue_kind);
  }
}
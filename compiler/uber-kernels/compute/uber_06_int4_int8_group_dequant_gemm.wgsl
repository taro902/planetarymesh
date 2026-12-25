struct QuantGemmParams {
  m: u32,
  n: u32,
  k: u32,
  group_size: u32,
  is_int4: u32,
  is_asymmetric: u32,
  stride_a: u32,
  stride_c: u32,
};

@group(0) @binding(0) var<uniform> params: QuantGemmParams;
@group(0) @binding(1) var<storage, read> act_lhs: array<f32>;
@group(0) @binding(2) var<storage, read> qweights: array<u32>;
@group(0) @binding(3) var<storage, read> group_headers: array<u32>;
@group(0) @binding(4) var<storage, read_write> out_buf: array<f32>;

fn dequant_weight(col: u32, k_idx: u32) -> f32 {
  let groups_per_col = (params.k + params.group_size - 1u) / params.group_size;
  let g_idx = k_idx / params.group_size;
  let hdr_word = group_headers[col * groups_per_col + g_idx];
  let scale_zp = unpack2x16float(hdr_word);
  let scale = scale_zp.x;
  let zp = scale_zp.y;

  if (params.is_int4 != 0u) {
    let words_per_col = (params.k + 7u) / 8u;
    let word = qweights[col * words_per_col + (k_idx >> 3u)];
    let nib = (word >> ((k_idx & 7u) * 4u)) & 0xFu;
    if (params.is_asymmetric != 0u) {
      return zp + f32(nib) * scale;
    }
    return f32(i32(nib) - 8i) * scale;
  }

  let words_per_col = (params.k + 3u) / 4u;
  let word = qweights[col * words_per_col + (k_idx >> 2u)];
  let shift = (k_idx & 3u) * 8u;
  let signed_byte = (bitcast<i32>(word << (24u - shift))) >> 24u;
  return f32(signed_byte) * scale;
}

@compute @workgroup_size(16u, 16u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let row = gid.y;
  let col = gid.x;
  if (row >= params.m || col >= params.n || params.group_size == 0u) {
    return;
  }
  var acc: f32 = 0.0;
  let a_base = row * params.stride_a;
  for (var kk: u32 = 0u; kk < params.k; kk = kk + 1u) {
    let a_val = act_lhs[a_base + kk];
    let w_val = dequant_weight(col, kk);
    acc = fma(a_val, w_val, acc);
  }
  let bits = bitcast<u32>(acc);
  out_buf[row * params.stride_c + col] = select(acc, 0.0, ((bits >> 23u) & 0xFFu) == 0u);
}
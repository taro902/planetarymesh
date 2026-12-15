struct RnsGemmParams {
  m: u32,
  n: u32,
  k: u32,
  k_offset: u32,
  stride_a: u32,
  stride_b: u32,
  stride_c: u32,
  prime_index: u32,
};

@group(0) @binding(0) var<uniform> params: RnsGemmParams;
@group(0) @binding(1) var<storage, read> lhs_centered: array<f32>;
@group(0) @binding(2) var<storage, read> rhs_centered: array<f32>;
@group(0) @binding(3) var<storage, read_write> out_residues: array<u32>;

var<private> RNS_PRIMES: array<u32, 8u> = array<u32, 8u>(251u, 241u, 239u, 233u, 229u, 227u, 223u, 211u);

var<workgroup> tile_a: array<vec4<f32>, 128u>;
var<workgroup> tile_b: array<vec4<f32>, 128u>;

fn swizzle_tk16_v4(row: u32, col_v4: u32) -> u32 {
  return col_v4 ^ ((row >> 1u) & 3u);
}

fn mod_signed_prime(val: i32, prime: u32) -> u32 {
  let pi = i32(prime);
  var r = val % pi;
  if (r < 0i) {
    r = r + pi;
  }
  return u32(r);
}

@compute @workgroup_size(16u, 16u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let row_base = wgid.y * 32u + lid.y * 2u;
  let col_base = wgid.x * 32u + lid.x * 2u;
  let p = RNS_PRIMES[params.prime_index & 7u];

  var res00: u32 = 0u;
  var res01: u32 = 0u;
  var res10: u32 = 0u;
  var res11: u32 = 0u;

  var acc00: f32 = 0.0;
  var acc01: f32 = 0.0;
  var acc10: f32 = 0.0;
  var acc11: f32 = 0.0;

  let total_k = min(params.k, 8192u);
  let k_blocks = (total_k + 15u) / 16u;
  let flat_lid = lid.y * 16u + lid.x;

  for (var kb: u32 = 0u; kb < k_blocks; kb = kb + 1u) {
    let k_start = params.k_offset + kb * 16u;

    if (flat_lid < 128u) {
      let a_row = flat_lid / 4u;
      let a_col_v4 = flat_lid & 3u;
      let g_row = wgid.y * 32u + a_row;
      let g_col = k_start + a_col_v4 * 4u;
      var v = vec4<f32>(0.0);
      if (g_row < params.m) {
        let base_a = g_row * params.stride_a;
        if (g_col + 0u < params.k_offset + total_k) { v.x = lhs_centered[base_a + g_col + 0u]; }
        if (g_col + 1u < params.k_offset + total_k) { v.y = lhs_centered[base_a + g_col + 1u]; }
        if (g_col + 2u < params.k_offset + total_k) { v.z = lhs_centered[base_a + g_col + 2u]; }
        if (g_col + 3u < params.k_offset + total_k) { v.w = lhs_centered[base_a + g_col + 3u]; }
      }
      let swiz = swizzle_tk16_v4(a_row, a_col_v4);
      tile_a[a_row * 4u + swiz] = v;
    } else {
      let b_idx = flat_lid - 128u;
      let b_row = b_idx / 8u;
      let b_col_v4 = b_idx & 7u;
      let g_k = k_start + b_row;
      let g_n = wgid.x * 32u + b_col_v4 * 4u;
      var v = vec4<f32>(0.0);
      if (g_k < params.k_offset + total_k) {
        let base_b = g_k * params.stride_b;
        if (g_n + 0u < params.n) { v.x = rhs_centered[base_b + g_n + 0u]; }
        if (g_n + 1u < params.n) { v.y = rhs_centered[base_b + g_n + 1u]; }
        if (g_n + 2u < params.n) { v.z = rhs_centered[base_b + g_n + 2u]; }
        if (g_n + 3u < params.n) { v.w = rhs_centered[base_b + g_n + 3u]; }
      }
      tile_b[b_row * 8u + b_col_v4] = v;
    }

    workgroupBarrier();

    for (var kk: u32 = 0u; kk < 16u; kk = kk + 1u) {
      let a_col_v4 = kk >> 2u;
      let a_lane = kk & 3u;
      let s0 = swizzle_tk16_v4(lid.y * 2u, a_col_v4);
      let s1 = swizzle_tk16_v4(lid.y * 2u + 1u, a_col_v4);
      let va0 = tile_a[(lid.y * 2u) * 4u + s0];
      let va1 = tile_a[(lid.y * 2u + 1u) * 4u + s1];
      let a0 = va0[a_lane];
      let a1 = va1[a_lane];

      let b_col_v4 = (lid.x * 2u) >> 2u;
      let b_lane = (lid.x * 2u) & 3u;
      let vb = tile_b[kk * 8u + b_col_v4];
      let b0 = vb[b_lane];
      let b1 = vb[b_lane + 1u];

      acc00 = acc00 + a0 * b0;
      acc01 = acc01 + a0 * b1;
      acc10 = acc10 + a1 * b0;
      acc11 = acc11 + a1 * b1;
    }

    workgroupBarrier();

    if (((kb + 1u) & 63u) == 0u || (kb + 1u) == k_blocks) {
      res00 = (res00 + mod_signed_prime(i32(acc00), p)) % p;
      res01 = (res01 + mod_signed_prime(i32(acc01), p)) % p;
      res10 = (res10 + mod_signed_prime(i32(acc10), p)) % p;
      res11 = (res11 + mod_signed_prime(i32(acc11), p)) % p;
      acc00 = 0.0;
      acc01 = 0.0;
      acc10 = 0.0;
      acc11 = 0.0;
    }
  }

  let plane_stride = params.m * params.stride_c;
  let p_base = (params.prime_index & 7u) * plane_stride;
  if (row_base < params.m && col_base < params.n) {
    out_residues[p_base + row_base * params.stride_c + col_base] = res00;
  }
  if (row_base < params.m && col_base + 1u < params.n) {
    out_residues[p_base + row_base * params.stride_c + col_base + 1u] = res01;
  }
  if (row_base + 1u < params.m && col_base < params.n) {
    out_residues[p_base + (row_base + 1u) * params.stride_c + col_base] = res10;
  }
  if (row_base + 1u < params.m && col_base + 1u < params.n) {
    out_residues[p_base + (row_base + 1u) * params.stride_c + col_base + 1u] = res11;
  }
}
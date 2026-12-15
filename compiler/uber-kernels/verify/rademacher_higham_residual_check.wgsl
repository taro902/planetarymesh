struct HighamParams {
  m: u32,
  n: u32,
  k: u32,
  c_safe: f32,
  unit_roundoff: f32,
  seed0: u32,
  seed1: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: HighamParams;
@group(0) @binding(1) var<storage, read> mat_a: array<f32>;
@group(0) @binding(2) var<storage, read> mat_b: array<f32>;
@group(0) @binding(3) var<storage, read> mat_c: array<f32>;
@group(0) @binding(4) var<storage, read_write> out_violation_count: atomic<u32>;
@group(0) @binding(5) var<storage, read_write> out_max_ratio: array<f32>;

fn rademacher_sign(index: u32, seed0: u32, seed1: u32) -> f32 {
  var x = (index ^ seed0) * 0x27D4EB2Du;
  x = (x ^ (x >> 15u) ^ seed1) * 0x165667B1u;
  x = x ^ (x >> 16u);
  return select(-1.0, 1.0, (x & 1u) == 0u);
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let row = gid.x;
  if (row >= params.m) {
    return;
  }

  var c_proj: f32 = 0.0;
  for (var col: u32 = 0u; col < params.n; col = col + 1u) {
    let r = rademacher_sign(col, params.seed0, params.seed1);
    c_proj = fma(mat_c[row * params.n + col], r, c_proj);
  }

  var ab_proj: f32 = 0.0;
  var abs_bound_sum: f32 = 0.0;
  for (var kk: u32 = 0u; kk < params.k; kk = kk + 1u) {
    var br: f32 = 0.0;
    var abs_br: f32 = 0.0;
    for (var col: u32 = 0u; col < params.n; col = col + 1u) {
      let b_val = mat_b[kk * params.n + col];
      let r = rademacher_sign(col, params.seed0, params.seed1);
      br = fma(b_val, r, br);
      abs_br = abs_br + abs(b_val);
    }
    let a_val = mat_a[row * params.k + kk];
    ab_proj = fma(a_val, br, ab_proj);
    abs_bound_sum = abs_bound_sum + abs(a_val) * abs_br;
  }

  let residual = abs(ab_proj - c_proj);
  let gamma_k = params.c_safe * sqrt(f32(params.k)) * params.unit_roundoff;
  let bound = max(gamma_k * abs_bound_sum, 1e-6);
  let ratio = residual / bound;
  out_max_ratio[row] = ratio;
  if (residual > bound) {
    atomicAdd(&out_violation_count, 1u);
  }
}
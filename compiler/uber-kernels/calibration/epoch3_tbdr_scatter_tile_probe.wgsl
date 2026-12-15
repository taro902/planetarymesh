struct TbdrProbeParams {
  grid_dim: u32,
  scatter_mode: u32,
  iterations: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: TbdrProbeParams;
@group(0) @binding(1) var<storage, read> in_tile: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> out_tile: array<vec4<f32>>;

@compute @workgroup_size(16u, 16u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let n = params.grid_dim;
  if (n == 0u) {
    return;
  }
  let mask = n - 1u;
  let x = gid.x & mask;
  let y = gid.y & mask;
  let linear_idx = y * n + x;
  var acc = vec4<f32>(0.0, 0.0, 0.0, 0.0);

  for (var it: u32 = 0u; it < params.iterations; it = it + 1u) {
    var dst_x = x;
    var dst_y = y;
    if (params.scatter_mode != 0u) {
      dst_x = ((x * 73u) ^ (y * 37u) ^ (it * 19u)) & mask;
      dst_y = ((y * 97u) ^ (x * 53u) ^ (it * 29u)) & mask;
    }
    let idx = dst_y * n + dst_x;
    let v = in_tile[idx];
    acc = fma(v, vec4<f32>(0.99609375), acc);
    out_tile[idx] = acc;
  }
  out_tile[linear_idx] = acc;
}
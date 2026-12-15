struct DivergenceParams {
  branch_stride: u32,
  inner_loops: u32,
  thread_count: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: DivergenceParams;
@group(0) @binding(1) var<storage, read_write> out_buf: array<f32>;

@compute @workgroup_size(128u, 1u, 1u)
fn main(
  @builtin(global_invocation_id) gid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let tid = gid.x;
  let lane_group = (lid.x / max(params.branch_stride, 1u)) & 1u;
  var acc: f32 = f32(lid.x) * 0.0078125 + 1.0;

  if (lane_group == 0u) {
    for (var i: u32 = 0u; i < params.inner_loops; i = i + 1u) {
      acc = fma(acc, 0.99993896, 0.00012207);
      acc = fma(acc, 1.00006104, -0.00006104);
    }
  } else {
    for (var i: u32 = 0u; i < params.inner_loops; i = i + 1u) {
      acc = fma(acc, 1.00003052, 0.00009155);
      acc = fma(acc, 0.99996948, -0.00003052);
    }
  }

  if (tid < params.thread_count) {
    out_buf[tid] = acc;
  }
}
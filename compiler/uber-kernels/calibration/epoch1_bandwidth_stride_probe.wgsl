struct BandwidthParams {
  element_count: u32,
  stride_vec4: u32,
  iterations: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: BandwidthParams;
@group(0) @binding(1) var<storage, read> src_buf: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> dst_buf: array<vec4<f32>>;

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let tid = gid.x;
  let total_vec4 = params.element_count / 4u;
  if (total_vec4 == 0u) {
    return;
  }
  let mask = total_vec4 - 1u;
  var acc = vec4<f32>(0.0, 0.0, 0.0, 0.0);
  var idx = (tid * params.stride_vec4) & mask;
  for (var it: u32 = 0u; it < params.iterations; it = it + 1u) {
    let v0 = src_buf[idx];
    let idx1 = (idx + params.stride_vec4) & mask;
    let v1 = src_buf[idx1];
    let idx2 = (idx1 + params.stride_vec4) & mask;
    let v2 = src_buf[idx2];
    let idx3 = (idx2 + params.stride_vec4) & mask;
    let v3 = src_buf[idx3];
    acc = acc + (v0 + v1) + (v2 + v3);
    idx = (idx3 + params.stride_vec4) & mask;
  }
  if (tid < total_vec4) {
    dst_buf[tid] = acc;
  }
}
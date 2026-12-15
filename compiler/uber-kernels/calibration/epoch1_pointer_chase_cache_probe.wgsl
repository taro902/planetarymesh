struct CacheProbeParams {
  working_set_words: u32,
  chase_steps: u32,
  stride_words: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: CacheProbeParams;
@group(0) @binding(1) var<storage, read> chain_buf: array<u32>;
@group(0) @binding(2) var<storage, read_write> sink_buf: array<u32>;

@compute @workgroup_size(64u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let tid = gid.x;
  if (params.working_set_words == 0u) {
    return;
  }
  let mask = params.working_set_words - 1u;
  var cur = (tid * params.stride_words) & mask;
  var acc: u32 = 0u;
  for (var step: u32 = 0u; step < params.chase_steps; step = step + 1u) {
    cur = chain_buf[cur] & mask;
    acc = acc ^ cur;
    cur = chain_buf[cur] & mask;
    acc = acc + cur;
    cur = chain_buf[cur] & mask;
    acc = acc ^ cur;
    cur = chain_buf[cur] & mask;
    acc = acc + cur;
  }
  sink_buf[tid] = acc ^ cur;
}
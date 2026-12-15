struct TopKParams {
  dim: u32,
  max_emit: u32,
  abs_threshold: f32,
  inv_quant_scale: f32,
};

@group(0) @binding(0) var<uniform> params: TopKParams;
@group(0) @binding(1) var<storage, read> grad_buf: array<f32>;
@group(0) @binding(2) var<storage, read_write> predictor_h: array<f32>;
@group(0) @binding(3) var<storage, read_write> out_indices: array<u32>;
@group(0) @binding(4) var<storage, read_write> out_qvalues: array<i32>;
@group(0) @binding(5) var<storage, read_write> emit_counter: atomic<u32>;

fn ftz_canonical(x: f32) -> f32 {
  let bits = bitcast<u32>(x);
  if (((bits >> 23u) & 0xFFu) == 0u) {
    return 0.0;
  }
  return x;
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.dim) {
    return;
  }

  let g = ftz_canonical(grad_buf[idx]);
  let h = ftz_canonical(predictor_h[idx]);
  let diff = ftz_canonical(g - h);
  let mag = abs(diff);

  if (mag >= params.abs_threshold) {
    let slot = atomicAdd(&emit_counter, 1u);
    if (slot < params.max_emit) {
      let scaled = diff * params.inv_quant_scale;
      let q_clamped = clamp(i32(round(scaled)), -127i, 127i);
      let dequant = f32(q_clamped) / max(params.inv_quant_scale, 1e-12);
      out_indices[slot] = idx;
      out_qvalues[slot] = q_clamped;
      predictor_h[idx] = ftz_canonical(h + dequant);
    }
  }
}
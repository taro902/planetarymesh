struct AdamW8Params {
  param_count: u32,
  block_size: u32,
  lr: f32,
  beta1: f32,
  beta2: f32,
  eps: f32,
  weight_decay: f32,
  bias_corr1_inv: f32,
  bias_corr2_sqrt_inv: f32,
  _pad0: u32,
  _pad1: u32,
  _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: AdamW8Params;
@group(0) @binding(1) var<storage, read_write> weights: array<f32>;
@group(0) @binding(2) var<storage, read> grads: array<f32>;
@group(0) @binding(3) var<storage, read_write> m_q8: array<i32>;
@group(0) @binding(4) var<storage, read_write> v_q8: array<u32>;
@group(0) @binding(5) var<storage, read_write> m_scales: array<f32>;
@group(0) @binding(6) var<storage, read_write> v_scales: array<f32>;

var<workgroup> smem_m_abs: array<f32, 256u>;
var<workgroup> smem_v_abs: array<f32, 256u>;

fn ftz_canonical(x: f32) -> f32 {
  let bits = bitcast<u32>(x);
  if (((bits >> 23u) & 0xFFu) == 0u) {
    return 0.0;
  }
  return x;
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let block_idx = wgid.x;
  let lx = lid.x;
  let idx = block_idx * 256u + lx;
  let in_bounds = idx < params.param_count;

  var m_next: f32 = 0.0;
  var v_next: f32 = 0.0;

  if (in_bounds) {
    let w = ftz_canonical(weights[idx]);
    let g = ftz_canonical(grads[idx]);
    let m_prev = f32(m_q8[idx]) * (m_scales[block_idx] / 127.0);
    let v_prev = f32(v_q8[idx]) * (v_scales[block_idx] / 255.0);

    m_next = ftz_canonical(params.beta1 * m_prev + (1.0 - params.beta1) * g);
    v_next = ftz_canonical(params.beta2 * v_prev + (1.0 - params.beta2) * g * g);

    let m_hat = m_next * params.bias_corr1_inv;
    let v_hat_sqrt = sqrt(max(v_next, 0.0)) * params.bias_corr2_sqrt_inv;
    let w_decayed = w * (1.0 - params.lr * params.weight_decay);
    weights[idx] = ftz_canonical(w_decayed - params.lr * (m_hat / (v_hat_sqrt + params.eps)));
  }

  smem_m_abs[lx] = abs(m_next);
  smem_v_abs[lx] = v_next;
  workgroupBarrier();

  var s: u32 = 128u;
  while (s > 0u) {
    if (lx < s) {
      smem_m_abs[lx] = max(smem_m_abs[lx], smem_m_abs[lx + s]);
      smem_v_abs[lx] = max(smem_v_abs[lx], smem_v_abs[lx + s]);
    }
    workgroupBarrier();
    s = s >> 1u;
  }

  let new_m_scale = max(smem_m_abs[0], 1e-12);
  let new_v_scale = max(smem_v_abs[0], 1e-12);
  if (lx == 0u) {
    m_scales[block_idx] = new_m_scale;
    v_scales[block_idx] = new_v_scale;
  }

  if (in_bounds) {
    m_q8[idx] = clamp(i32(round((m_next / new_m_scale) * 127.0)), -127i, 127i);
    v_q8[idx] = u32(clamp(i32(round((v_next / new_v_scale) * 255.0)), 0i, 255i));
  }
}
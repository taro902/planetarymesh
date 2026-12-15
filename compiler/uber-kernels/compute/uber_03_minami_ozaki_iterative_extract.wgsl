struct OzakiExtractParams {
  rows: u32,
  cols: u32,
  stride: u32,
  slice_count: u32,
};

@group(0) @binding(0) var<uniform> params: OzakiExtractParams;
@group(0) @binding(1) var<storage, read> input_mat: array<f32>;
@group(0) @binding(2) var<storage, read_write> out_slices: array<i32>;
@group(0) @binding(3) var<storage, read_write> out_delta_exps: array<i32>;

var<workgroup> row_max_exp: array<i32, 256u>;

fn ftz_canonical(x: f32) -> f32 {
  let bits = bitcast<u32>(x);
  if (((bits >> 23u) & 0xFFu) == 0u) {
    return 0.0;
  }
  return x;
}

fn extract_digit_exact(x: f32, anchor_exp: i32) -> i32 {
  let bits = bitcast<u32>(ftz_canonical(x));
  let exp_bits = (bits >> 23u) & 0xFFu;
  if (exp_bits == 0u || exp_bits == 0xFFu) {
    return 0i;
  }
  let neg = (bits & 0x80000000u) != 0u;
  let e_x = i32(exp_bits) - 127i;
  let delta_exp = anchor_exp - 6i;
  if (e_x < delta_exp) {
    return 0i;
  }
  let m = (1u << 23u) | (bits & 0x007FFFFFu);
  let shift = e_x - anchor_exp - 17i;
  var q_mag: u32 = 127u;
  if (shift < 0i) {
    let rshift = u32(-shift);
    if (rshift >= 32u) {
      q_mag = 0u;
    } else {
      q_mag = min(m >> rshift, 127u);
    }
  }
  return select(i32(q_mag), -i32(q_mag), neg);
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let row = wgid.x;
  let lx = lid.x;
  let row_valid = row < params.rows;
  let slices = min(params.slice_count, 4u);
  let plane_stride = params.rows * params.stride;

  var local_max: i32 = -126i;
  if (row_valid) {
    for (var c: u32 = lx; c < params.cols; c = c + 256u) {
      let bits = bitcast<u32>(ftz_canonical(input_mat[row * params.stride + c]));
      let exp_bits = (bits >> 23u) & 0xFFu;
      if (exp_bits > 0u && exp_bits < 0xFFu) {
        local_max = max(local_max, i32(exp_bits) - 127i);
      }
    }
  }
  row_max_exp[lx] = local_max;
  workgroupBarrier();

  var stride_r: u32 = 128u;
  while (stride_r > 0u) {
    if (lx < stride_r) {
      row_max_exp[lx] = max(row_max_exp[lx], row_max_exp[lx + stride_r]);
    }
    workgroupBarrier();
    stride_r = stride_r >> 1u;
  }

  let base_anchor = max(row_max_exp[0], -120i);
  if (row_valid && lx == 0u) {
    for (var s: u32 = 0u; s < slices; s = s + 1u) {
      out_delta_exps[row * slices + s] = max(base_anchor - 7i * i32(s), -120i) - 6i;
    }
  }
  workgroupBarrier();

  if (row_valid) {
    for (var c: u32 = lx; c < params.cols; c = c + 256u) {
      var rem = ftz_canonical(input_mat[row * params.stride + c]);
      for (var s: u32 = 0u; s < slices; s = s + 1u) {
        let anchor_s = max(base_anchor - 7i * i32(s), -120i);
        let q = extract_digit_exact(rem, anchor_s);
        out_slices[s * plane_stride + row * params.stride + c] = q;
        let term = f32(q) * ldexp(1.0, anchor_s - 6i);
        rem = ftz_canonical(rem - term);
      }
    }
  }
}
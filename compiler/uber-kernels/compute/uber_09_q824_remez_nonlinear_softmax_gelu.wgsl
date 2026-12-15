struct NonlinearParams {
  rows: u32,
  cols: u32,
  mode: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: NonlinearParams;
@group(0) @binding(1) var<storage, read> in_buf: array<f32>;
@group(0) @binding(2) var<storage, read_write> out_buf: array<f32>;

var<workgroup> smem_reduce: array<f32, 256u>;

const Q824_ONE: i32 = 16777216i;
const LOG2_E_Q24: i32 = 24204406i;
const SQRT_2_OVER_PI_Q24: i32 = 13386282i;
const GELU_C_Q24: i32 = 750193i;

fn mul32_u64(a: u32, b: u32) -> vec2<u32> {
  let a0 = a & 0xFFFFu;
  let a1 = a >> 16u;
  let b0 = b & 0xFFFFu;
  let b1 = b >> 16u;
  let p00 = a0 * b0;
  let p01 = a0 * b1;
  let p10 = a1 * b0;
  let p11 = a1 * b1;
  let mid1 = (p00 >> 16u) + (p01 & 0xFFFFu) + (p10 & 0xFFFFu);
  let lo = (p00 & 0xFFFFu) | ((mid1 & 0xFFFFu) << 16u);
  let hi = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid1 >> 16u);
  return vec2<u32>(lo, hi);
}

fn mul_q824(a: i32, b: i32) -> i32 {
  let neg = (a < 0i) != (b < 0i);
  let ua = select(u32(a), u32(-a), a < 0i);
  let ub = select(u32(b), u32(-b), b < 0i);
  let p = mul32_u64(ua, ub);
  let lo = p.x + 8388608u;
  let c = select(0u, 1u, lo < p.x);
  let hi = p.y + c;
  let q = (lo >> 24u) | (hi << 8u);
  return select(i32(q), -i32(q), neg);
}

fn exp2_frac_q824(f_in: i32) -> i32 {
  let f = clamp(f_in, 0i, Q824_ONE);
  var acc: i32 = 31817i;
  acc = mul_q824(acc, f) + 150036i;
  acc = mul_q824(acc, f) + 937280i;
  acc = mul_q824(acc, f) + 4028876i;
  acc = mul_q824(acc, f) + 11629207i;
  return mul_q824(acc, f) + 16777214i;
}

fn exp_neg_q824(ax_q24: i32) -> i32 {
  if (ax_q24 <= 0i) {
    return Q824_ONE;
  }
  let t = mul_q824(-ax_q24, LOG2_E_Q24);
  let k = t >> 24u;
  let f = t - (k << 24u);
  let p = exp2_frac_q824(f);
  let rshift = -k;
  if (rshift >= 31i) {
    return 0i;
  }
  if (rshift <= 0i) {
    return p;
  }
  return p >> u32(rshift);
}

fn exp_f32_q824(x: f32) -> f32 {
  if (x <= -87.0) {
    return 0.0;
  }
  if (x >= 88.0) {
    return bitcast<f32>(0x7F800000u);
  }
  let x_q24 = i32(clamp(x, -64.0, 64.0) * 16777216.0);
  let t = mul_q824(x_q24, LOG2_E_Q24);
  let k = t >> 24u;
  let f = t - (k << 24u);
  let p = exp2_frac_q824(f);
  return ldexp(f32(p), k - 24i);
}

fn tanh_q824(x_q24: i32) -> i32 {
  let neg = x_q24 < 0i;
  let ax = select(x_q24, -x_q24, neg);
  var res = Q824_ONE;
  if (ax < 10i * Q824_ONE) {
    let e2 = exp_neg_q824(ax << 1u);
    let num = f32(Q824_ONE - e2);
    let den = f32(Q824_ONE + e2);
    res = i32((num / den) * 16777216.0);
  }
  return select(res, -res, neg);
}

fn gelu_f32_q824(x: f32) -> f32 {
  if (x <= -10.0) {
    return 0.0;
  }
  if (x >= 10.0) {
    return x;
  }
  let xq = i32(x * 16777216.0);
  let x2 = mul_q824(xq, xq);
  let x3 = mul_q824(x2, xq);
  let inner = mul_q824(SQRT_2_OVER_PI_Q24, xq + mul_q824(GELU_C_Q24, x3));
  let th = tanh_q824(inner);
  let out_q = mul_q824(xq >> 1u, Q824_ONE + th);
  return f32(out_q) * 5.960464477539063e-8;
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let row = wgid.x;
  let lx = lid.x;
  let row_valid = row < params.rows;

  if (params.mode == 0u) {
    var local_max: f32 = -3.4028234e38;
    if (row_valid) {
      for (var c: u32 = lx; c < params.cols; c = c + 256u) {
        local_max = max(local_max, in_buf[row * params.cols + c]);
      }
    }
    smem_reduce[lx] = local_max;
    workgroupBarrier();

    var s: u32 = 128u;
    while (s > 0u) {
      if (lx < s) {
        smem_reduce[lx] = max(smem_reduce[lx], smem_reduce[lx + s]);
      }
      workgroupBarrier();
      s = s >> 1u;
    }
    let row_max = smem_reduce[0];

    var local_sum: f32 = 0.0;
    if (row_valid) {
      for (var c: u32 = lx; c < params.cols; c = c + 256u) {
        let e = exp_f32_q824(in_buf[row * params.cols + c] - row_max);
        out_buf[row * params.cols + c] = e;
        local_sum = local_sum + e;
      }
    }
    smem_reduce[lx] = local_sum;
    workgroupBarrier();

    s = 128u;
    while (s > 0u) {
      if (lx < s) {
        smem_reduce[lx] = smem_reduce[lx] + smem_reduce[lx + s];
      }
      workgroupBarrier();
      s = s >> 1u;
    }
    let inv_sum = select(0.0, 1.0 / smem_reduce[0], smem_reduce[0] > 0.0);
    if (row_valid) {
      for (var c: u32 = lx; c < params.cols; c = c + 256u) {
        out_buf[row * params.cols + c] = out_buf[row * params.cols + c] * inv_sum;
      }
    }
    return;
  }

  if (row_valid) {
    for (var c: u32 = lx; c < params.cols; c = c + 256u) {
      let x = in_buf[row * params.cols + c];
      if (params.mode == 1u) {
        out_buf[row * params.cols + c] = gelu_f32_q824(x);
      } else if (params.mode == 2u) {
        let xq = i32(clamp(x, -10.0, 10.0) * 16777216.0);
        out_buf[row * params.cols + c] = f32(tanh_q824(xq)) * 5.960464477539063e-8;
      } else {
        let sig = 1.0 / (1.0 + exp_f32_q824(-clamp(x, -18.0, 18.0)));
        out_buf[row * params.cols + c] = x * sig;
      }
    }
  }
}
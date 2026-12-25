struct ReduceParams {
  element_count: u32,
  anchor_exp: i32,
  _pad0: u32,
  _pad1: u32,
};

@group(0) @binding(0) var<uniform> params: ReduceParams;
@group(0) @binding(1) var<storage, read> input_buf: array<f32>;
@group(0) @binding(2) var<storage, read_write> out_bins: array<vec4<i32>>;

var<workgroup> smem_bins: array<vec4<i32>, 256u>;

const BIN_RADIX: i32 = 16777216i;
const BIN_MASK: i32 = 16777215i;

fn normalize_3bin(b: vec3<i32>) -> vec3<i32> {
  var b0 = b.x;
  var b1 = b.y;
  var b2 = b.z;
  let c1 = b2 / BIN_RADIX;
  b2 = b2 - c1 * BIN_RADIX;
  b1 = b1 + c1;
  let c0 = b1 / BIN_RADIX;
  b1 = b1 - c0 * BIN_RADIX;
  b0 = b0 + c0;
  return vec3<i32>(b0, b1, b2);
}

fn add_f32_to_3bin(acc: vec3<i32>, x: f32, anchor_exp: i32) -> vec3<i32> {
  let bits = bitcast<u32>(x);
  let exp_bits = (bits >> 23u) & 0xFFu;
  if (exp_bits == 0u || exp_bits == 0xFFu) {
    return acc;
  }
  let neg = (bits & 0x80000000u) != 0u;
  let e_x = i32(exp_bits) - 127i;
  let mag = i32((1u << 23u) | (bits & 0x007FFFFFu));
  let m = select(mag, -mag, neg);
  let shift = e_x - anchor_exp + 48i;

  var b0 = acc.x;
  var b1 = acc.y;
  var b2 = acc.z;

  if (shift >= 48i) {
    let ls = min(u32(shift - 48i), 6u);
    b0 = b0 + (m << ls);
  } else if (shift >= 24i) {
    let ls = u32(shift - 24i);
    let hi = mag >> (24u - ls);
    let lo = (mag << ls) & BIN_MASK;
    b0 = b0 + select(hi, -hi, neg);
    b1 = b1 + select(lo, -lo, neg);
  } else if (shift >= 0i) {
    let ls = u32(shift);
    let hi = mag >> (24u - ls);
    let lo = (mag << ls) & BIN_MASK;
    b1 = b1 + select(hi, -hi, neg);
    b2 = b2 + select(lo, -lo, neg);
  } else if (shift > -24i) {
    let rs = u32(-shift);
    b2 = b2 + select(mag >> rs, -(mag >> rs), neg);
  }
  return normalize_3bin(vec3<i32>(b0, b1, b2));
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
  @builtin(num_workgroups) num_wg: vec3<u32>
) {
  let lx = lid.x;
  let global_stride = num_wg.x * 256u;
  var acc = vec3<i32>(0i, 0i, 0i);

  for (var idx: u32 = wgid.x * 256u + lx; idx < params.element_count; idx = idx + global_stride) {
    acc = add_f32_to_3bin(acc, input_buf[idx], params.anchor_exp);
  }

  smem_bins[lx] = vec4<i32>(acc, params.anchor_exp);
  workgroupBarrier();

  var stride_r: u32 = 128u;
  while (stride_r > 0u) {
    if (lx < stride_r) {
      let a = smem_bins[lx].xyz;
      let b = smem_bins[lx + stride_r].xyz;
      smem_bins[lx] = vec4<i32>(normalize_3bin(a + b), params.anchor_exp);
    }
    workgroupBarrier();
    stride_r = stride_r >> 1u;
  }

  if (lx == 0u) {
    out_bins[wgid.x] = smem_bins[0];
  }
}
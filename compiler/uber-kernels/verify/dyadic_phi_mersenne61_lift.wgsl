struct LiftParams {
  element_count: u32,
  _pad0: u32,
  _pad1: u32,
  _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: LiftParams;
@group(0) @binding(1) var<storage, read> input_f32: array<f32>;
@group(0) @binding(2) var<storage, read_write> out_m61: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> non_finite_count: atomic<u32>;

const P61_LO: u32 = 0xFFFFFFFFu;
const P61_HI: u32 = 0x1FFFFFFFu;

fn rotl61_small(v: vec2<u32>, s: u32) -> vec2<u32> {
  let lo = (v.x << s) | (v.y >> (29u - s));
  let hi = ((v.y << s) | (v.x >> (32u - s))) & P61_HI;
  return vec2<u32>(lo, hi);
}

fn rotl61(v: vec2<u32>, r_in: u32) -> vec2<u32> {
  var cur = v;
  var rem = r_in % 61u;
  if (rem >= 28u) {
    cur = rotl61_small(cur, 28u);
    rem = rem - 28u;
  }
  if (rem >= 28u) {
    cur = rotl61_small(cur, 28u);
    rem = rem - 28u;
  }
  if (rem > 0u) {
    cur = rotl61_small(cur, rem);
  }
  return select(cur, vec2<u32>(0u, 0u), (cur.x == P61_LO) && (cur.y == P61_HI));
}

fn m61_neg(v: vec2<u32>) -> vec2<u32> {
  if (v.x == 0u && v.y == 0u) {
    return vec2<u32>(0u, 0u);
  }
  return vec2<u32>(P61_LO - v.x, P61_HI - v.y);
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.element_count) {
    return;
  }

  let bits = bitcast<u32>(input_f32[idx]);
  let exp_bits = (bits >> 23u) & 0xFFu;
  let frac_bits = bits & 0x007FFFFFu;
  let neg = (bits & 0x80000000u) != 0u;

  if (exp_bits == 0xFFu) {
    atomicAdd(&non_finite_count, 1u);
    out_m61[idx] = vec2<u32>(0u, 0u);
    return;
  }
  if (exp_bits == 0u) {
    out_m61[idx] = vec2<u32>(0u, 0u);
    return;
  }

  let mantissa = (1u << 23u) | frac_bits;
  let shift = (exp_bits + 33u) % 61u;
  let mag = rotl61(vec2<u32>(mantissa, 0u), shift);
  out_m61[idx] = select(mag, m61_neg(mag), neg);
}
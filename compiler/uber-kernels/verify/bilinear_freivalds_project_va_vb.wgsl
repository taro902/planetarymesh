struct FreivaldsParams {
  rows: u32,
  cols: u32,
  mode_left_right: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: FreivaldsParams;
@group(0) @binding(1) var<storage, read> mat_m61: array<vec2<u32>>;
@group(0) @binding(2) var<storage, read> challenge_vec: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> out_proj: array<vec2<u32>>;

const P61_LO: u32 = 0xFFFFFFFFu;
const P61_HI: u32 = 0x1FFFFFFFu;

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

fn add64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
  let lo = a.x + b.x;
  let c = select(0u, 1u, lo < a.x);
  return vec2<u32>(lo, a.y + b.y + c);
}

fn m61_canon(v: vec2<u32>) -> vec2<u32> {
  return select(v, vec2<u32>(0u, 0u), (v.x == P61_LO) && (v.y == P61_HI));
}

fn m61_add(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
  let s = add64(a, b);
  let t1 = add64(vec2<u32>(s.x, s.y & P61_HI), vec2<u32>(s.y >> 29u, 0u));
  let t2 = add64(vec2<u32>(t1.x, t1.y & P61_HI), vec2<u32>(t1.y >> 29u, 0u));
  return m61_canon(t2);
}

fn m61_mul(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
  let p00 = mul32_u64(a.x, b.x);
  let p01 = mul32_u64(a.x, b.y);
  let p10 = mul32_u64(a.y, b.x);
  let p11 = mul32_u64(a.y, b.y);

  let s1 = p00.y + p01.x;
  let c1a = select(0u, 1u, s1 < p00.y);
  let w1 = s1 + p10.x;
  let c1b = select(0u, 1u, w1 < s1);
  let c1 = c1a + c1b;

  let s2 = p01.y + p10.y;
  let c2a = select(0u, 1u, s2 < p01.y);
  let s2b = s2 + p11.x;
  let c2b = select(0u, 1u, s2b < s2);
  let w2 = s2b + c1;
  let c2c = select(0u, 1u, w2 < s2b);
  let w3 = p11.y + c2a + c2b + c2c;

  let lo61 = vec2<u32>(p00.x, w1 & P61_HI);
  let hi61 = vec2<u32>((w1 >> 29u) | (w2 << 3u), (w2 >> 29u) | (w3 << 3u));
  return m61_add(lo61, hi61);
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  var acc = vec2<u32>(0u, 0u);

  if (params.mode_left_right == 0u) {
    if (idx >= params.cols) {
      return;
    }
    for (var r: u32 = 0u; r < params.rows; r = r + 1u) {
      let elem = mat_m61[r * params.cols + idx];
      acc = m61_add(acc, m61_mul(challenge_vec[r], elem));
    }
    out_proj[idx] = acc;
  } else {
    if (idx >= params.rows) {
      return;
    }
    let row_base = idx * params.cols;
    for (var c: u32 = 0u; c < params.cols; c = c + 1u) {
      let elem = mat_m61[row_base + c];
      acc = m61_add(acc, m61_mul(elem, challenge_vec[c]));
    }
    out_proj[idx] = acc;
  }
}
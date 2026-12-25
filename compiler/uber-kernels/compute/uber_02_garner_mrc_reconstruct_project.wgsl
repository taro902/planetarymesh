struct GarnerParams {
  element_count: u32,
  plane_stride: u32,
  scale_exp2: i32,
  project_m61: u32,
};

@group(0) @binding(0) var<uniform> params: GarnerParams;
@group(0) @binding(1) var<storage, read> rns_planes: array<u32>;
@group(0) @binding(2) var<storage, read_write> out_f32: array<f32>;
@group(0) @binding(3) var<storage, read_write> out_m61: array<vec2<u32>>;

const P61_LO: u32 = 0xFFFFFFFFu;
const P61_HI: u32 = 0x1FFFFFFFu;
const M8_MOD_P61_LO: u32 = 0xA1E0CFAAu;
const M8_MOD_P61_HI: u32 = 0x12581236u;

var<private> PRIMES: array<u32, 8u> = array<u32, 8u>(251u, 241u, 239u, 233u, 229u, 227u, 223u, 211u);
var<private> HALF_THRESH: array<u32, 8u> = array<u32, 8u>(125u, 120u, 119u, 116u, 114u, 113u, 111u, 105u);
var<private> PREFIX_LO: array<u32, 8u> = array<u32, 8u>(
  0x00000001u, 0x000000FBu, 0x0000EC4Bu, 0x00DC9A05u,
  0xC8C82E8Du, 0x9B11A421u, 0x80A48943u, 0x0F53915Du
);
var<private> PREFIX_HI: array<u32, 8u> = array<u32, 8u>(
  0x00000000u, 0x00000000u, 0x00000000u, 0x00000000u,
  0x00000000u, 0x000000B3u, 0x00009F42u, 0x008ABAEEu
);
var<private> GARNER_INV: array<u32, 64u> = array<u32, 64u>(
  0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u,
  217u, 0u, 0u, 0u, 0u, 0u, 0u, 0u,
  20u, 120u, 0u, 0u, 0u, 0u, 0u, 0u,
  13u, 204u, 39u, 0u, 0u, 0u, 0u, 0u,
  177u, 210u, 23u, 172u, 0u, 0u, 0u, 0u,
  123u, 146u, 19u, 38u, 114u, 0u, 0u, 0u,
  8u, 62u, 14u, 67u, 186u, 56u, 0u, 0u,
  153u, 204u, 98u, 48u, 129u, 66u, 88u, 0u
);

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
  let hi = a.y + b.y + c;
  return vec2<u32>(lo, hi);
}

fn m61_canon(v: vec2<u32>) -> vec2<u32> {
  let is_p = (v.x == P61_LO) && (v.y == P61_HI);
  return select(v, vec2<u32>(0u, 0u), is_p);
}

fn m61_reduce64(v: vec2<u32>) -> vec2<u32> {
  let s = add64(vec2<u32>(v.x, v.y & P61_HI), vec2<u32>(v.y >> 29u, 0u));
  let r = add64(vec2<u32>(s.x, s.y & P61_HI), vec2<u32>(s.y >> 29u, 0u));
  return m61_canon(r);
}

fn m61_add(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
  return m61_reduce64(add64(a, b));
}

fn m61_sub(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
  let nb = vec2<u32>(P61_LO - b.x, P61_HI - b.y);
  return m61_add(a, nb);
}

fn m61_mul_u32(a: vec2<u32>, scalar: u32) -> vec2<u32> {
  let p0 = mul32_u64(a.x, scalar);
  let p1 = mul32_u64(a.y, scalar);
  let s1 = p0.y + p1.x;
  let c1 = select(0u, 1u, s1 < p0.y);
  let w0 = p0.x;
  let w1 = s1;
  let w2 = p1.y + c1;
  let lo61 = vec2<u32>(w0, w1 & P61_HI);
  let hi61 = vec2<u32>((w1 >> 29u) | (w2 << 3u), w2 >> 29u);
  return m61_add(lo61, hi61);
}

fn u64_to_f32_signed(mag: vec2<u32>, is_neg: bool, scale_exp2: i32) -> f32 {
  let f_hi = f32(mag.y) * 4294967296.0;
  let f_lo = f32(mag.x);
  var val = f_hi + f_lo;
  if (is_neg) {
    val = -val;
  }
  let scale = ldexp(1.0, scale_exp2);
  let scaled = val * scale;
  let bits = bitcast<u32>(scaled);
  if (((bits >> 23u) & 0xFFu) == 0u) {
    return 0.0;
  }
  return scaled;
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.element_count) {
    return;
  }

  var v: array<u32, 8u>;
  v[0] = rns_planes[idx] % PRIMES[0];

  for (var i: u32 = 1u; i < 8u; i = i + 1u) {
    let mi = PRIMES[i];
    var t = rns_planes[i * params.plane_stride + idx] % mi;
    for (var j: u32 = 0u; j < i; j = j + 1u) {
      let diff = t + (2u * mi) - v[j];
      t = (diff * GARNER_INV[i * 8u + j]) % mi;
    }
    v[i] = t;
  }

  var is_neg = false;
  var decided = false;
  for (var rev: u32 = 0u; rev < 8u; rev = rev + 1u) {
    let i = 7u - rev;
    if (!decided) {
      if (v[i] > HALF_THRESH[i]) {
        is_neg = true;
        decided = true;
      } else if (v[i] < HALF_THRESH[i]) {
        is_neg = false;
        decided = true;
      }
    }
  }

  var u64_val = vec2<u32>(0u, 0u);
  var m61_val = vec2<u32>(0u, 0u);
  for (var i: u32 = 0u; i < 8u; i = i + 1u) {
    let pref = vec2<u32>(PREFIX_LO[i], PREFIX_HI[i]);
    let p0 = mul32_u64(pref.x, v[i]);
    let p1 = mul32_u64(pref.y, v[i]);
    let term_u64 = vec2<u32>(p0.x, p0.y + p1.x);
    u64_val = add64(u64_val, term_u64);
    m61_val = m61_add(m61_val, m61_mul_u32(pref, v[i]));
  }

  var abs_mag = u64_val;
  if (is_neg) {
    let m8_lo: u32 = 0xA1E0CFA7u;
    let m8_hi: u32 = 0x72581236u;
    let borrow = select(0u, 1u, m8_lo < u64_val.x);
    abs_mag = vec2<u32>(m8_lo - u64_val.x, m8_hi - u64_val.y - borrow);
    m61_val = m61_sub(m61_val, vec2<u32>(M8_MOD_P61_LO, M8_MOD_P61_HI));
  }

  out_f32[idx] = u64_to_f32_signed(abs_mag, is_neg, params.scale_exp2);
  if (params.project_m61 != 0u) {
    out_m61[idx] = m61_val;
  }
}
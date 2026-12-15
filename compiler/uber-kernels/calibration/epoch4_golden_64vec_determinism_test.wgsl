struct GoldenParams {
  vector_count: u32,
  _pad0: u32,
  _pad1: u32,
  _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: GoldenParams;
@group(0) @binding(1) var<storage, read> in_a: array<f32>;
@group(0) @binding(2) var<storage, read> in_b: array<f32>;
@group(0) @binding(3) var<storage, read> in_c: array<f32>;
@group(0) @binding(4) var<storage, read_write> out_bits: array<u32>;

fn ftz_canonical_f32(x: f32) -> f32 {
  let bits = bitcast<u32>(x);
  let exp = (bits >> 23u) & 0xFFu;
  let frac = bits & 0x007FFFFFu;
  if (exp == 0u) {
    return 0.0;
  }
  if (exp == 0xFFu && frac != 0u) {
    return bitcast<f32>(0x7FC00000u);
  }
  return x;
}

@compute @workgroup_size(64u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.vector_count) {
    return;
  }
  let a = ftz_canonical_f32(in_a[idx]);
  let b = ftz_canonical_f32(in_b[idx]);
  let c = ftz_canonical_f32(in_c[idx]);

  let fma_res = ftz_canonical_f32(fma(a, b, c));
  let prod = ftz_canonical_f32(a * b);
  let sum_res = ftz_canonical_f32(prod + c);
  let sub_res = ftz_canonical_f32(fma_res - sum_res);

  let rns_a = f32(i32(idx % 251u) - 125i);
  let rns_b = f32(i32((idx * 17u + 3u) % 251u) - 125i);
  var rns_acc: f32 = 0.0;
  for (var k: u32 = 0u; k < 64u; k = k + 1u) {
    rns_acc = rns_acc + rns_a * rns_b;
  }

  let h0 = bitcast<u32>(fma_res);
  let h1 = bitcast<u32>(sum_res);
  let h2 = bitcast<u32>(sub_res);
  let h3 = bitcast<u32>(i32(rns_acc));
  out_bits[idx * 4u + 0u] = h0;
  out_bits[idx * 4u + 1u] = h1;
  out_bits[idx * 4u + 2u] = h2;
  out_bits[idx * 4u + 3u] = h3;
}
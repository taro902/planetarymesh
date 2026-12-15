struct RooflineParams {
  iterations: u32,
  active_threads: u32,
  seed_a: f32,
  seed_b: f32,
};

@group(0) @binding(0) var<uniform> params: RooflineParams;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;

@compute @workgroup_size(256u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let tid = gid.x;
  let base = f32(tid & 255u) * 0.0009765625;
  let c0 = vec4<f32>(params.seed_a, params.seed_a + 0.001, params.seed_a - 0.001, params.seed_a + 0.002);
  let c1 = vec4<f32>(params.seed_b, params.seed_b - 0.001, params.seed_b + 0.001, params.seed_b - 0.002);
  var r0 = vec4<f32>(base + 0.1, base + 0.2, base + 0.3, base + 0.4);
  var r1 = vec4<f32>(base + 0.5, base + 0.6, base + 0.7, base + 0.8);
  var r2 = vec4<f32>(base - 0.1, base - 0.2, base - 0.3, base - 0.4);
  var r3 = vec4<f32>(base - 0.5, base - 0.6, base - 0.7, base - 0.8);
  var r4 = r0 + c0;
  var r5 = r1 + c1;
  var r6 = r2 - c0;
  var r7 = r3 - c1;

  for (var it: u32 = 0u; it < params.iterations; it = it + 1u) {
    r0 = fma(r0, c0, c1);
    r1 = fma(r1, c1, c0);
    r2 = fma(r2, c0, r0);
    r3 = fma(r3, c1, r1);
    r4 = fma(r4, c0, r2);
    r5 = fma(r5, c1, r3);
    r6 = fma(r6, c0, r4);
    r7 = fma(r7, c1, r5);
    r0 = fma(r0, c1, r6);
    r1 = fma(r1, c0, r7);
    r2 = fma(r2, c1, r0);
    r3 = fma(r3, c0, r1);
    r4 = fma(r4, c1, r2);
    r5 = fma(r5, c0, r3);
    r6 = fma(r6, c1, r4);
    r7 = fma(r7, c0, r5);
  }

  if (tid < params.active_threads) {
    out_buf[tid] = ((r0 + r1) + (r2 + r3)) + ((r4 + r5) + (r6 + r7));
  }
}
struct OzakiGemmParams {
  m: u32,
  n: u32,
  k: u32,
  slice_count: u32,
  stride_a: u32,
  stride_b: u32,
  stride_c: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: OzakiGemmParams;
@group(0) @binding(1) var<storage, read> a_slices: array<i32>;
@group(0) @binding(2) var<storage, read> b_slices: array<i32>;
@group(0) @binding(3) var<storage, read> a_delta_exps: array<i32>;
@group(0) @binding(4) var<storage, read> b_delta_exps: array<i32>;
@group(0) @binding(5) var<storage, read_write> out_c: array<f32>;

var<workgroup> smem_a: array<f32, 512u>;
var<workgroup> smem_b: array<f32, 512u>;

@compute @workgroup_size(16u, 16u, 1u)
fn main(
  @builtin(workgroup_id) wgid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let row = wgid.y * 16u + lid.y;
  let col = wgid.x * 16u + lid.x;
  let in_bounds = (row < params.m) && (col < params.n);
  let slices = min(params.slice_count, 4u);
  let plane_a = params.m * params.stride_a;
  let plane_b = params.k * params.stride_b;
  let k_tiles = (params.k + 15u) / 16u;

  var final_sum: f32 = 0.0;

  for (var sa: u32 = 0u; sa < slices; sa = sa + 1u) {
    for (var sb: u32 = 0u; sb < slices; sb = sb + 1u) {
      if (sa + sb >= slices + 1u) {
        continue;
      }
      var tile_partial_sum: f32 = 0.0;
      var k_acc_exact: f32 = 0.0;
      var exp_sum: i32 = 0i;
      if (in_bounds) {
        exp_sum = a_delta_exps[row * slices + sa] + b_delta_exps[col * slices + sb];
      }
      let scale_ab = ldexp(1.0, exp_sum);

      for (var kt: u32 = 0u; kt < k_tiles; kt = kt + 1u) {
        let k_idx = kt * 16u + lid.x;
        var av: f32 = 0.0;
        if (row < params.m && k_idx < params.k) {
          av = f32(a_slices[sa * plane_a + row * params.stride_a + k_idx]);
        }
        smem_a[lid.y * 16u + lid.x] = av;

        let kb_idx = kt * 16u + lid.y;
        var bv: f32 = 0.0;
        if (kb_idx < params.k && col < params.n) {
          bv = f32(b_slices[sb * plane_b + kb_idx * params.stride_b + col]);
        }
        smem_b[lid.y * 16u + lid.x] = bv;

        workgroupBarrier();

        for (var kk: u32 = 0u; kk < 16u; kk = kk + 1u) {
          k_acc_exact = k_acc_exact + smem_a[lid.y * 16u + kk] * smem_b[kk * 16u + lid.x];
        }

        workgroupBarrier();

        if (((kt + 1u) & 15u) == 0u || (kt + 1u) == k_tiles) {
          tile_partial_sum = tile_partial_sum + k_acc_exact * scale_ab;
          k_acc_exact = 0.0;
        }
      }
      final_sum = final_sum + tile_partial_sum;
    }
  }

  if (in_bounds) {
    let bits = bitcast<u32>(final_sum);
    out_c[row * params.stride_c + col] = select(final_sum, 0.0, ((bits >> 23u) & 0xFFu) == 0u);
  }
}
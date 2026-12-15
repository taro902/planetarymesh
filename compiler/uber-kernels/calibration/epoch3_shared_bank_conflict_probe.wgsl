struct BankProbeParams {
  bank_stride: u32,
  iterations: u32,
  use_xor_swizzle: u32,
  tile_k: u32,
};

@group(0) @binding(0) var<uniform> params: BankProbeParams;
@group(0) @binding(1) var<storage, read_write> out_buf: array<u32>;

var<workgroup> smem_probe: array<u32, 2048u>;

fn swizzle_v4_idx(row: u32, col_v4: u32, tile_k: u32) -> u32 {
  let c_row = tile_k / 4u;
  let shift = select(0u, 1u, tile_k == 16u);
  let mask = min(8u, c_row) - 1u;
  return col_v4 ^ ((row >> shift) & mask);
}

@compute @workgroup_size(128u, 1u, 1u)
fn main(
  @builtin(global_invocation_id) gid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let lx = lid.x;
  for (var init_i: u32 = lx; init_i < 2048u; init_i = init_i + 128u) {
    smem_probe[init_i] = (init_i * 2654435761u) ^ 0x504D424Bu;
  }
  workgroupBarrier();

  var acc: u32 = 0u;
  let tk = select(32u, params.tile_k, params.tile_k == 16u || params.tile_k == 32u || params.tile_k == 64u);
  let c_row = tk / 4u;

  for (var it: u32 = 0u; it < params.iterations; it = it + 1u) {
    var idx: u32 = 0u;
    if (params.use_xor_swizzle != 0u) {
      let row = (lx + it) & 31u;
      let col_v4 = (lx >> 5u) % c_row;
      let swiz = swizzle_v4_idx(row, col_v4, tk);
      idx = (row * tk + swiz * 4u + (lx & 3u)) & 2047u;
    } else {
      idx = ((lx * params.bank_stride) + it) & 2047u;
    }
    let v = smem_probe[idx];
    acc = acc ^ (v + it);
    smem_probe[idx] = v ^ 0x9E3779B9u;
  }

  workgroupBarrier();
  out_buf[gid.x] = acc;
}
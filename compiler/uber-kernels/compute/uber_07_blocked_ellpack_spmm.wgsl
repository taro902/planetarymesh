struct EllpackParams {
  rows: u32,
  cols: u32,
  rhs_cols: u32,
  block_size: u32,
  max_blocks_per_row: u32,
  stride_rhs: u32,
  stride_out: u32,
  _pad0: u32,
};

@group(0) @binding(0) var<uniform> params: EllpackParams;
@group(0) @binding(1) var<storage, read> ell_col_indices: array<u32>;
@group(0) @binding(2) var<storage, read> ell_values: array<f32>;
@group(0) @binding(3) var<storage, read> dense_rhs: array<f32>;
@group(0) @binding(4) var<storage, read_write> out_buf: array<f32>;

const INVALID_BLOCK: u32 = 0xFFFFFFFFu;

@compute @workgroup_size(16u, 16u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let row = gid.y;
  let col = gid.x;
  if (row >= params.rows || col >= params.rhs_cols || params.block_size == 0u) {
    return;
  }

  let bs = params.block_size;
  let block_row = row / bs;
  let local_row = row % bs;
  var acc: f32 = 0.0;

  for (var bi: u32 = 0u; bi < params.max_blocks_per_row; bi = bi + 1u) {
    let idx_slot = block_row * params.max_blocks_per_row + bi;
    let block_col = ell_col_indices[idx_slot];
    if (block_col == INVALID_BLOCK) {
      continue;
    }
    let val_base = (idx_slot * bs + local_row) * bs;
    let k_base = block_col * bs;
    for (var kk: u32 = 0u; kk < bs; kk = kk + 1u) {
      let k_global = k_base + kk;
      if (k_global < params.cols) {
        let a_v = ell_values[val_base + kk];
        let b_v = dense_rhs[k_global * params.stride_rhs + col];
        acc = fma(a_v, b_v, acc);
      }
    }
  }

  let bits = bitcast<u32>(acc);
  out_buf[row * params.stride_out + col] = select(acc, 0.0, ((bits >> 23u) & 0xFFu) == 0u);
}
struct CullUniforms {
  view_proj: mat4x4<f32>,
  camera_pos_radius: vec4<f32>,
  node_count: u32,
  arc_count: u32,
  frame_seq: u32,
  epoch_seq: u32,
  lod_level: u32,
  defcon_level: u32,
  resolution_scale_q12: u32,
  _pad0: u32,
};

struct PackedNode {
  oct_uv: u32,
  status_bits: u32,
  load_pulse_fp16: u32,
  spatial_cell: u32,
};

struct DrawIndirectArgs {
  vertex_count: u32,
  instance_count: atomic<u32>,
  first_vertex: u32,
  first_instance: u32,
};

struct HistogramSummaryGpu {
  frame_seq: u32,
  epoch_seq: u32,
  total_nodes: u32,
  visible_nodes: atomic<u32>,
  total_arcs: u32,
  visible_arcs: atomic<u32>,
  gpu_pass_total_us: u32,
  pass1_cull_us: u32,
  pass2_globe_us: u32,
  pass3_nodes_us: u32,
  pass4_arcs_hud_us: u32,
  packed_lod_defcon_scale: u32,
  latency_bins: array<atomic<u32>, 52u>,
};

@group(0) @binding(0) var<uniform> u_cull: CullUniforms;
@group(0) @binding(1) var<storage, read> nodes: array<PackedNode>;
@group(0) @binding(2) var<storage, read_write> visible_node_indices: array<u32>;
@group(0) @binding(3) var<storage, read_write> draw_nodes_cmd: DrawIndirectArgs;
@group(0) @binding(4) var<storage, read_write> hist_out: HistogramSummaryGpu;

var<workgroup> local_bins: array<atomic<u32>, 52u>;
var<workgroup> local_vis: atomic<u32>;

fn decode_oct_unit(oct_uv: u32) -> vec3<f32> {
  let u = (f32(oct_uv & 0xFFFFu) / 65535.0) * 2.0 - 1.0;
  let v = (f32((oct_uv >> 16u) & 0xFFFFu) / 65535.0) * 2.0 - 1.0;
  var n = vec3<f32>(u, v, 1.0 - abs(u) - abs(v));
  if (n.z < 0.0) {
    let ox = (1.0 - abs(n.y)) * select(-1.0, 1.0, n.x >= 0.0);
    let oy = (1.0 - abs(n.x)) * select(-1.0, 1.0, n.y >= 0.0);
    n.x = ox;
    n.y = oy;
  }
  return normalize(n);
}

@compute @workgroup_size(256u, 1u, 1u)
fn main(
  @builtin(global_invocation_id) gid: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>
) {
  let lx = lid.x;
  if (lx < 52u) {
    atomicStore(&local_bins[lx], 0u);
  }
  if (lx == 0u) {
    atomicStore(&local_vis, 0u);
  }
  workgroupBarrier();

  let idx = gid.x;
  if (idx < u_cull.node_count) {
    let node = nodes[idx];
    let normal = decode_oct_unit(node.oct_uv);
    let world_pos = normal * u_cull.camera_pos_radius.w;
    let to_cam = normalize(u_cull.camera_pos_radius.xyz - world_pos);
    let front_facing = dot(normal, to_cam) > -0.18;

    let clip = u_cull.view_proj * vec4<f32>(world_pos, 1.0);
    let in_frustum = (clip.w > 0.0) &&
                     (abs(clip.x) <= clip.w * 1.08) &&
                     (abs(clip.y) <= clip.w * 1.08) &&
                     (clip.z >= 0.0) && (clip.z <= clip.w);

    let rep_q8 = (node.status_bits >> 3u) & 0xFFu;
    let bin_idx = min((rep_q8 * 52u) >> 8u, 51u);
    atomicAdd(&local_bins[bin_idx], 1u);

    if (front_facing && in_frustum) {
      let slot = atomicAdd(&draw_nodes_cmd.instance_count, 1u);
      if (slot < arrayLength(&visible_node_indices)) {
        visible_node_indices[slot] = idx;
      }
      atomicAdd(&local_vis, 1u);
    }
  }

  workgroupBarrier();

  if (lx < 52u) {
    let c = atomicLoad(&local_bins[lx]);
    if (c > 0u) {
      atomicAdd(&hist_out.latency_bins[lx], c);
    }
  }
  if (lx == 0u) {
    let v = atomicLoad(&local_vis);
    if (v > 0u) {
      atomicAdd(&hist_out.visible_nodes, v);
    }
    if (gid.x == 0u) {
      hist_out.frame_seq = u_cull.frame_seq;
      hist_out.epoch_seq = u_cull.epoch_seq;
      hist_out.total_nodes = u_cull.node_count;
      hist_out.total_arcs = u_cull.arc_count;
      hist_out.packed_lod_defcon_scale =
        (u_cull.lod_level & 0xFFu) |
        ((u_cull.defcon_level & 0xFFu) << 8u) |
        ((u_cull.resolution_scale_q12 & 0xFFFFu) << 16u);
    }
  }
}
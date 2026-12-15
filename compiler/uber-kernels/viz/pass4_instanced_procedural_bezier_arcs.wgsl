struct ArcPassUniforms {
  view_proj: mat4x4<f32>,
  camera_pos_radius: vec4<f32>,
  time_thickness_segs: vec4<f32>,
};

struct PackedNode {
  oct_uv: u32,
  status_bits: u32,
  load_pulse_fp16: u32,
  spatial_cell: u32,
};

struct PackedArc {
  endpoints: u32,
  metrics_packed: u32,
  style_bits: u32,
  phase_epoch: u32,
};

struct VertexOut {
  @builtin(position) clip_pos: vec4<f32>,
  @location(0) arc_t: f32,
  @location(1) edge_v: f32,
  @location(2) color_alpha: vec4<f32>,
  @location(3) pulse_phase: f32,
};

@group(0) @binding(0) var<uniform> u_arcs: ArcPassUniforms;
@group(0) @binding(1) var<storage, read> nodes: array<PackedNode>;
@group(0) @binding(2) var<storage, read> arcs: array<PackedArc>;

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

fn arc_kind_color(kind: u32, health: u32) -> vec3<f32> {
  if (health == 3u) {
    return vec3<f32>(0.96, 0.22, 0.24);
  }
  if (kind == 4u || kind == 5u) {
    return vec3<f32>(0.98, 0.72, 0.20);
  }
  if (kind == 2u) {
    return vec3<f32>(0.22, 0.92, 0.76);
  }
  return vec3<f32>(0.30, 0.68, 0.98);
}

@vertex
fn vs_main(
  @builtin(vertex_index) vid: u32,
  @builtin(instance_index) iid: u32
) -> VertexOut {
  let arc = arcs[iid];
  let src_idx = arc.endpoints & 0xFFFFu;
  let dst_idx = (arc.endpoints >> 16u) & 0xFFFFu;

  let r_globe = u_arcs.camera_pos_radius.w;
  let p0 = decode_oct_unit(nodes[src_idx].oct_uv) * r_globe;
  let p2 = decode_oct_unit(nodes[dst_idx].oct_uv) * r_globe;

  let height_q8 = f32((arc.style_bits >> 16u) & 0xFFu) / 255.0;
  let chord = length(p2 - p0);
  let mid_dir = normalize(p0 + p2 + vec3<f32>(0.0, 1e-5, 0.0));
  let p1 = mid_dir * (r_globe + chord * (0.18 + 0.32 * height_q8));

  let segs = max(u_arcs.time_thickness_segs.z, 4.0);
  let seg_idx = f32(vid >> 1u);
  let side = select(-1.0, 1.0, (vid & 1u) != 0u);
  let t = clamp(seg_idx / segs, 0.0, 1.0);
  let omt = 1.0 - t;

  let pos = omt * omt * p0 + 2.0 * omt * t * p1 + t * t * p2;
  let tangent = normalize(2.0 * omt * (p1 - p0) + 2.0 * t * (p2 - p1));
  let view_dir = normalize(u_arcs.camera_pos_radius.xyz - pos);
  let bitangent = normalize(cross(tangent, view_dir));

  let width = u_arcs.time_thickness_segs.y;
  let world_pos = pos + bitangent * (side * width);

  let kind = arc.style_bits & 0xFu;
  let health = (arc.style_bits >> 6u) & 3u;
  let opacity = f32((arc.style_bits >> 24u) & 0xFFu) / 255.0;
  let base_phase = f32(arc.phase_epoch & 0xFFFFu) / 65535.0;

  var out: VertexOut;
  out.clip_pos = u_arcs.view_proj * vec4<f32>(world_pos, 1.0);
  out.arc_t = t;
  out.edge_v = side;
  out.color_alpha = vec4<f32>(arc_kind_color(kind, health), opacity);
  out.pulse_phase = fract(base_phase + u_arcs.time_thickness_segs.x * 0.65);
  return out;
}

@fragment
fn fs_main(fin: VertexOut) -> @location(0) vec4<f32> {
  let edge_fade = 1.0 - smoothstep(0.4, 1.0, abs(fin.edge_v));
  let d_pulse = abs(fin.arc_t - fin.pulse_phase);
  let pulse = exp(-d_pulse * d_pulse * 48.0);
  let end_fade = smoothstep(0.0, 0.08, fin.arc_t) * smoothstep(1.0, 0.92, fin.arc_t);
  let alpha = fin.color_alpha.a * edge_fade * end_fade * (0.28 + 0.72 * pulse);
  let rgb = fin.color_alpha.rgb * (0.75 + 0.85 * pulse);
  return vec4<f32>(rgb, alpha);
}
struct NodePassUniforms {
  view_proj: mat4x4<f32>,
  camera_right: vec4<f32>,
  camera_up: vec4<f32>,
  globe_radius_size_time: vec4<f32>,
};

struct PackedNode {
  oct_uv: u32,
  status_bits: u32,
  load_pulse_fp16: u32,
  spatial_cell: u32,
};

struct VertexOut {
  @builtin(position) clip_pos: vec4<f32>,
  @location(0) quad_uv: vec2<f32>,
  @location(1) color_pulse: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u_nodes: NodePassUniforms;
@group(0) @binding(1) var<storage, read> nodes: array<PackedNode>;
@group(0) @binding(2) var<storage, read> visible_indices: array<u32>;

var<private> QUAD_CORNERS: array<vec2<f32>, 6u> = array<vec2<f32>, 6u>(
  vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
  vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0)
);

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

fn tier_color(tier: u32, thermal: u32) -> vec3<f32> {
  if (thermal >= 3u) {
    return vec3<f32>(0.96, 0.22, 0.20);
  }
  if (thermal == 2u) {
    return vec3<f32>(0.95, 0.62, 0.16);
  }
  if (tier >= 5u) {
    return vec3<f32>(0.18, 0.90, 0.72);
  }
  if (tier >= 3u) {
    return vec3<f32>(0.24, 0.68, 0.98);
  }
  return vec3<f32>(0.52, 0.64, 0.80);
}

@vertex
fn vs_main(
  @builtin(vertex_index) vid: u32,
  @builtin(instance_index) iid: u32
) -> VertexOut {
  let node_idx = visible_indices[iid];
  let node = nodes[node_idx];
  let n = decode_oct_unit(node.oct_uv);
  let lp = unpack2x16float(node.load_pulse_fp16);

  let tier = node.status_bits & 7u;
  let thermal = (node.status_bits >> 20u) & 3u;
  let radius = u_nodes.globe_radius_size_time.x * 1.003;
  let base_size = u_nodes.globe_radius_size_time.y * (0.75 + clamp(lp.x, 0.0, 1.5) * 0.5);
  let corner = QUAD_CORNERS[vid % 6u];

  let center = n * radius;
  let world_pos = center +
                  u_nodes.camera_right.xyz * (corner.x * base_size) +
                  u_nodes.camera_up.xyz * (corner.y * base_size);

  var out: VertexOut;
  out.clip_pos = u_nodes.view_proj * vec4<f32>(world_pos, 1.0);
  out.quad_uv = corner;
  out.color_pulse = vec4<f32>(tier_color(tier, thermal), clamp(lp.y, 0.0, 1.0));
  return out;
}

@fragment
fn fs_main(fin: VertexOut) -> @location(0) vec4<f32> {
  let dist = length(fin.quad_uv);
  if (dist > 1.0) {
    discard;
  }
  let core = 1.0 - smoothstep(0.42, 0.56, dist);
  let halo = (1.0 - smoothstep(0.50, 1.0, dist)) * (0.35 + 0.45 * fin.color_pulse.w);
  let alpha = clamp(core + halo, 0.0, 1.0);
  let rgb = fin.color_pulse.rgb * (0.8 + 0.6 * core);
  return vec4<f32>(rgb, alpha);
}
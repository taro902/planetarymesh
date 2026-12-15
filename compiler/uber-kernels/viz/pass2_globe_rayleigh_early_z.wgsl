struct GlobeUniforms {
  view_proj: mat4x4<f32>,
  camera_pos_radius: vec4<f32>,
  sun_dir_intensity: vec4<f32>,
};

struct VertexIn {
  @location(0) unit_pos: vec3<f32>,
};

struct VertexOut {
  @builtin(position) clip_pos: vec4<f32>,
  @location(0) world_normal: vec3<f32>,
  @location(1) world_pos: vec3<f32>,
};

@group(0) @binding(0) var<uniform> u_globe: GlobeUniforms;

@vertex
fn vs_main(vin: VertexIn) -> VertexOut {
  let n = normalize(vin.unit_pos);
  let wp = n * u_globe.camera_pos_radius.w;
  var out: VertexOut;
  out.clip_pos = u_globe.view_proj * vec4<f32>(wp, 1.0);
  out.world_normal = n;
  out.world_pos = wp;
  return out;
}

@fragment
fn fs_main(fin: VertexOut) -> @location(0) vec4<f32> {
  let n = normalize(fin.world_normal);
  let v = normalize(u_globe.camera_pos_radius.xyz - fin.world_pos);
  let l = normalize(u_globe.sun_dir_intensity.xyz);

  let ndotl = max(dot(n, l), 0.0);
  let ndotv = clamp(dot(n, v), 0.0, 1.0);
  let rim = pow(1.0 - ndotv, 3.2);

  let lat_grid = abs(fract(asin(clamp(n.y, -1.0, 1.0)) * 5.72957795) - 0.5);
  let lon_grid = abs(fract(atan2(n.z, n.x) * 5.72957795) - 0.5);
  let grid_line = 1.0 - smoothstep(0.012, 0.028, min(lat_grid, lon_grid));

  let base_surface = vec3<f32>(0.032, 0.056, 0.092) * (0.35 + 0.65 * ndotl);
  let rayleigh = vec3<f32>(0.11, 0.42, 0.88) * rim * (0.45 + 0.55 * ndotl) * u_globe.sun_dir_intensity.w;
  let graticule = vec3<f32>(0.08, 0.24, 0.36) * grid_line * 0.28;

  return vec4<f32>(base_surface + rayleigh + graticule, 1.0);
}
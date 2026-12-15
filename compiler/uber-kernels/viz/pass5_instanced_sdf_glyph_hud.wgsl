struct HudUniforms {
  viewport_inv: vec4<f32>,
  sdf_px_range_pad: vec4<f32>,
};

struct GlyphInstance {
  rect_px: vec4<f32>,
  uv_rect: vec4<f32>,
  color_rgba: vec4<f32>,
};

struct VertexOut {
  @builtin(position) clip_pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) color_rgba: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u_hud: HudUniforms;
@group(0) @binding(1) var<storage, read> glyphs: array<GlyphInstance>;
@group(0) @binding(2) var sdf_sampler: sampler;
@group(0) @binding(3) var sdf_atlas: texture_2d<f32>;

var<private> UNIT_QUAD: array<vec2<f32>, 6u> = array<vec2<f32>, 6u>(
  vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
  vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
);

@vertex
fn vs_main(
  @builtin(vertex_index) vid: u32,
  @builtin(instance_index) iid: u32
) -> VertexOut {
  let g = glyphs[iid];
  let q = UNIT_QUAD[vid % 6u];
  let px = g.rect_px.xy + q * g.rect_px.zw;
  let ndc_x = px.x * u_hud.viewport_inv.x * 2.0 - 1.0;
  let ndc_y = 1.0 - px.y * u_hud.viewport_inv.y * 2.0;

  var out: VertexOut;
  out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
  out.uv = mix(g.uv_rect.xy, g.uv_rect.zw, q);
  out.color_rgba = g.color_rgba;
  return out;
}

@fragment
fn fs_main(fin: VertexOut) -> @location(0) vec4<f32> {
  let sample_rgb = textureSample(sdf_atlas, sdf_sampler, fin.uv).rgb;
  let median_sd = max(min(sample_rgb.r, sample_rgb.g), min(max(sample_rgb.r, sample_rgb.g), sample_rgb.b));
  let px_dist = (median_sd - 0.5) * u_hud.sdf_px_range_pad.x;
  let coverage = clamp(px_dist + 0.5, 0.0, 1.0);
  if (coverage <= 0.01) {
    discard;
  }
  return vec4<f32>(fin.color_rgba.rgb, fin.color_rgba.a * coverage);
}
struct CockpitUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos_and_blend: vec4<f32>,
    viewport_time_dpr: vec4<f32>,
    cursor_lens_hover: vec4<f32>,
    counts_and_caps: vec4<f32>,
}

struct OverlayPrimitive {
    rect_ndc: vec4<f32>,
    fill_rgba: vec4<f32>,
    border_rgba: vec4<f32>,
    overlay_meta: vec4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) fill_rgba: vec4<f32>,
    @location(2) border_rgba: vec4<f32>,
    @location(3) overlay_meta: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;
@group(0) @binding(1) var<storage, read> primitives: array<OverlayPrimitive>;

@vertex
fn vs_overlay(
    @builtin(vertex_index) vid: u32,
    @builtin(instance_index) iid: u32,
) -> VsOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let prim = primitives[iid];
    let uv = quad[vid];
    let ndc = vec2<f32>(
        mix(prim.rect_ndc.x, prim.rect_ndc.z, uv.x),
        mix(prim.rect_ndc.y, prim.rect_ndc.w, uv.y),
    );

    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.05, 1.0);
    out.local_uv = uv;
    out.fill_rgba = prim.fill_rgba;
    out.border_rgba = prim.border_rgba;
    out.overlay_meta = prim.overlay_meta;
    return out;
}

@fragment
fn fs_overlay(in: VsOut) -> @location(0) vec4<f32> {
    let fw = max(fwidth(in.local_uv), vec2<f32>(0.002));
    let edge_dist = min(min(in.local_uv.x, 1.0 - in.local_uv.x) / fw.x, min(in.local_uv.y, 1.0 - in.local_uv.y) / fw.y);
    let border_px = max(in.overlay_meta.z, 1.0);
    let border_mask = 1.0 - smoothstep(border_px - 0.5, border_px + 0.5, edge_dist);

    let fill_ratio = clamp(in.overlay_meta.x, 0.0, 1.0);
    let bar_kind = u32(in.overlay_meta.y + 0.5);
    let cap_line_y = clamp(in.overlay_meta.w, 0.0, 1.0);

    var interior_alpha = in.fill_rgba.a;
    var interior_rgb = in.fill_rgba.rgb;

    if (bar_kind == 1u) {
        let filled = 1.0 - smoothstep(fill_ratio - fw.y, fill_ratio + fw.y, in.local_uv.y);
        interior_rgb = mix(vec3<f32>(0.062745, 0.078431, 0.101961), in.fill_rgba.rgb, filled);
        let cap_hit = 1.0 - smoothstep(0.0, fw.y * 1.4, abs(in.local_uv.y - cap_line_y));
        interior_rgb = mix(interior_rgb, vec3<f32>(0.901961, 0.929412, 0.952941), cap_hit * 0.85);
    } else if (bar_kind == 2u) {
        let filled = 1.0 - smoothstep(fill_ratio - fw.x, fill_ratio + fw.x, in.local_uv.x);
        interior_rgb = mix(vec3<f32>(0.062745, 0.078431, 0.101961), in.fill_rgba.rgb, filled);
    }

    let out_rgb = mix(interior_rgb, in.border_rgba.rgb, border_mask * in.border_rgba.a);
    let out_a = max(interior_alpha, border_mask * in.border_rgba.a);
    return vec4<f32>(out_rgb, out_a);
}
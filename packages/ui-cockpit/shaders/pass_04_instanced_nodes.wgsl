struct CockpitUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos_and_blend: vec4<f32>,
    viewport_time_dpr: vec4<f32>,
    cursor_lens_hover: vec4<f32>,
    counts_and_caps: vec4<f32>,
}

struct VisibleNode {
    clip_pos: vec4<f32>,
    node_idx: u32,
    metric_and_rep: u32,
    flags_role_expert: u32,
    rtt_and_thermal: u32,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) color_rgb: vec3<f32>,
    @location(2) glyph_meta: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;
@group(0) @binding(1) var<storage, read> visible_nodes: array<VisibleNode, 65536>;

const COL_HALO: vec3<f32> = vec3<f32>(0.035294, 0.043137, 0.054902);
const COL_HOVER: vec3<f32> = vec3<f32>(0.901961, 0.929412, 0.952941);

fn viridis_ramp(t_in: f32) -> vec3<f32> {
    let t = clamp(t_in, 0.0, 1.0);
    let c0 = vec3<f32>(0.267004, 0.004874, 0.329415);
    let c1 = vec3<f32>(0.229739, 0.322361, 0.545706);
    let c2 = vec3<f32>(0.127568, 0.566949, 0.550556);
    let c3 = vec3<f32>(0.565498, 0.842430, 0.262877);
    let c4 = vec3<f32>(0.993248, 0.906157, 0.143936);
    if (t < 0.25) {
        return mix(c0, c1, t * 4.0);
    }
    if (t < 0.50) {
        return mix(c1, c2, (t - 0.25) * 4.0);
    }
    if (t < 0.75) {
        return mix(c2, c3, (t - 0.50) * 4.0);
    }
    return mix(c3, c4, (t - 0.75) * 4.0);
}

fn node_semantic_color(state_bits: u32, metric_norm: f32, active_lens: u32) -> vec3<f32> {
    if (state_bits == 3u) {
        return vec3<f32>(0.835294, 0.368627, 0.000000);
    }
    if (state_bits == 2u) {
        return vec3<f32>(0.901961, 0.623529, 0.000000);
    }
    if (active_lens == 4u) {
        return viridis_ramp(metric_norm);
    }
    if (state_bits == 1u) {
        return vec3<f32>(0.000000, 0.447059, 0.698039);
    }
    if (state_bits == 4u) {
        return vec3<f32>(0.800000, 0.474510, 0.654902);
    }
    return vec3<f32>(0.000000, 0.619608, 0.450980);
}

@vertex
fn vs_node(
    @builtin(vertex_index) vid: u32,
    @builtin(instance_index) iid: u32,
) -> VsOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );

    let vn = visible_nodes[iid];
    let uv = quad[vid];
    let role = vn.flags_role_expert & 0xFu;
    let state_bits = (vn.flags_role_expert >> 4u) & 0xFu;
    let rep_norm = f32(vn.metric_and_rep & 0xFFFFu) / 65535.0;
    let metric_norm = f32((vn.metric_and_rep >> 16u) & 0xFFFFu) / 65535.0;

    let hovered_idx = i32(u.cursor_lens_hover.w);
    let is_hovered = select(0.0, 1.0, hovered_idx >= 0 && u32(hovered_idx) == vn.node_idx);

    let base_px = (3.4 + metric_norm * 2.8 + is_hovered * 3.5) * u.viewport_time_dpr.w;
    let vp = max(u.viewport_time_dpr.xy, vec2<f32>(1.0));
    let delta_ndc = (uv * base_px) / (vp * 0.5);

    var out: VsOut;
    out.pos = vec4<f32>(vn.clip_pos.xy + delta_ndc * vn.clip_pos.w, vn.clip_pos.z, vn.clip_pos.w);
    out.local_uv = uv;
    let active_lens = u32(u.cursor_lens_hover.z) & 7u;
    out.color_rgb = node_semantic_color(state_bits, metric_norm, active_lens);
    out.glyph_meta = vec4<f32>(f32(role), is_hovered, rep_norm, f32(state_bits));
    return out;
}

fn sdf_circle(p: vec2<f32>, r: f32) -> f32 {
    return length(p) - r;
}

fn sdf_diamond(p: vec2<f32>, r: f32) -> f32 {
    return (abs(p.x) + abs(p.y)) * 0.70710678 - r;
}

fn sdf_hexagon(p_in: vec2<f32>, r: f32) -> f32 {
    let p = abs(p_in);
    return max(dot(p, vec2<f32>(0.8660254, 0.5)), p.y) - r;
}

@fragment
fn fs_node(in: VsOut) -> @location(0) vec4<f32> {
    let role = u32(in.glyph_meta.x + 0.5);
    let is_hovered = in.glyph_meta.y;
    let d_circ = sdf_circle(in.local_uv, 0.62);
    let d_diam = sdf_diamond(in.local_uv, 0.60);
    let d_hex = sdf_hexagon(in.local_uv, 0.60);

    var d = d_circ;
    if (role == 1u) {
        d = d_diam;
    } else if (role == 2u) {
        d = d_hex;
    }

    let aa = max(fwidth(d), 0.04);
    let fill = 1.0 - smoothstep(-aa, aa, d);
    let halo = 1.0 - smoothstep(0.12 - aa, 0.16 + aa, d);
    let hover_ring = (1.0 - smoothstep(0.22 - aa, 0.26 + aa, abs(d - 0.18))) * is_hovered;

    var col = mix(COL_HALO, in.color_rgb, fill);
    col = mix(col, COL_HOVER, hover_ring);
    let alpha = max(halo * 0.94, hover_ring);
    if (alpha < 0.01) {
        discard;
    }
    return vec4<f32>(col, alpha);
}
struct CockpitUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos_and_blend: vec4<f32>,
    viewport_time_dpr: vec4<f32>,
    cursor_lens_hover: vec4<f32>,
    counts_and_caps: vec4<f32>,
}

struct GlyphInstance {
    quad_ndc: vec4<f32>,
    uv_rect: vec4<f32>,
    color_rgba: vec4<f32>,
}

struct VisibleNode {
    clip_pos: vec4<f32>,
    node_idx: u32,
    metric_and_rep: u32,
    flags_role_expert: u32,
    rtt_and_thermal: u32,
}

struct DrawIndirectArgsRead {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

struct PickAtomicOut {
    packed_best: atomic<u32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color_rgba: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;
@group(0) @binding(1) var<storage, read> glyphs: array<GlyphInstance>;
@group(0) @binding(2) var msdf_atlas: texture_2d<f32>;
@group(0) @binding(3) var msdf_sampler: sampler;

@group(1) @binding(0) var<storage, read> visible_nodes: array<VisibleNode, 65536>;
@group(1) @binding(1) var<storage, read> node_draw_args: DrawIndirectArgsRead;
@group(1) @binding(2) var<storage, read_write> pick_out: PickAtomicOut;

const PICK_SENTINEL: u32 = 0xFFFFFFFFu;

fn median3(r: f32, g: f32, b: f32) -> f32 {
    return max(min(r, g), min(max(r, g), b));
}

@vertex
fn vs_msdf_glyph(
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
    let gl = glyphs[iid];
    let q = quad[vid];
    let ndc = vec2<f32>(
        mix(gl.quad_ndc.x, gl.quad_ndc.z, q.x),
        mix(gl.quad_ndc.y, gl.quad_ndc.w, q.y),
    );
    let uv = vec2<f32>(
        mix(gl.uv_rect.x, gl.uv_rect.z, q.x),
        mix(gl.uv_rect.w, gl.uv_rect.y, q.y),
    );

    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.01, 1.0);
    out.uv = uv;
    out.color_rgba = gl.color_rgba;
    return out;
}

@fragment
fn fs_msdf_glyph(in: VsOut) -> @location(0) vec4<f32> {
    let msdf = textureSample(msdf_atlas, msdf_sampler, in.uv).rgb;
    let sd = median3(msdf.r, msdf.g, msdf.b) - 0.5;
    let px_width = max(fwidth(sd), 0.02);
    let opacity = clamp(sd / px_width + 0.5, 0.0, 1.0);
    if (opacity < 0.01) {
        discard;
    }
    return vec4<f32>(in.color_rgba.rgb, in.color_rgba.a * opacity);
}

@compute @workgroup_size(1, 1, 1)
fn reset_pick_atomic() {
    atomicStore(&pick_out.packed_best, PICK_SENTINEL);
}

@compute @workgroup_size(64, 1, 1)
fn pick_node_atomic(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let vis_count = min(node_draw_args.instance_count, 65536u);
    if (idx >= vis_count) {
        return;
    }
    let vn = visible_nodes[idx];
    if (vn.clip_pos.w <= 0.0001) {
        return;
    }
    let ndc = vn.clip_pos.xy / vn.clip_pos.w;
    let cursor_ndc = u.cursor_lens_hover.xy;
    let vp = max(u.viewport_time_dpr.xy, vec2<f32>(1.0));
    let diff_px = (ndc - cursor_ndc) * vp * 0.5;
    let dist_px = length(diff_px);
    let max_pick_px = max(u.counts_and_caps.w, 12.0) * u.viewport_time_dpr.w;
    if (dist_px > max_pick_px) {
        return;
    }
    let dist_q16 = min(u32(dist_px * 64.0), 65534u);
    let packed = (dist_q16 << 16u) | (vn.node_idx & 0xFFFFu);
    atomicMin(&pick_out.packed_best, packed);
}
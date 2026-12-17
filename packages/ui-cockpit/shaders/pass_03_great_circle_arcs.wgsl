struct CockpitUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos_and_blend: vec4<f32>,
    viewport_time_dpr: vec4<f32>,
    cursor_lens_hover: vec4<f32>,
    counts_and_caps: vec4<f32>,
}

struct SabNode {
    oct_xy_packed: u32,
    metric_and_rep: u32,
    flags_role_expert: u32,
    rtt_and_thermal: u32,
}

struct SabArc {
    src_dst_packed: u32,
    bw_and_rtt: u32,
    arc_flags_kind: u32,
    phase_and_load: u32,
}

struct VisibleArc {
    arc_idx: u32,
    src_idx: u32,
    dst_idx: u32,
    arc_flags_kind: u32,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) edge_v: f32,
    @location(1) arc_t: f32,
    @location(2) color_rgb: vec3<f32>,
    @location(3) flow_meta: vec2<f32>,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;
@group(0) @binding(1) var<storage, read> sab_nodes: array<SabNode, 65536>;
@group(0) @binding(2) var<storage, read> sab_arcs: array<SabArc, 16384>;
@group(0) @binding(3) var<storage, read> visible_arcs: array<VisibleArc, 16384>;

const ARC_SEGMENTS: u32 = 12u;
const PI: f32 = 3.14159265;
const EE_A1: f32 = 1.340264;
const EE_A2: f32 = -0.081106;
const EE_A3: f32 = 0.000893;
const EE_A4: f32 = 0.003796;
const EE_SQRT3: f32 = 1.7320508;
const EE_HALF_SQRT3: f32 = 0.8660254;
const EE_INV_MAX_X: f32 = 0.36946314;

fn decode_snorm16_pair(packed: u32) -> vec2<f32> {
    let lo_u = packed & 0xFFFFu;
    let hi_u = (packed >> 16u) & 0xFFFFu;
    let lo_i = select(i32(lo_u), i32(lo_u) - 65536, lo_u >= 32768u);
    let hi_i = select(i32(hi_u), i32(hi_u) - 65536, hi_u >= 32768u);
    return clamp(vec2<f32>(f32(lo_i), f32(hi_i)) / 32767.0, vec2<f32>(-1.0), vec2<f32>(1.0));
}

fn oct_to_sphere(packed: u32) -> vec3<f32> {
    var p = decode_snorm16_pair(packed);
    let pz = 1.0 - abs(p.x) - abs(p.y);
    if (pz < 0.0) {
        let sx = select(-1.0, 1.0, p.x >= 0.0);
        let sy = select(-1.0, 1.0, p.y >= 0.0);
        p = vec2<f32>((1.0 - abs(p.y)) * sx, (1.0 - abs(p.x)) * sy);
    }
    return normalize(vec3<f32>(p.x, p.y, pz));
}

fn sphere_to_equal_earth(s: vec3<f32>) -> vec3<f32> {
    let lat = asin(clamp(s.y, -1.0, 1.0));
    let lon = atan2(s.x, s.z);
    let sin_th = clamp(EE_HALF_SQRT3 * sin(lat), -1.0, 1.0);
    let th = asin(sin_th);
    let th2 = th * th;
    let th6 = th2 * th2 * th2;
    let th8 = th6 * th2;
    let denom = 3.0 * (EE_A1 + 3.0 * EE_A2 * th2 + 7.0 * EE_A3 * th6 + 9.0 * EE_A4 * th8);
    let x = (2.0 * EE_SQRT3 * lon * cos(th)) / denom;
    let y = th * (EE_A1 + EE_A2 * th2 + EE_A3 * th6 + EE_A4 * th8);
    return vec3<f32>(x * EE_INV_MAX_X * 1.65, y * EE_INV_MAX_X * 1.65, 0.0);
}

fn slerp_dir(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let cos_omega = clamp(dot(a, b), -0.9999, 0.9999);
    let omega = acos(cos_omega);
    let sin_omega = sin(omega);
    if (sin_omega < 0.001) {
        return normalize(mix(a, b, t));
    }
    let w0 = sin((1.0 - t) * omega) / sin_omega;
    let w1 = sin(t * omega) / sin_omega;
    return normalize(a * w0 + b * w1);
}

fn arc_world_point(a: vec3<f32>, b: vec3<f32>, t: f32, blend: f32) -> vec3<f32> {
    let d = slerp_dir(a, b, t);
    let ang = acos(clamp(dot(a, b), -1.0, 1.0));
    let lift = 1.0 + sin(t * PI) * min(ang * 0.11, 0.24);
    let p3d = d * lift;
    let p2d = sphere_to_equal_earth(d);
    return mix(p3d, vec3<f32>(p2d.x, p2d.y, 0.002), blend);
}

fn okabe_ito_arc_color(kind: u32) -> vec3<f32> {
    if (kind == 1u) {
        return vec3<f32>(0.337255, 0.705882, 0.913725);
    }
    if (kind == 2u) {
        return vec3<f32>(0.000000, 0.447059, 0.698039);
    }
    if (kind == 3u) {
        return vec3<f32>(0.800000, 0.474510, 0.654902);
    }
    if (kind == 4u) {
        return vec3<f32>(0.901961, 0.623529, 0.000000);
    }
    return vec3<f32>(0.000000, 0.619608, 0.450980);
}

@vertex
fn vs_arc(
    @builtin(vertex_index) vid: u32,
    @builtin(instance_index) iid: u32,
) -> VsOut {
    var out: VsOut;
    let vis = visible_arcs[iid];
    let arc = sab_arcs[vis.arc_idx];
    let a = oct_to_sphere(sab_nodes[vis.src_idx].oct_xy_packed);
    let b = oct_to_sphere(sab_nodes[vis.dst_idx].oct_xy_packed);
    let blend = clamp(u.camera_pos_and_blend.w, 0.0, 1.0);

    let seg = vid / 6u;
    let corner = vid % 6u;
    var seg_off = array<u32, 6>(0u, 1u, 0u, 1u, 1u, 0u);
    var side_arr = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);

    let t0 = f32(seg) / f32(ARC_SEGMENTS);
    let t1 = f32(seg + 1u) / f32(ARC_SEGMENTS);
    let t = select(t0, t1, seg_off[corner] == 1u);
    let side = side_arr[corner];

    let w0 = arc_world_point(a, b, t0, blend);
    let w1 = arc_world_point(a, b, t1, blend);
    let p_cur = select(w0, w1, seg_off[corner] == 1u);

    let c0 = u.view_proj * vec4<f32>(w0, 1.0);
    let c1 = u.view_proj * vec4<f32>(w1, 1.0);
    let clip = select(c0, c1, seg_off[corner] == 1u);

    let ndc0 = c0.xy / max(abs(c0.w), 0.0001);
    let ndc1 = c1.xy / max(abs(c1.w), 0.0001);
    let delta_ndc = ndc1 - ndc0;

    let wrap_cut = select(1.0, 0.0, blend > 0.5 && abs(delta_ndc.x) > 0.85);

    let vp = max(u.viewport_time_dpr.xy, vec2<f32>(1.0));
    let delta_px = delta_ndc * vp * 0.5;
    let len_px = max(length(delta_px), 0.0001);
    let normal_px = vec2<f32>(-delta_px.y, delta_px.x) / len_px;

    let load_norm = f32((arc.phase_and_load >> 16u) & 0xFFFFu) / 65535.0;
    let half_width_px = (1.1 + load_norm * 1.4) * u.viewport_time_dpr.w;
    let offset_ndc = (normal_px * side * half_width_px) / (vp * 0.5);

    out.pos = vec4<f32>(clip.xy + offset_ndc * clip.w, clip.z, clip.w);
    if (wrap_cut < 0.5) {
        out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    out.edge_v = side;
    out.arc_t = t;
    out.color_rgb = okabe_ito_arc_color(vis.arc_flags_kind & 0xFu);
    let phase = f32(arc.phase_and_load & 0xFFFFu) / 65535.0;
    let speed = 0.25 + (f32((arc.arc_flags_kind >> 16u) & 0xFFFFu) / 65535.0) * 1.25;
    out.flow_meta = vec2<f32>(phase + u.viewport_time_dpr.z * speed, load_norm);
    return out;
}

@fragment
fn fs_arc(in: VsOut) -> @location(0) vec4<f32> {
    let dist = abs(in.edge_v);
    let aa = max(fwidth(dist), 0.05);
    let core = 1.0 - smoothstep(0.65 - aa, 1.0, dist);
    let pulse_pos = fract(in.arc_t - in.flow_meta.x);
    let pulse = 0.55 + 0.45 * smoothstep(0.75, 1.0, pulse_pos);
    let alpha = core * (0.38 + 0.42 * in.flow_meta.y) * pulse;
    return vec4<f32>(in.color_rgb * pulse, alpha);
}
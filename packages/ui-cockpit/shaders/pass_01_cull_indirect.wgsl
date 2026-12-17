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

struct VisibleNode {
    clip_pos: vec4<f32>,
    node_idx: u32,
    metric_and_rep: u32,
    flags_role_expert: u32,
    rtt_and_thermal: u32,
}

struct VisibleArc {
    arc_idx: u32,
    src_idx: u32,
    dst_idx: u32,
    arc_flags_kind: u32,
}

struct DrawIndirectArgs {
    vertex_count: u32,
    instance_count: atomic<u32>,
    first_vertex: u32,
    first_instance: u32,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;
@group(0) @binding(1) var<storage, read> sab_nodes: array<SabNode, 65536>;
@group(0) @binding(2) var<storage, read> sab_arcs: array<SabArc, 16384>;
@group(0) @binding(3) var<storage, read_write> visible_nodes: array<VisibleNode, 65536>;
@group(0) @binding(4) var<storage, read_write> visible_arcs: array<VisibleArc, 16384>;
@group(0) @binding(5) var<storage, read_write> node_draw_args: DrawIndirectArgs;
@group(0) @binding(6) var<storage, read_write> arc_draw_args: DrawIndirectArgs;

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

fn project_surface_pos(s: vec3<f32>, blend: f32) -> vec3<f32> {
    let p2d = sphere_to_equal_earth(s);
    return mix(s, p2d, blend);
}

@compute @workgroup_size(1, 1, 1)
fn reset_indirect_args() {
    node_draw_args.vertex_count = 6u;
    atomicStore(&node_draw_args.instance_count, 0u);
    node_draw_args.first_vertex = 0u;
    node_draw_args.first_instance = 0u;

    arc_draw_args.vertex_count = 72u;
    atomicStore(&arc_draw_args.instance_count, 0u);
    arc_draw_args.first_vertex = 0u;
    arc_draw_args.first_instance = 0u;
}

@compute @workgroup_size(64, 1, 1)
fn cull_nodes(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let active_count = min(u32(u.counts_and_caps.x), 65536u);
    if (idx >= active_count) {
        return;
    }
    let node = sab_nodes[idx];
    let active_lens = u32(u.cursor_lens_hover.z) & 7u;
    let lens_bit = 1u << (active_lens + 8u);
    if ((node.flags_role_expert & lens_bit) == 0u && active_lens != 0u) {
        return;
    }

    let s = oct_to_sphere(node.oct_xy_packed);
    let blend = clamp(u.camera_pos_and_blend.w, 0.0, 1.0);
    if (blend < 0.85) {
        let cam_dir = normalize(u.camera_pos_and_blend.xyz);
        if (dot(s, cam_dir) < -0.18 * (1.0 - blend)) {
            return;
        }
    }

    let world = project_surface_pos(s, blend);
    let clip = u.view_proj * vec4<f32>(world, 1.0);
    if (clip.w <= 0.0001) {
        return;
    }
    let ndc = clip.xyz / clip.w;
    if (abs(ndc.x) > 1.08 || abs(ndc.y) > 1.08 || ndc.z < -0.05 || ndc.z > 1.05) {
        return;
    }

    let dst = atomicAdd(&node_draw_args.instance_count, 1u);
    if (dst < 65536u) {
        visible_nodes[dst] = VisibleNode(
            clip,
            idx,
            node.metric_and_rep,
            node.flags_role_expert,
            node.rtt_and_thermal,
        );
    }
}

@compute @workgroup_size(64, 1, 1)
fn cull_arcs(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let active_arcs = min(u32(u.counts_and_caps.y), 16384u);
    if (idx >= active_arcs) {
        return;
    }
    let arc = sab_arcs[idx];
    if ((arc.arc_flags_kind & 16u) == 0u) {
        return;
    }
    let active_lens = u32(u.cursor_lens_hover.z) & 7u;
    let lens_bit = 1u << (active_lens + 8u);
    if ((arc.arc_flags_kind & lens_bit) == 0u && active_lens != 0u) {
        return;
    }

    let src_idx = arc.src_dst_packed & 0xFFFFu;
    let dst_idx = (arc.src_dst_packed >> 16u) & 0xFFFFu;
    let active_nodes = min(u32(u.counts_and_caps.x), 65536u);
    if (src_idx >= active_nodes || dst_idx >= active_nodes || src_idx == dst_idx) {
        return;
    }

    let s0 = oct_to_sphere(sab_nodes[src_idx].oct_xy_packed);
    let s1 = oct_to_sphere(sab_nodes[dst_idx].oct_xy_packed);
    let blend = clamp(u.camera_pos_and_blend.w, 0.0, 1.0);
    if (blend < 0.85) {
        let cam_dir = normalize(u.camera_pos_and_blend.xyz);
        if (dot(s0, cam_dir) < -0.35 && dot(s1, cam_dir) < -0.35) {
            return;
        }
    }

    let slot = atomicAdd(&arc_draw_args.instance_count, 1u);
    if (slot < 16384u) {
        visible_arcs[slot] = VisibleArc(idx, src_idx, dst_idx, arc.arc_flags_kind);
    }
}
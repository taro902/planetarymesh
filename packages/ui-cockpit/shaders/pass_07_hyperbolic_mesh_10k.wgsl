struct HyperbolicUniforms {
    focus_xy: vec2<f32>,
    dt: f32,
    damping: f32,
    repulsion: f32,
    spring_k: f32,
    rest_len: f32,
    max_step: f32,
    node_count: u32,
    edge_count: u32,
    edge_cap: u32,
    tile_cap: u32,
}

struct HyperbolicNode {
    pos: vec2<f32>,
    vel: vec2<f32>,
    disk_xy: vec2<f32>,
    weight: f32,
    flags: u32,
}

struct HyperbolicEdge {
    src: u32,
    dst: u32,
    strength: f32,
    target_dist: f32,
}

@group(0) @binding(0) var<uniform> u: HyperbolicUniforms;

@group(1) @binding(0) var<storage, read> nodes_in: array<HyperbolicNode, 10000>;
@group(1) @binding(1) var<storage, read> edges: array<HyperbolicEdge>;
@group(1) @binding(2) var<storage, read_write> nodes_out: array<HyperbolicNode, 10000>;

var<workgroup> tile_pos: array<vec2<f32>, 64>;

const MAX_NODES: u32 = 10000u;
const WG_SIZE: u32 = 64u;
const MAX_TILES_PER_STEP: u32 = 16u;
const MAX_EDGES_PER_STEP: u32 = 64u;
const MAX_DISK_R: f32 = 0.9999;
const MAX_DISK_R2: f32 = 0.99980001;
const SAFE_EPS: f32 = 0.000001;
const MAX_FORCE: f32 = 64.0;

fn clamp_disk(p: vec2<f32>) -> vec2<f32> {
    let r2 = dot(p, p);
    if (r2 > MAX_DISK_R2) {
        let r = sqrt(max(r2, SAFE_EPS));
        return p * (MAX_DISK_R / r);
    }
    return p;
}

fn clamp_vec(v: vec2<f32>, max_mag: f32) -> vec2<f32> {
    let m2 = dot(v, v);
    let limit = max(max_mag, SAFE_EPS);
    if (m2 > limit * limit) {
        return v * (limit / sqrt(max(m2, SAFE_EPS)));
    }
    return v;
}

fn mobius_add(a_raw: vec2<f32>, b_raw: vec2<f32>) -> vec2<f32> {
    let a = clamp_disk(a_raw);
    let b = clamp_disk(b_raw);
    let ab = dot(a, b);
    let aa = dot(a, a);
    let bb = dot(b, b);
    let num = (1.0 + 2.0 * ab + bb) * a + (1.0 - aa) * b;
    let den = max(1.0 + 2.0 * ab + aa * bb, SAFE_EPS);
    return clamp_disk(num / den);
}

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let idx = gid.x;
    let node_count = min(u.node_count, MAX_NODES);
    let is_active = idx < node_count;

    var self_node = HyperbolicNode(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 0.0),
        1.0,
        0u,
    );
    if (is_active) {
        self_node = nodes_in[idx];
    }

    let my_pos = clamp_disk(self_node.pos);
    let my_vel = clamp_vec(self_node.vel, 16.0);
    let rep_scale = max(u.repulsion, 0.0);
    let conformal = max(1.0 - dot(my_pos, my_pos), 0.0002);
    var force = vec2<f32>(0.0, 0.0);

    let full_tiles = (node_count + WG_SIZE - 1u) / WG_SIZE;
    let cap_tiles = select(MAX_TILES_PER_STEP, min(u.tile_cap, MAX_TILES_PER_STEP), u.tile_cap > 0u);
    let tile_count = min(full_tiles, cap_tiles);

    for (var tile = 0u; tile < tile_count; tile = tile + 1u) {
        let load_idx = tile * WG_SIZE + lid;
        if (load_idx < node_count) {
            tile_pos[lid] = clamp_disk(nodes_in[load_idx].pos);
        } else {
            tile_pos[lid] = vec2<f32>(0.0, 0.0);
        }
        workgroupBarrier();

        let tile_base = tile * WG_SIZE;
        for (var j = 0u; j < WG_SIZE; j = j + 1u) {
            let other_idx = tile_base + j;
            if (is_active && other_idx < node_count && other_idx != idx) {
                let diff = my_pos - tile_pos[j];
                let d2 = dot(diff, diff);
                let inv_d = 1.0 / sqrt(max(d2, 0.0004));
                let mag = min(rep_scale / max(d2, 0.0004), MAX_FORCE);
                force = force + diff * (inv_d * mag * conformal);
            }
        }
        workgroupBarrier();
    }

    if (is_active) {
        let edge_total = arrayLength(&edges);
        let cap_edges = select(
            MAX_EDGES_PER_STEP,
            min(u.edge_cap, MAX_EDGES_PER_STEP),
            u.edge_cap > 0u,
        );
        let edge_limit = min(min(u.edge_count, edge_total), cap_edges);
        let spring_k = max(u.spring_k, 0.0);
        let base_rest = max(u.rest_len, 0.01);

        for (var e_idx = 0u; e_idx < edge_limit; e_idx = e_idx + 1u) {
            let edge = edges[e_idx];
            var neighbor_idx = MAX_NODES;
            if (edge.src == idx && edge.dst < node_count && edge.dst != idx) {
                neighbor_idx = edge.dst;
            } else if (edge.dst == idx && edge.src < node_count && edge.src != idx) {
                neighbor_idx = edge.src;
            }
            if (neighbor_idx < node_count) {
                let other_pos = clamp_disk(nodes_in[neighbor_idx].pos);
                let rel = other_pos - my_pos;
                let dist = sqrt(max(dot(rel, rel), SAFE_EPS));
                let rest = select(base_rest, max(edge.target_dist, 0.01), edge.target_dist > 0.0);
                let k = spring_k * max(edge.strength, 0.0);
                let pull = clamp((dist - rest) * k, -MAX_FORCE, MAX_FORCE);
                force = force + (rel / dist) * pull * conformal;
            }
        }

        let pinned = (self_node.flags & 1u) != 0u;
        var next_pos = my_pos;
        var next_vel = vec2<f32>(0.0, 0.0);
        if (!pinned) {
            let dt = clamp(u.dt, 0.0, 0.05);
            let damp = clamp(u.damping, 0.0, 1.0);
            let max_step = clamp(u.max_step, 0.0001, 0.25);
            let safe_force = clamp_vec(force, MAX_FORCE);
            let inv_w = 1.0 / max(self_node.weight, 0.1);
            let raw_vel = (my_vel + safe_force * (dt * inv_w)) * damp;
            let max_speed = max_step / max(dt, SAFE_EPS);
            next_vel = clamp_vec(raw_vel, max_speed);
            next_pos = clamp_disk(my_pos + next_vel * dt);
        }

        let disk_xy = mobius_add(-u.focus_xy, next_pos);
        nodes_out[idx] = HyperbolicNode(
            next_pos,
            next_vel,
            disk_xy,
            self_node.weight,
            self_node.flags,
        );
    }
}

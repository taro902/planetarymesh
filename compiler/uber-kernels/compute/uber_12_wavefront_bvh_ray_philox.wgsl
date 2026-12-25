struct RayParams {
  ray_count: u32,
  node_count: u32,
  philox_key0: u32,
  philox_key1: u32,
  bounce_depth: u32,
  _pad0: u32,
  _pad1: u32,
  _pad2: u32,
};

struct Ray {
  origin_tmin: vec4<f32>,
  dir_tmax: vec4<f32>,
};

struct BvhNode {
  aabb_min_left: vec4<f32>,
  aabb_max_right: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: RayParams;
@group(0) @binding(1) var<storage, read> in_rays: array<Ray>;
@group(0) @binding(2) var<storage, read> bvh_nodes: array<BvhNode>;
@group(0) @binding(3) var<storage, read_write> compacted_rays: array<Ray>;
@group(0) @binding(4) var<storage, read_write> compacted_count: atomic<u32>;

fn mul32_hi_lo(a: u32, b: u32) -> vec2<u32> {
  let a0 = a & 0xFFFFu;
  let a1 = a >> 16u;
  let b0 = b & 0xFFFFu;
  let b1 = b >> 16u;
  let p00 = a0 * b0;
  let p01 = a0 * b1;
  let p10 = a1 * b0;
  let p11 = a1 * b1;
  let mid1 = (p00 >> 16u) + (p01 & 0xFFFFu) + (p10 & 0xFFFFu);
  let lo = (p00 & 0xFFFFu) | ((mid1 & 0xFFFFu) << 16u);
  let hi = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid1 >> 16u);
  return vec2<u32>(lo, hi);
}

fn philox4x32_10(ctr_in: vec4<u32>, key_in: vec2<u32>) -> vec4<u32> {
  var c = ctr_in;
  var k = key_in;
  for (var r: u32 = 0u; r < 10u; r = r + 1u) {
    let p0 = mul32_hi_lo(0xD2511F53u, c.x);
    let p1 = mul32_hi_lo(0xCD9E8D57u, c.z);
    c = vec4<u32>(p1.y ^ c.y ^ k.x, p1.x, p0.y ^ c.w ^ k.y, p0.x);
    k.x = k.x + 0x9E3779B9u;
    k.y = k.y + 0xBB67AE85u;
  }
  return c;
}

fn intersect_aabb(origin: vec3<f32>, inv_dir: vec3<f32>, bmin: vec3<f32>, bmax: vec3<f32>, tmin: f32, tmax: f32) -> bool {
  let t0 = (bmin - origin) * inv_dir;
  let t1 = (bmax - origin) * inv_dir;
  let t_enter = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), max(min(t0.z, t1.z), tmin));
  let t_exit = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), min(max(t0.z, t1.z), tmax));
  return t_exit >= t_enter;
}

@compute @workgroup_size(128u, 1u, 1u)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.ray_count || params.node_count == 0u) {
    return;
  }

  let ray = in_rays[idx];
  let orig = ray.origin_tmin.xyz;
  let dir = ray.dir_tmax.xyz;
  let inv_dir = vec3<f32>(
    select(1e9, 1.0 / dir.x, abs(dir.x) > 1e-8),
    select(1e9, 1.0 / dir.y, abs(dir.y) > 1e-8),
    select(1e9, 1.0 / dir.z, abs(dir.z) > 1e-8)
  );

  let root = bvh_nodes[0];
  let hit = intersect_aabb(orig, inv_dir, root.aabb_min_left.xyz, root.aabb_max_right.xyz, ray.origin_tmin.w, ray.dir_tmax.w);
  if (hit) {
    let rnd = philox4x32_10(vec4<u32>(idx, params.bounce_depth, 0u, 1u), vec2<u32>(params.philox_key0, params.philox_key1));
    let u0 = f32(rnd.x >> 8u) * 5.960464477539063e-8;
    let u1 = f32(rnd.y >> 8u) * 5.960464477539063e-8;
    let u2 = f32(rnd.z >> 8u) * 5.960464477539063e-8;
    let jitter = normalize(dir + vec3<f32>(u0 - 0.5, u1 - 0.5, u2 - 0.5) * 0.25);
    let slot = atomicAdd(&compacted_count, 1u);
    if (slot < arrayLength(&compacted_rays)) {
      compacted_rays[slot] = Ray(
        vec4<f32>(orig + dir * 0.001, 0.0001),
        vec4<f32>(jitter, ray.dir_tmax.w)
      );
    }
  }
}
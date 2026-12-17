struct CockpitUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos_and_blend: vec4<f32>,
    viewport_time_dpr: vec4<f32>,
    cursor_lens_hover: vec4<f32>,
    counts_and_caps: vec4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@group(0) @binding(0) var<uniform> u: CockpitUniforms;

const PI: f32 = 3.14159265;
const EE_A1: f32 = 1.340264;
const EE_A2: f32 = -0.081106;
const EE_A3: f32 = 0.000893;
const EE_A4: f32 = 0.003796;
const EE_SQRT3: f32 = 1.7320508;
const EE_INV_HALF_SQRT3: f32 = 1.1547005;
const EE_MAX_X: f32 = 2.706630;
const EE_MAX_Y: f32 = 1.317363;

const COL_BG: vec3<f32> = vec3<f32>(0.035294, 0.043137, 0.054902);
const COL_SURFACE: vec3<f32> = vec3<f32>(0.062745, 0.078431, 0.101961);
const COL_GRID: vec3<f32> = vec3<f32>(0.121569, 0.152941, 0.200000);
const COL_EQUATOR: vec3<f32> = vec3<f32>(0.215686, 0.278431, 0.364706);

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VsOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pts[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.999, 1.0);
    out.ndc = p;
    return out;
}

fn equal_earth_inverse(xy_scaled: vec2<f32>) -> vec3<f32> {
    let x = xy_scaled.x * (EE_MAX_X / 1.65);
    let y = xy_scaled.y * (EE_MAX_X / 1.65);
    let valid_y = select(0.0, 1.0, abs(y) <= EE_MAX_Y);
    var th = clamp(y / EE_A1, -1.0471975, 1.0471975);
    for (var iter: u32 = 0u; iter < 4u; iter = iter + 1u) {
        let th2 = th * th;
        let th6 = th2 * th2 * th2;
        let th8 = th6 * th2;
        let f = th * (EE_A1 + EE_A2 * th2 + EE_A3 * th6 + EE_A4 * th8) - y;
        let df = EE_A1 + 3.0 * EE_A2 * th2 + 7.0 * EE_A3 * th6 + 9.0 * EE_A4 * th8;
        th = clamp(th - f / max(df, 0.001), -1.0471975, 1.0471975);
    }
    let th2 = th * th;
    let th6 = th2 * th2 * th2;
    let th8 = th6 * th2;
    let df = EE_A1 + 3.0 * EE_A2 * th2 + 7.0 * EE_A3 * th6 + 9.0 * EE_A4 * th8;
    let sin_lat = clamp(sin(th) * EE_INV_HALF_SQRT3, -1.0, 1.0);
    let lat = asin(sin_lat);
    let lon = (3.0 * x * df) / max(2.0 * EE_SQRT3 * cos(th), 0.0005);
    let valid_lon = select(0.0, 1.0, abs(lon) <= PI);
    return vec3<f32>(lat, lon, valid_y * valid_lon);
}

fn ray_sphere_latlon(ndc: vec2<f32>) -> vec4<f32> {
    let near_h = u.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let far_h = u.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let ro = near_h.xyz / max(abs(near_h.w), 0.00001);
    let rf = far_h.xyz / max(abs(far_h.w), 0.00001);
    let rd = normalize(rf - ro);

    let b = dot(ro, rd);
    let c = dot(ro, ro) - 1.0;
    let disc = b * b - c;
    let hit = select(0.0, 1.0, disc >= 0.0);
    let t = max(-b - sqrt(max(disc, 0.0)), 0.0);
    let p = normalize(ro + rd * t);
    let lat = asin(clamp(p.y, -1.0, 1.0));
    let lon = atan2(p.x, p.z);
    let ndotv = clamp(dot(p, -rd), 0.0, 1.0);
    return vec4<f32>(lat, lon, hit, ndotv);
}

fn grid_mask(coord_rad: f32, step_deg: f32, fw_rad: f32) -> f32 {
    let step_rad = step_deg * (PI / 180.0);
    let scaled = coord_rad / step_rad;
    let dist = abs(fract(scaled + 0.5) - 0.5);
    let w = max(fw_rad / step_rad, 0.002);
    return 1.0 - smoothstep(0.0, w * 1.25, dist);
}

@fragment
fn fs_globe_projection(in: VsOut) -> @location(0) vec4<f32> {
    let blend = clamp(u.camera_pos_and_blend.w, 0.0, 1.0);

    let sp = ray_sphere_latlon(in.ndc);
    let near_p = u.inv_view_proj * vec4<f32>(in.ndc, 0.0, 1.0);
    let far_p = u.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let ro2 = near_p.xyz / max(abs(near_p.w), 0.00001);
    let rd2 = normalize(far_p.xyz / max(abs(far_p.w), 0.00001) - ro2);
    let t_plane = -ro2.z / select(rd2.z, 0.0001, abs(rd2.z) < 0.0001);
    let plane_xy = ro2.xy + rd2.xy * t_plane;
    let ee = equal_earth_inverse(plane_xy);

    let lat = mix(sp.x, ee.x, blend);
    let lon = mix(sp.y, ee.y, blend);
    let hit = mix(sp.z, ee.z, blend);
    let limb_shade = mix(0.84 + 0.16 * sp.w, 1.0, blend);

    let fw_lat = fwidth(lat);
    let fw_lon = min(fwidth(lon), 0.25);

    let g_lat = grid_mask(lat, 15.0, fw_lat);
    let g_lon = grid_mask(lon, 15.0, fw_lon);
    let eq_line = 1.0 - smoothstep(0.0, max(fw_lat * 1.4, 0.004), abs(lat));
    let prime_line = 1.0 - smoothstep(0.0, max(fw_lon * 1.4, 0.004), abs(lon));
    let graticule = max(g_lat, g_lon);
    let major_axis = max(eq_line, prime_line);

    let sphere_rim = (1.0 - smoothstep(0.02, 0.16, sp.w)) * sp.z * (1.0 - blend);
    var surface = COL_SURFACE * limb_shade;
    surface = mix(surface, COL_GRID, graticule * 0.65);
    surface = mix(surface, COL_EQUATOR, major_axis * 0.72);
    surface = mix(surface, COL_EQUATOR, sphere_rim * 0.85);

    let final_col = mix(COL_BG, surface, clamp(hit, 0.0, 1.0));
    return vec4<f32>(final_col, 1.0);
}
struct Rns4GemmParams {
    m: u32,
    n: u32,
    k: u32,
    num_tiles: u32,
};

@group(0) @binding(0) var<uniform> params: Rns4GemmParams;
@group(0) @binding(1) var<storage, read> mat_a_rns4: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> mat_b_rns4: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read_write> mat_c_rns4: array<vec4<u32>>;

var<workgroup> tile_a: array<vec4<u32>, 128>;
var<workgroup> tile_b: array<vec4<u32>, 128>;

const P4: vec4<u32> = vec4<u32>(251u, 241u, 239u, 233u);

fn swizzle_col_tk32(row: u32, col_v4: u32) -> u32 {
    return col_v4 ^ (row & 7u);
}

@compute @workgroup_size(8, 8, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let row: u32 = gid.y;
    let col: u32 = gid.x;
    let lrow: u32 = lid.y;
    let lcol: u32 = lid.x;

    var acc: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);
    let num_tiles: u32 = params.num_tiles;

    for (var tile: u32 = 0u; tile < num_tiles; tile = tile + 1u) {
        let k_base: u32 = tile * 8u;
        let swz_a: u32 = swizzle_col_tk32(lrow, lcol);
        let swz_b: u32 = swizzle_col_tk32(lcol, lrow);

        if (row < params.m && (k_base + lcol) < params.k) {
            tile_a[lrow * 8u + swz_a] = mat_a_rns4[row * params.k + (k_base + lcol)] % P4;
        } else {
            tile_a[lrow * 8u + swz_a] = vec4<u32>(0u, 0u, 0u, 0u);
        }

        if ((k_base + lrow) < params.k && col < params.n) {
            tile_b[lcol * 8u + swz_b] = mat_b_rns4[(k_base + lrow) * params.n + col] % P4;
        } else {
            tile_b[lcol * 8u + swz_b] = vec4<u32>(0u, 0u, 0u, 0u);
        }

        workgroupBarrier();

        for (var kk: u32 = 0u; kk < 8u; kk = kk + 1u) {
            let va: vec4<u32> = tile_a[lrow * 8u + swizzle_col_tk32(lrow, kk)];
            let vb: vec4<u32> = tile_b[lcol * 8u + swizzle_col_tk32(lcol, kk)];
            acc = acc + (va * vb);
        }
        acc = acc % P4;

        workgroupBarrier();
    }

    if (row < params.m && col < params.n) {
        mat_c_rns4[row * params.n + col] = acc;
    }
}
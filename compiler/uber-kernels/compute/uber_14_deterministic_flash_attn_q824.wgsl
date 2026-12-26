struct FlashAttnQ824Params {
    seq_len: u32,
    head_dim: u32,
    inv_sqrt_d_q824: i32,
    reserved: u32,
};

@group(0) @binding(0) var<uniform> params: FlashAttnQ824Params;
@group(0) @binding(1) var<storage, read> q_buf: array<i32>;
@group(0) @binding(2) var<storage, read> k_buf: array<i32>;
@group(0) @binding(3) var<storage, read> v_buf: array<i32>;
@group(0) @binding(4) var<storage, read_write> out_buf: array<i32>;

const LOG2_E_Q824: i32 = 24204406i;
const EXP2_C0: i32 = 16777214i;
const EXP2_C1: i32 = 11629207i;
const EXP2_C2: i32 = 4028876i;
const EXP2_C3: i32 = 937280i;
const EXP2_C4: i32 = 150036i;
const EXP2_C5: i32 = 31817i;
const MASK24: u32 = 0x00FFFFFFu;

fn mul_u32_u64(a: u32, b: u32) -> vec2<u32> {
    let al: u32 = a & 0xFFFFu;
    let ah: u32 = a >> 16u;
    let bl: u32 = b & 0xFFFFu;
    let bh: u32 = b >> 16u;
    let p0: u32 = al * bl;
    let p1: u32 = al * bh;
    let p2: u32 = ah * bl;
    let p3: u32 = ah * bh;
    let mid: u32 = (p0 >> 16u) + (p1 & 0xFFFFu) + (p2 & 0xFFFFu);
    let lo: u32 = (p0 & 0xFFFFu) | ((mid & 0xFFFFu) << 16u);
    let hi: u32 = p3 + (p1 >> 16u) + (p2 >> 16u) + (mid >> 16u);
    return vec2<u32>(lo, hi);
}

fn abs_i32_to_u32(x: i32) -> u32 {
    let ux: u32 = bitcast<u32>(x);
    return select(ux, 0u - ux, x < 0i);
}

fn q824_mul(a: i32, b: i32) -> i32 {
    let neg: bool = (a < 0i) != (b < 0i);
    let ua: u32 = abs_i32_to_u32(a);
    let ub: u32 = abs_i32_to_u32(b);
    let prod: vec2<u32> = mul_u32_u64(ua, ub);
    let mag: u32 = (prod.y << 8u) | (prod.x >> 24u);
    let signed_u: u32 = select(mag, 0u - mag, neg);
    return bitcast<i32>(signed_u);
}

fn s72_from_i32(x: i32) -> vec3<u32> {
    let ux: u32 = bitcast<u32>(x);
    let b0: u32 = ux & MASK24;
    let sign_ext: u32 = select(0u, 0x00FFFF00u, x < 0i);
    let b1: u32 = (ux >> 24u) | sign_ext;
    let b2: u32 = select(0u, MASK24, x < 0i);
    return vec3<u32>(b0, b1 & MASK24, b2);
}

fn s72_add(a: vec3<u32>, b: vec3<u32>) -> vec3<u32> {
    let s0: u32 = a.x + b.x;
    let b0: u32 = s0 & MASK24;
    let s1: u32 = a.y + b.y + (s0 >> 24u);
    let b1: u32 = s1 & MASK24;
    let s2: u32 = a.z + b.z + (s1 >> 24u);
    let b2: u32 = s2 & MASK24;
    return vec3<u32>(b0, b1, b2);
}

fn s72_shr1(v: vec3<u32>) -> vec3<u32> {
    let b0: u32 = (v.x >> 1u) | ((v.y & 1u) << 23u);
    let b1: u32 = (v.y >> 1u) | ((v.z & 1u) << 23u);
    let b2: u32 = v.z >> 1u;
    return vec3<u32>(b0, b1, b2);
}

fn eval_exp2_nonpos_q824(u: i32) -> i32 {
    if (u >= 0i) {
        return EXP2_C0;
    }
    let floor_int: i32 = u >> 24u;
    let neg_shift: i32 = -floor_int;
    if (neg_shift >= 30i) {
        return 0i;
    }
    let frac: i32 = u - (floor_int << 24u);
    var acc: i32 = EXP2_C5;
    acc = EXP2_C4 + q824_mul(acc, frac);
    acc = EXP2_C3 + q824_mul(acc, frac);
    acc = EXP2_C2 + q824_mul(acc, frac);
    acc = EXP2_C1 + q824_mul(acc, frac);
    acc = EXP2_C0 + q824_mul(acc, frac);
    return acc >> u32(neg_shift);
}

fn ceil_exp24(x: i32) -> i32 {
    if (x >= 0i) {
        return (x + 16777215i) >> 24u;
    }
    return -((-x) >> 24u);
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let d_out: u32 = gid.x;
    let hd: u32 = params.head_dim;
    let sl: u32 = params.seq_len;
    if (d_out >= hd || sl == 0u) {
        return;
    }

    var max_exp: i32 = -2147483647i;
    for (var t: u32 = 0u; t < sl; t = t + 1u) {
        var dot: i32 = 0i;
        let base: u32 = t * hd;
        for (var d: u32 = 0u; d < hd; d = d + 1u) {
            dot = dot + q824_mul(q_buf[d], k_buf[base + d]);
        }
        let sc: i32 = q824_mul(dot, params.inv_sqrt_d_q824);
        let lg: i32 = q824_mul(sc, LOG2_E_Q824);
        let e: i32 = ceil_exp24(lg);
        if (e > max_exp) {
            max_exp = e;
        }
    }

    let max_log2: i32 = max_exp << 24u;
    var denom_acc: vec3<u32> = vec3<u32>(0u, 0u, 0u);
    var num_acc: vec3<u32> = vec3<u32>(0u, 0u, 0u);

    for (var t: u32 = 0u; t < sl; t = t + 1u) {
        var dot: i32 = 0i;
        let base: u32 = t * hd;
        for (var d: u32 = 0u; d < hd; d = d + 1u) {
            dot = dot + q824_mul(q_buf[d], k_buf[base + d]);
        }
        let sc: i32 = q824_mul(dot, params.inv_sqrt_d_q824);
        let lg: i32 = q824_mul(sc, LOG2_E_Q824);
        let w: i32 = eval_exp2_nonpos_q824(lg - max_log2);
        denom_acc = s72_add(denom_acc, s72_from_i32(w));
        let wv: i32 = q824_mul(w, v_buf[base + d_out]);
        num_acc = s72_add(num_acc, s72_from_i32(wv));
    }

    let neg_n: bool = (num_acc.z & 0x00800000u) != 0u;
    var unum72: vec3<u32> = num_acc;
    if (neg_n) {
        unum72 = s72_add(
            vec3<u32>((~num_acc.x) & MASK24, (~num_acc.y) & MASK24, (~num_acc.z) & MASK24),
            vec3<u32>(1u, 0u, 0u)
        );
    }
    var uden72: vec3<u32> = denom_acc;
    while (uden72.z != 0u || (uden72.y >> 7u) != 0u || unum72.z != 0u || (unum72.y >> 7u) != 0u) {
        uden72 = s72_shr1(uden72);
        unum72 = s72_shr1(unum72);
    }
    let uden: u32 = uden72.x | ((uden72.y & 0xFFu) << 24u);
    let unum: u32 = unum72.x | ((unum72.y & 0xFFu) << 24u);
    if (uden > 0u) {
        let q_hi: u32 = (unum / uden) << 24u;
        var r_cur: u32 = unum % uden;
        var q_lo: u32 = 0u;
        for (var b: u32 = 0u; b < 24u; b = b + 1u) {
            let carry: u32 = r_cur >> 31u;
            r_cur = r_cur << 1u;
            q_lo = q_lo << 1u;
            if (carry != 0u || r_cur >= uden) {
                r_cur = r_cur - uden;
                q_lo = q_lo | 1u;
            }
        }
        let mag: u32 = q_hi + q_lo;
        out_buf[d_out] = bitcast<i32>(select(mag, 0u - mag, neg_n));
    } else {
        out_buf[d_out] = 0i;
    }
}
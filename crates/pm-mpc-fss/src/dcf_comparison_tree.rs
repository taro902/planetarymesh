use crate::MpcFssError;

pub const P61: u64 = (1u64 << 61) - 1;
pub const DCF_DEPTH: usize = 14;
pub const DCF_DOMAIN_SIZE: u16 = 1u16 << DCF_DEPTH;

const BLAKE3_IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const BLAKE3_MSG_PERM: [usize; 16] = [
    2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];

const BLAKE3_FLAGS_SINGLE_ROOT: u32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fp61Ext2 {
    pub c0: u64,
    pub c1: u64,
}

impl Fp61Ext2 {
    pub const fn zero() -> Self {
        Self { c0: 0, c1: 0 }
    }

    pub const fn new(c0: u64, c1: u64) -> Self {
        Self {
            c0: c0 % P61,
            c1: c1 % P61,
        }
    }

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            c0: fp61_add(self.c0, rhs.c0),
            c1: fp61_add(self.c1, rhs.c1),
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            c0: fp61_sub(self.c0, rhs.c0),
            c1: fp61_sub(self.c1, rhs.c1),
        }
    }

    pub const fn scale_fp(self, scalar: u64) -> Self {
        Self {
            c0: fp61_mul(self.c0, scalar),
            c1: fp61_mul(self.c1, scalar),
        }
    }

    pub const fn mul(self, rhs: Self) -> Self {
        let ac = fp61_mul(self.c0, rhs.c0);
        let bd = fp61_mul(self.c1, rhs.c1);
        let ad = fp61_mul(self.c0, rhs.c1);
        let bc = fp61_mul(self.c1, rhs.c0);
        Self {
            c0: fp61_sub(ac, bd),
            c1: fp61_add(ad, bc),
        }
    }
}

#[inline]
pub fn ct_mask_u64(bit: u8) -> u64 {
    core::hint::black_box(0u64.wrapping_sub(u64::from(bit & 1)))
}

#[inline]
pub fn ct_select_u64(bit: u8, when_zero: u64, when_one: u64) -> u64 {
    let mask = ct_mask_u64(bit);
    (when_zero & !mask) | (when_one & mask)
}

#[inline]
pub fn ct_select_u32(bit: u8, when_zero: u32, when_one: u32) -> u32 {
    let mask = ct_mask_u64(bit) as u32;
    (when_zero & !mask) | (when_one & mask)
}

#[inline]
pub fn ct_select_u8(bit: u8, when_zero: u8, when_one: u8) -> u8 {
    let mask = ct_mask_u64(bit) as u8;
    (when_zero & !mask) | (when_one & mask)
}

#[inline]
pub fn ct_select_seed4(bit: u8, when_zero: [u32; 4], when_one: [u32; 4]) -> [u32; 4] {
    let mask = ct_mask_u64(bit) as u32;
    let nmask = !mask;
    [
        (when_zero[0] & nmask) | (when_one[0] & mask),
        (when_zero[1] & nmask) | (when_one[1] & mask),
        (when_zero[2] & nmask) | (when_one[2] & mask),
        (when_zero[3] & nmask) | (when_one[3] & mask),
    ]
}

pub const fn fp61_add(a: u64, b: u64) -> u64 {
    let s = (a % P61) + (b % P61);
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

pub const fn fp61_neg(a: u64) -> u64 {
    let r = a % P61;
    let non_zero_mask = 0u64.wrapping_sub((r != 0) as u64);
    (P61 - r) & non_zero_mask
}

pub const fn fp61_sub(a: u64, b: u64) -> u64 {
    fp61_add(a % P61, fp61_neg(b))
}

pub const fn fp61_mul(a: u64, b: u64) -> u64 {
    let prod = ((a % P61) as u128) * ((b % P61) as u128);
    let lo = (prod as u64) & P61;
    let hi = (prod >> 61) as u64;
    let s = lo + hi;
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

pub const fn fp61_signed(sign_bit: u8, val: u64) -> u64 {
    let pos = val % P61;
    let neg = fp61_neg(pos);
    let mask = 0u64.wrapping_sub((sign_bit & 1) as u64);
    (pos & !mask) | (neg & mask)
}

fn b3_g(va: u32, vb: u32, vc: u32, vd: u32, mx: u32, my: u32) -> (u32, u32, u32, u32) {
    let mut a = va.wrapping_add(vb).wrapping_add(mx);
    let mut d = (vd ^ a).rotate_right(16);
    let mut c = vc.wrapping_add(d);
    let mut b = (vb ^ c).rotate_right(12);
    a = a.wrapping_add(b).wrapping_add(my);
    d = (d ^ a).rotate_right(8);
    c = c.wrapping_add(d);
    b = (b ^ c).rotate_right(7);
    (a, b, c, d)
}

pub fn blake3_xof64(block: [u32; 16], counter_lo: u32, block_len: u32) -> [u32; 16] {
    let mut s = [
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        BLAKE3_IV[4],
        BLAKE3_IV[5],
        BLAKE3_IV[6],
        BLAKE3_IV[7],
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter_lo,
        0,
        block_len,
        BLAKE3_FLAGS_SINGLE_ROOT,
    ];
    let mut m = block;
    for r in 0..7usize {
        let r0 = b3_g(s[0], s[4], s[8], s[12], m[0], m[1]);
        s[0] = r0.0;
        s[4] = r0.1;
        s[8] = r0.2;
        s[12] = r0.3;
        let r1 = b3_g(s[1], s[5], s[9], s[13], m[2], m[3]);
        s[1] = r1.0;
        s[5] = r1.1;
        s[9] = r1.2;
        s[13] = r1.3;
        let r2 = b3_g(s[2], s[6], s[10], s[14], m[4], m[5]);
        s[2] = r2.0;
        s[6] = r2.1;
        s[10] = r2.2;
        s[14] = r2.3;
        let r3 = b3_g(s[3], s[7], s[11], s[15], m[6], m[7]);
        s[3] = r3.0;
        s[7] = r3.1;
        s[11] = r3.2;
        s[15] = r3.3;

        let r4 = b3_g(s[0], s[5], s[10], s[15], m[8], m[9]);
        s[0] = r4.0;
        s[5] = r4.1;
        s[10] = r4.2;
        s[15] = r4.3;
        let r5 = b3_g(s[1], s[6], s[11], s[12], m[10], m[11]);
        s[1] = r5.0;
        s[6] = r5.1;
        s[11] = r5.2;
        s[12] = r5.3;
        let r6 = b3_g(s[2], s[7], s[8], s[13], m[12], m[13]);
        s[2] = r6.0;
        s[7] = r6.1;
        s[8] = r6.2;
        s[13] = r6.3;
        let r7 = b3_g(s[3], s[4], s[9], s[14], m[14], m[15]);
        s[3] = r7.0;
        s[4] = r7.1;
        s[9] = r7.2;
        s[14] = r7.3;

        if r < 6 {
            let mut next = [0u32; 16];
            for (dst, &idx) in next.iter_mut().zip(BLAKE3_MSG_PERM.iter()) {
                *dst = m[idx];
            }
            m = next;
        }
    }
    let mut out = [0u32; 16];
    for i in 0..8usize {
        out[i] = s[i] ^ s[i + 8];
        out[i + 8] = s[i + 8] ^ BLAKE3_IV[i];
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PrgBranch {
    seed: [u32; 4],
    ctrl: u8,
    val: u64,
}

fn prg_expand_128(seed: [u32; 4]) -> (PrgBranch, PrgBranch) {
    let mut block = [0u32; 16];
    block[0] = seed[0];
    block[1] = seed[1];
    block[2] = seed[2];
    block[3] = seed[3];
    let w = blake3_xof64(block, 0, 16);
    let left = PrgBranch {
        seed: [w[0], w[1], w[2], w[3]],
        ctrl: (w[4] & 1) as u8,
        val: (u64::from(w[5]) | (u64::from(w[6]) << 32)) % P61,
    };
    let right = PrgBranch {
        seed: [w[8], w[9], w[10], w[11]],
        ctrl: (w[12] & 1) as u8,
        val: (u64::from(w[13]) | (u64::from(w[14]) << 32)) % P61,
    };
    (left, right)
}

fn convert_leaf_fp61(seed: [u32; 4]) -> u64 {
    let mut block = [0u32; 16];
    block[0] = seed[0];
    block[1] = seed[1];
    block[2] = seed[2];
    block[3] = seed[3];
    let w = blake3_xof64(block, 1, 16);
    (u64::from(w[0]) | (u64::from(w[1]) << 32)) % P61
}

const fn xor_seed(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [a[0] ^ b[0], a[1] ^ b[1], a[2] ^ b[2], a[3] ^ b[3]]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcfCorrectionWord {
    pub s_cw: [u32; 4],
    pub v_cw: u64,
    pub t_cw_l: u8,
    pub t_cw_r: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcfKey {
    pub party: u8,
    pub root_seed: [u32; 4],
    pub cws: [DcfCorrectionWord; DCF_DEPTH],
    pub cw_final: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticatedDcfKey {
    pub val_key: DcfKey,
    pub mac_c0_key: DcfKey,
    pub mac_c1_key: DcfKey,
}

#[inline]
fn ct_select_branch(bit: u8, when_zero: PrgBranch, when_one: PrgBranch) -> PrgBranch {
    PrgBranch {
        seed: ct_select_seed4(bit, when_zero.seed, when_one.seed),
        ctrl: ct_select_u8(bit, when_zero.ctrl, when_one.ctrl),
        val: ct_select_u64(bit, when_zero.val, when_one.val),
    }
}

pub fn dcf_gen(
    alpha: u16,
    beta: u64,
    seed0: [u32; 4],
    seed1: [u32; 4],
) -> Result<(DcfKey, DcfKey), MpcFssError> {
    if alpha >= DCF_DOMAIN_SIZE {
        return Err(MpcFssError::DomainOutOfRange);
    }
    if beta >= P61 {
        return Err(MpcFssError::NonCanonicalFieldElement);
    }

    let mut s0 = seed0;
    let mut s1 = seed1;
    let mut t0: u8 = 0;
    let mut t1: u8 = 1;
    let mut v_alpha: u64 = 0;
    let mut cws = [DcfCorrectionWord {
        s_cw: [0; 4],
        v_cw: 0,
        t_cw_l: 0,
        t_cw_r: 0,
    }; DCF_DEPTH];

    for (level, cw_slot) in cws.iter_mut().enumerate() {
        let shift = DCF_DEPTH - 1 - level;
        let alpha_bit = ((alpha >> shift) & 1) as u8;
        let (l0, r0) = prg_expand_128(s0);
        let (l1, r1) = prg_expand_128(s1);

        let k0 = ct_select_branch(alpha_bit, l0, r0);
        let k1 = ct_select_branch(alpha_bit, l1, r1);
        let lose0 = ct_select_branch(alpha_bit, r0, l0);
        let lose1 = ct_select_branch(alpha_bit, r1, l1);
        let target_lose = ct_select_u64(alpha_bit, 0, beta);

        let s_cw = xor_seed(lose0.seed, lose1.seed);
        let diff = fp61_add(
            fp61_sub(fp61_sub(lose1.val, lose0.val), v_alpha),
            target_lose,
        );
        let v_cw = fp61_signed(t1, diff);
        v_alpha = fp61_add(
            v_alpha,
            fp61_add(fp61_sub(k0.val, k1.val), fp61_signed(t1, v_cw)),
        );

        let t_cw_l = l0.ctrl ^ l1.ctrl ^ alpha_bit ^ 1;
        let t_cw_r = r0.ctrl ^ r1.ctrl ^ alpha_bit;
        *cw_slot = DcfCorrectionWord {
            s_cw,
            v_cw,
            t_cw_l,
            t_cw_r,
        };

        let t_cw_keep = ct_select_u8(alpha_bit, t_cw_l, t_cw_r);
        s0 = ct_select_seed4(t0, k0.seed, xor_seed(k0.seed, s_cw));
        s1 = ct_select_seed4(t1, k1.seed, xor_seed(k1.seed, s_cw));
        t0 = k0.ctrl ^ (t0 & t_cw_keep);
        t1 = k1.ctrl ^ (t1 & t_cw_keep);
    }

    let cw_final = fp61_signed(
        t1,
        fp61_sub(
            fp61_sub(convert_leaf_fp61(s1), convert_leaf_fp61(s0)),
            v_alpha,
        ),
    );
    Ok((
        DcfKey {
            party: 0,
            root_seed: seed0,
            cws,
            cw_final,
        },
        DcfKey {
            party: 1,
            root_seed: seed1,
            cws,
            cw_final,
        },
    ))
}

pub fn dcf_eval(key: &DcfKey, x: u16) -> Result<u64, MpcFssError> {
    if key.party > 1 {
        return Err(MpcFssError::InvalidPartyId);
    }
    if x >= DCF_DOMAIN_SIZE {
        return Err(MpcFssError::DomainOutOfRange);
    }
    let mut s = key.root_seed;
    let mut t = key.party;
    let mut v_acc: u64 = 0;

    for (level, cw) in key.cws.iter().enumerate() {
        let shift = DCF_DEPTH - 1 - level;
        let x_bit = ((x >> shift) & 1) as u8;
        let (l, r) = prg_expand_128(s);
        let branch = ct_select_branch(x_bit, l, r);
        let t_cw = ct_select_u8(x_bit, cw.t_cw_l, cw.t_cw_r);
        let term = ct_select_u64(t, branch.val, fp61_add(branch.val, cw.v_cw));
        v_acc = fp61_add(v_acc, fp61_signed(key.party, term));
        s = ct_select_seed4(t, branch.seed, xor_seed(branch.seed, cw.s_cw));
        t = branch.ctrl ^ (t & t_cw);
    }

    let leaf = convert_leaf_fp61(s);
    let final_term = ct_select_u64(t, leaf, fp61_add(leaf, key.cw_final));
    Ok(fp61_add(v_acc, fp61_signed(key.party, final_term)))
}

fn derive_subseed(seed: [u32; 4], domain_tag: u32) -> [u32; 4] {
    let mut block = [0u32; 16];
    block[0] = seed[0];
    block[1] = seed[1];
    block[2] = seed[2];
    block[3] = seed[3];
    block[4] = domain_tag;
    let w = blake3_xof64(block, domain_tag, 20);
    [w[0], w[1], w[2], w[3]]
}

pub fn dcf_gen_authenticated(
    alpha: u16,
    beta: u64,
    mac_key: Fp61Ext2,
    seed0: [u32; 4],
    seed1: [u32; 4],
) -> Result<(AuthenticatedDcfKey, AuthenticatedDcfKey), MpcFssError> {
    let mac = mac_key.scale_fp(beta);
    let (v0, v1) = dcf_gen(alpha, beta, derive_subseed(seed0, 1), derive_subseed(seed1, 1))?;
    let (m0_0, m0_1) = dcf_gen(alpha, mac.c0, derive_subseed(seed0, 2), derive_subseed(seed1, 2))?;
    let (m1_0, m1_1) = dcf_gen(alpha, mac.c1, derive_subseed(seed0, 3), derive_subseed(seed1, 3))?;
    Ok((
        AuthenticatedDcfKey {
            val_key: v0,
            mac_c0_key: m0_0,
            mac_c1_key: m1_0,
        },
        AuthenticatedDcfKey {
            val_key: v1,
            mac_c0_key: m0_1,
            mac_c1_key: m1_1,
        },
    ))
}

pub fn dcf_eval_authenticated(
    key: &AuthenticatedDcfKey,
    x: u16,
) -> Result<(u64, Fp61Ext2), MpcFssError> {
    let val = dcf_eval(&key.val_key, x)?;
    let c0 = dcf_eval(&key.mac_c0_key, x)?;
    let c1 = dcf_eval(&key.mac_c1_key, x)?;
    Ok((val, Fp61Ext2 { c0, c1 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_bgi_dcf_depth14_exact_reconstruction_and_mac() -> Result<(), MpcFssError> {
        let seed0 = [0x0123_4567, 0x89AB_CDEF, 0x1122_3344, 0x5566_7788];
        let seed1 = [0xFEDC_BA98, 0x7654_3210, 0x99AA_BBCC, 0xDDEE_FF00];
        let beta = 0x1234_5678_9ABC_DEF0 % P61;
        let mac_key = Fp61Ext2::new(0x0A1B_2C3D_4E5F_6071, 0x1928_3746_5564_7382);

        for &alpha in &[0u16, 1, 127, 5_432, 8_192, 16_383] {
            let (k0, k1) = dcf_gen_authenticated(alpha, beta, mac_key, seed0, seed1)?;
            let probe_xs = [
                0u16,
                1,
                alpha.saturating_sub(2),
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1).min(DCF_DOMAIN_SIZE - 1),
                DCF_DOMAIN_SIZE - 1,
            ];
            for &x in &probe_xs {
                let (v0, m0) = dcf_eval_authenticated(&k0, x)?;
                let (v1, m1) = dcf_eval_authenticated(&k1, x)?;
                let recon = fp61_add(v0, v1);
                let recon_mac = m0.add(m1);
                let target = if x < alpha { beta } else { 0 };
                assert_eq!(recon, target);
                assert_eq!(recon_mac, mac_key.scale_fp(target));
            }
        }
        Ok(())
    }

    #[test]
    fn fp61_add_handles_non_canonical_u64_max() {
        assert_eq!(fp61_add(u64::MAX, 1), 8);
        assert_eq!(fp61_add(u64::MAX, u64::MAX), 14);
        assert_eq!(fp61_add(P61, P61), 0);
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn prop_dcf_full_domain_boundaries_0_n_minus_1_and_random_alpha() -> Result<(), MpcFssError> {
        let mut rng = 0xDCF0_1400_5566_7788u64;
        let alphas = [
            0u16,
            1,
            DCF_DOMAIN_SIZE - 1,
            (splitmix64(&mut rng) % u64::from(DCF_DOMAIN_SIZE)) as u16,
            (splitmix64(&mut rng) % u64::from(DCF_DOMAIN_SIZE)) as u16,
            (splitmix64(&mut rng) % u64::from(DCF_DOMAIN_SIZE)) as u16,
            (splitmix64(&mut rng) % u64::from(DCF_DOMAIN_SIZE)) as u16,
        ];
        for &alpha in &alphas {
            let s0 = [splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32];
            let s1 = [splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32];
            let beta = (splitmix64(&mut rng) % (P61 - 1)) + 1;
            let (k0, k1) = dcf_gen(alpha, beta, s0, s1)?;
            let mut probes = alloc::vec![
                0u16,
                1,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1).min(DCF_DOMAIN_SIZE - 1),
                DCF_DOMAIN_SIZE - 2,
                DCF_DOMAIN_SIZE - 1,
            ];
            for _ in 0..128 {
                probes.push((splitmix64(&mut rng) % u64::from(DCF_DOMAIN_SIZE)) as u16);
            }
            for x in probes {
                let v0 = dcf_eval(&k0, x)?;
                let v1 = dcf_eval(&k1, x)?;
                assert!(v0 < P61 && v1 < P61);
                let recon = fp61_add(v0, v1);
                let exp = if x < alpha { beta } else { 0 };
                assert_eq!(recon, exp);
            }
        }
        Ok(())
    }

    #[test]
    fn prop_dcf_exhaustive_sweep_single_alpha_all_16384_points() -> Result<(), MpcFssError> {
        let seed0 = [0x1111_2222, 0x3333_4444, 0x5555_6666, 0x7777_8888];
        let seed1 = [0x9999_AAAA, 0xBBBB_CCCC, 0xDDDD_EEEE, 0x1357_2468];
        let alpha = 9_731u16;
        let beta = P61 - 1;
        let (k0, k1) = dcf_gen(alpha, beta, seed0, seed1)?;
        for x in 0..DCF_DOMAIN_SIZE {
            let v0 = dcf_eval(&k0, x)?;
            let v1 = dcf_eval(&k1, x)?;
            let expected = if x < alpha { beta } else { 0 };
            assert_eq!(fp61_add(v0, v1), expected);
        }
        Ok(())
    }

    #[test]
    fn prop_dcf_rejects_invalid_party_and_non_canonical_beta() -> Result<(), MpcFssError> {
        let s0 = [1u32; 4];
        let s1 = [2u32; 4];
        assert_eq!(dcf_gen(DCF_DOMAIN_SIZE, 1, s0, s1), Err(MpcFssError::DomainOutOfRange));
        assert_eq!(dcf_gen(0, P61, s0, s1), Err(MpcFssError::NonCanonicalFieldElement));
        let (mut k0, _k1) = dcf_gen(5, 7, s0, s1)?;
        assert_eq!(dcf_eval(&k0, DCF_DOMAIN_SIZE), Err(MpcFssError::DomainOutOfRange));
        k0.party = 2;
        assert_eq!(dcf_eval(&k0, 0), Err(MpcFssError::InvalidPartyId));
        Ok(())
    }
}
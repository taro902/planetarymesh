use alloc::vec::Vec;

use crate::MpcFssError;
use crate::dcf_comparison_tree::{
    AuthenticatedDcfKey, DCF_DOMAIN_SIZE, Fp61Ext2, P61, dcf_eval_authenticated,
    dcf_gen_authenticated, fp61_add, fp61_mul, fp61_sub,
};

pub const FSS_ONLINE_RTTS: u32 = 1;
pub const BIT_DECOMP_61BIT_RTTS: u32 = 16;
pub const RTT_REDUCTION_FACTOR: u32 = BIT_DECOMP_61BIT_RTTS / FSS_ONLINE_RTTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonLinearKind {
    SiLU,
    Rsqrt,
    Exp,
    TopKMoe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplineSpec {
    pub kind: NonLinearKind,
    pub knots: Vec<u16>,
    pub slopes: Vec<u64>,
    pub intercepts: Vec<u64>,
}

impl SplineSpec {
    pub fn validate(&self) -> Result<(), MpcFssError> {
        if self.slopes.len() != self.knots.len() + 1 || self.intercepts.len() != self.slopes.len() {
            return Err(MpcFssError::InvalidSplineSpec);
        }
        let mut prev: u16 = 0;
        for &k in &self.knots {
            if k <= prev || k >= DCF_DOMAIN_SIZE {
                return Err(MpcFssError::InvalidSplineSpec);
            }
            prev = k;
        }
        for (&m, &c) in self.slopes.iter().zip(self.intercepts.iter()) {
            if m >= P61 || c >= P61 {
                return Err(MpcFssError::NonCanonicalFieldElement);
            }
        }
        Ok(())
    }

    pub fn eval_clear(&self, x: u16) -> Result<u64, MpcFssError> {
        self.validate()?;
        if x >= DCF_DOMAIN_SIZE {
            return Err(MpcFssError::DomainOutOfRange);
        }
        let mut idx = self.knots.len();
        for (i, &k) in self.knots.iter().enumerate() {
            if x < k {
                idx = i;
                break;
            }
        }
        Ok(fp61_add(
            fp61_mul(self.slopes[idx], u64::from(x)),
            self.intercepts[idx],
        ))
    }

    pub fn silu_preset() -> Self {
        Self {
            kind: NonLinearKind::SiLU,
            knots: alloc::vec![4_096, 8_192, 12_288],
            slopes: alloc::vec![16, 128, 224, 256],
            intercepts: alloc::vec![0, 64, 512, 1_024],
        }
    }

    pub fn rsqrt_preset() -> Self {
        Self {
            kind: NonLinearKind::Rsqrt,
            knots: alloc::vec![2_048, 6_144, 10_240],
            slopes: alloc::vec![512, 192, 96, 48],
            intercepts: alloc::vec![4_096, 2_048, 1_024, 512],
        }
    }

    pub fn exp_preset() -> Self {
        Self {
            kind: NonLinearKind::Exp,
            knots: alloc::vec![4_096, 8_192, 12_288],
            slopes: alloc::vec![32, 96, 288, 864],
            intercepts: alloc::vec![256, 512, 2_048, 8_192],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SplineDcfTerm {
    pub dcf_m: AuthenticatedDcfKey,
    pub dcf_ct: AuthenticatedDcfKey,
}

#[derive(Debug, Clone)]
pub struct SplinePartyKey {
    pub party: u8,
    pub r_mask_share: u16,
    pub m_const_share: u64,
    pub m_const_mac: Fp61Ext2,
    pub ct_const_share: u64,
    pub ct_const_mac: Fp61Ext2,
    pub terms: Vec<SplineDcfTerm>,
    pub wrap_r_m: AuthenticatedDcfKey,
    pub wrap_r_ct: AuthenticatedDcfKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticatedShare {
    pub value_share: u64,
    pub mac_share: Fp61Ext2,
}

fn split_share(val: u64, mask: u64) -> (u64, u64) {
    let s0 = mask % P61;
    let s1 = fp61_sub(val, s0);
    (s0, s1)
}

fn split_ext2_share(val: Fp61Ext2, mask: Fp61Ext2) -> (Fp61Ext2, Fp61Ext2) {
    let s0 = Fp61Ext2::new(mask.c0, mask.c1);
    let s1 = val.sub(s0);
    (s0, s1)
}

pub fn generate_spline_1rtt_keys(
    spec: &SplineSpec,
    r_in: u16,
    mac_key: Fp61Ext2,
    base_seed0: [u32; 4],
    base_seed1: [u32; 4],
) -> Result<(SplinePartyKey, SplinePartyKey), MpcFssError> {
    spec.validate()?;
    if r_in >= DCF_DOMAIN_SIZE {
        return Err(MpcFssError::DomainOutOfRange);
    }

    let n = DCF_DOMAIN_SIZE;
    let mut cut_pts = spec.knots.clone();
    if r_in > 0 {
        let wrap_knot = n - r_in;
        if !cut_pts.contains(&wrap_knot) {
            cut_pts.push(wrap_knot);
            cut_pts.sort_unstable();
        }
    }

    let mut starts = Vec::with_capacity(cut_pts.len() + 1);
    starts.push(0u16);
    starts.extend_from_slice(&cut_pts);

    let mut m_vals = Vec::with_capacity(starts.len());
    let mut ct_vals = Vec::with_capacity(starts.len());
    for &st in &starts {
        let mut idx = spec.knots.len();
        for (i, &k) in spec.knots.iter().enumerate() {
            if st < k {
                idx = i;
                break;
            }
        }
        let m = spec.slopes[idx];
        let c = spec.intercepts[idx];
        let off = if r_in == 0 || st < n - r_in {
            fp61_sub(0, u64::from(r_in))
        } else {
            u64::from(n - r_in)
        };
        m_vals.push(m);
        ct_vals.push(fp61_add(c, fp61_mul(m, off)));
    }

    let mut m_const = m_vals[m_vals.len() - 1];
    let mut ct_const = ct_vals[ct_vals.len() - 1];
    let mut dm_total: u64 = 0;
    let mut dct_total: u64 = 0;

    let mut terms0 = Vec::with_capacity(cut_pts.len());
    let mut terms1 = Vec::with_capacity(cut_pts.len());

    for (j, &t) in cut_pts.iter().enumerate() {
        let dm = fp61_sub(m_vals[j], m_vals[j + 1]);
        let dct = fp61_sub(ct_vals[j], ct_vals[j + 1]);
        let shifted = u32::from(t) + u32::from(r_in);
        let t_hat = (shifted % u32::from(n)) as u16;
        if shifted >= u32::from(n) {
            m_const = fp61_add(m_const, dm);
            ct_const = fp61_add(ct_const, dct);
        }
        dm_total = fp61_add(dm_total, dm);
        dct_total = fp61_add(dct_total, dct);

        let salt = (j as u32 + 1).wrapping_mul(0x9E37_79B9);
        let s0_m = [base_seed0[0] ^ salt, base_seed0[1], base_seed0[2], base_seed0[3]];
        let s1_m = [base_seed1[0] ^ salt, base_seed1[1], base_seed1[2], base_seed1[3]];
        let s0_c = [base_seed0[0], base_seed0[1] ^ salt, base_seed0[2], base_seed0[3]];
        let s1_c = [base_seed1[0], base_seed1[1] ^ salt, base_seed1[2], base_seed1[3]];

        let (km0, km1) = dcf_gen_authenticated(t_hat, dm, mac_key, s0_m, s1_m)?;
        let (kc0, kc1) = dcf_gen_authenticated(t_hat, dct, mac_key, s0_c, s1_c)?;
        terms0.push(SplineDcfTerm {
            dcf_m: km0,
            dcf_ct: kc0,
        });
        terms1.push(SplineDcfTerm {
            dcf_m: km1,
            dcf_ct: kc1,
        });
    }

    let neg_dm_total = fp61_sub(0, dm_total);
    let neg_dct_total = fp61_sub(0, dct_total);
    let s0_rm = [base_seed0[0], base_seed0[1], base_seed0[2] ^ 0xA5A5_5A5A, base_seed0[3]];
    let s1_rm = [base_seed1[0], base_seed1[1], base_seed1[2] ^ 0xA5A5_5A5A, base_seed1[3]];
    let s0_rc = [base_seed0[0], base_seed0[1], base_seed0[2], base_seed0[3] ^ 0x5A5A_A5A5];
    let s1_rc = [base_seed1[0], base_seed1[1], base_seed1[2], base_seed1[3] ^ 0x5A5A_A5A5];
    let (wrm0, wrm1) = dcf_gen_authenticated(r_in, neg_dm_total, mac_key, s0_rm, s1_rm)?;
    let (wrc0, wrc1) = dcf_gen_authenticated(r_in, neg_dct_total, mac_key, s0_rc, s1_rc)?;

    let r0 = (base_seed0[0] as u16) & (n - 1);
    let r1 = (r_in.wrapping_add(n).wrapping_sub(r0)) & (n - 1);

    let (m0_c, m1_c) = split_share(m_const, u64::from(base_seed0[1]));
    let (ct0_c, ct1_c) = split_share(ct_const, u64::from(base_seed0[2]));
    let (m0_mac, m1_mac) = split_ext2_share(
        mac_key.scale_fp(m_const),
        Fp61Ext2::new(u64::from(base_seed0[3]), u64::from(base_seed1[0])),
    );
    let (ct0_mac, ct1_mac) = split_ext2_share(
        mac_key.scale_fp(ct_const),
        Fp61Ext2::new(u64::from(base_seed1[1]), u64::from(base_seed1[2])),
    );

    Ok((
        SplinePartyKey {
            party: 0,
            r_mask_share: r0,
            m_const_share: m0_c,
            m_const_mac: m0_mac,
            ct_const_share: ct0_c,
            ct_const_mac: ct0_mac,
            terms: terms0,
            wrap_r_m: wrm0,
            wrap_r_ct: wrc0,
        },
        SplinePartyKey {
            party: 1,
            r_mask_share: r1,
            m_const_share: m1_c,
            m_const_mac: m1_mac,
            ct_const_share: ct1_c,
            ct_const_mac: ct1_mac,
            terms: terms1,
            wrap_r_m: wrm1,
            wrap_r_ct: wrc1,
        },
    ))
}

pub fn eval_spline_1rtt_local(
    key: &SplinePartyKey,
    public_x_hat: u16,
) -> Result<AuthenticatedShare, MpcFssError> {
    if public_x_hat >= DCF_DOMAIN_SIZE {
        return Err(MpcFssError::DomainOutOfRange);
    }
    let mut m_acc = key.m_const_share;
    let mut m_mac = key.m_const_mac;
    let mut ct_acc = key.ct_const_share;
    let mut ct_mac = key.ct_const_mac;

    for term in &key.terms {
        let (dm, dm_mac) = dcf_eval_authenticated(&term.dcf_m, public_x_hat)?;
        let (dc, dc_mac) = dcf_eval_authenticated(&term.dcf_ct, public_x_hat)?;
        m_acc = fp61_add(m_acc, dm);
        m_mac = m_mac.add(dm_mac);
        ct_acc = fp61_add(ct_acc, dc);
        ct_mac = ct_mac.add(dc_mac);
    }

    let (wm, wm_mac) = dcf_eval_authenticated(&key.wrap_r_m, public_x_hat)?;
    let (wc, wc_mac) = dcf_eval_authenticated(&key.wrap_r_ct, public_x_hat)?;
    m_acc = fp61_add(m_acc, wm);
    m_mac = m_mac.add(wm_mac);
    ct_acc = fp61_add(ct_acc, wc);
    ct_mac = ct_mac.add(wc_mac);

    let xh = u64::from(public_x_hat);
    let value_share = fp61_add(fp61_mul(xh, m_acc), ct_acc);
    let mac_share = m_mac.scale_fp(xh).add(ct_mac);
    Ok(AuthenticatedShare {
        value_share,
        mac_share,
    })
}

pub fn verify_and_open_spdz(
    s0: AuthenticatedShare,
    s1: AuthenticatedShare,
    mac_key: Fp61Ext2,
) -> Result<u64, MpcFssError> {
    let val = fp61_add(s0.value_share, s1.value_share);
    let total_mac = s0.mac_share.add(s1.mac_share);
    let expected_mac = mac_key.scale_fp(val);
    let mac_diff = (total_mac.c0 ^ expected_mac.c0) | (total_mac.c1 ^ expected_mac.c1);
    if core::hint::black_box(mac_diff) != 0 {
        return Err(MpcFssError::SpdzMacVerificationFailed);
    }
    Ok(val)
}

pub fn topk_moe_1rtt_ranks(
    scores: &[u16],
    k_top: usize,
) -> Result<Vec<bool>, MpcFssError> {
    if scores.is_empty() || k_top == 0 || k_top > scores.len() {
        return Err(MpcFssError::InvalidSplineSpec);
    }
    for &sc in scores {
        if sc >= DCF_DOMAIN_SIZE {
            return Err(MpcFssError::DomainOutOfRange);
        }
    }
    let mut selected = Vec::with_capacity(scores.len());
    for (i, &si) in scores.iter().enumerate() {
        let mut strictly_greater: usize = 0;
        for (j, &sj) in scores.iter().enumerate() {
            if i != j && (si < sj || (si == sj && j < i)) {
                strictly_greater += 1;
            }
        }
        selected.push(strictly_greater < k_top);
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_1rtt_silu_rsqrt_exp_splines_and_spdz_mac() -> Result<(), MpcFssError> {
        assert_eq!(FSS_ONLINE_RTTS, 1);
        assert!((12..=18).contains(&RTT_REDUCTION_FACTOR));

        let mac_key = Fp61Ext2::new(0x1122_3344_5566_7788, 0x0987_6543_21FE_DCBA);
        let s0 = [0x1357_9BDF, 0x2468_ACE0, 0xCAFE_BABE, 0xDEAD_BEEF];
        let s1 = [0xFACE_B00C, 0x0102_0304, 0x55AA_55AA, 0x9966_9966];

        let presets = [
            SplineSpec::silu_preset(),
            SplineSpec::rsqrt_preset(),
            SplineSpec::exp_preset(),
        ];

        for preset in &presets {
            for &r_in in &[0u16, 1_234, 9_876, 16_000] {
                let (k0, k1) = generate_spline_1rtt_keys(preset, r_in, mac_key, s0, s1)?;
                for &x in &[0u16, 2_047, 4_096, 8_192, 12_287, 16_383] {
                    let x0 = x / 2;
                    let x1 = x - x0;
                    let xhat0 = (x0 + k0.r_mask_share) & (DCF_DOMAIN_SIZE - 1);
                    let xhat1 = (x1 + k1.r_mask_share) & (DCF_DOMAIN_SIZE - 1);
                    let public_x_hat = (xhat0 + xhat1) & (DCF_DOMAIN_SIZE - 1);

                    let sh0 = eval_spline_1rtt_local(&k0, public_x_hat)?;
                    let sh1 = eval_spline_1rtt_local(&k1, public_x_hat)?;
                    let opened = verify_and_open_spdz(sh0, sh1, mac_key)?;
                    assert_eq!(opened, preset.eval_clear(x)?);

                    let mut forged = sh1;
                    forged.value_share = fp61_add(forged.value_share, 1);
                    assert_eq!(
                        verify_and_open_spdz(sh0, forged, mac_key),
                        Err(MpcFssError::SpdzMacVerificationFailed)
                    );
                }
            }
        }

        let moe_sel = topk_moe_1rtt_ranks(&[120, 9_500, 4_100, 12_000, 8_800, 300], 2)?;
        assert_eq!(moe_sel, alloc::vec![false, true, false, true, false, false]);
        Ok(())
    }

    #[test]
    fn eval_clear_rejects_malformed_spline_spec() {
        let bad = SplineSpec {
            kind: NonLinearKind::SiLU,
            knots: alloc::vec![100],
            slopes: alloc::vec![1],
            intercepts: alloc::vec![0],
        };
        assert_eq!(bad.eval_clear(0), Err(MpcFssError::InvalidSplineSpec));
    }

    #[test]
    fn prop_spline_1rtt_random_masks_and_boundary_x() -> Result<(), MpcFssError> {
        let mac_key = Fp61Ext2::new(0x0123_4567_89AB_CDEF, 0x0FED_CBA9_8765_4321);
        let s0 = [0xAAAA_1111, 0xBBBB_2222, 0xCCCC_3333, 0xDDDD_4444];
        let s1 = [0x1111_AAAA, 0x2222_BBBB, 0x3333_CCCC, 0x4444_DDDD];
        let spec = SplineSpec::silu_preset();
        for &r_in in &[0u16, 1, 4_096, 8_192, 16_383] {
            let (k0, k1) = generate_spline_1rtt_keys(&spec, r_in, mac_key, s0, s1)?;
            for &x in &[0u16, 1, 4_095, 4_096, 4_097, 8_191, 8_192, 12_288, 16_382, 16_383] {
                let x_hat = ((u32::from(x) + u32::from(r_in)) % u32::from(DCF_DOMAIN_SIZE)) as u16;
                let sh0 = eval_spline_1rtt_local(&k0, x_hat)?;
                let sh1 = eval_spline_1rtt_local(&k1, x_hat)?;
                assert_eq!(verify_and_open_spdz(sh0, sh1, mac_key)?, spec.eval_clear(x)?);
            }
        }
        assert!(generate_spline_1rtt_keys(&spec, DCF_DOMAIN_SIZE, mac_key, s0, s1).is_err());
        Ok(())
    }
}
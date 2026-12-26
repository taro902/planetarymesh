#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod dcf_comparison_tree;
pub mod dealerless_silent_ot;
pub mod nonlinear_spline_1rtt;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_fss_dcf_bounds.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL20_BYTE_OFFSET: usize = 2_560;
pub const SAB_CL20_I32_BASE: usize = 640;
pub const SAB_CL20_I32_WORDS: usize = 32;
pub const SAB_CL20_MAGIC: u32 = 0x504D_4653;
pub const SAB_CL20_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_FSS_SILENT_OT: u8 = 0x08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpcFssError {
    DomainOutOfRange,
    NonCanonicalFieldElement,
    InvalidPartyId,
    InvalidSplineSpec,
    SpdzMacVerificationFailed,
    SilentOtAuditFailed,
    InvalidBatchSize,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl20Telemetry {
    pub dcf_depth: u32,
    pub dcf_domain_size: u32,
    pub online_rtt_count: u32,
    pub rtt_reduction_factor: u32,
    pub silu_evals: u32,
    pub rsqrt_evals: u32,
    pub exp_evals: u32,
    pub topk_evals: u32,
    pub spdz_mac_checks_passed: u32,
    pub spdz_mac_failures: u32,
    pub silent_ot_base_count: u32,
    pub silent_ot_expanded_count: u32,
    pub dealerless_audit_passed: u32,
    pub dealer_trusted_flag: u32,
    pub last_wire_frame_bytes: u32,
    pub audit_digest_w0: u32,
    pub audit_digest_w1: u32,
    pub audit_digest_w2: u32,
    pub audit_digest_w3: u32,
    pub epoch_id: u32,
}

impl SabCl20Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            for b in w.to_le_bytes() {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl20(&self, cl20: &mut [i32]) -> Result<(), MpcFssError> {
        if cl20.len() < SAB_CL20_I32_WORDS {
            return Err(MpcFssError::InvalidTelemetrySlice);
        }
        cl20[0] = SAB_CL20_MAGIC as i32;
        cl20[1] = SAB_CL20_VERSION as i32;
        cl20[2] = self.dcf_depth as i32;
        cl20[3] = self.dcf_domain_size as i32;
        cl20[4] = self.online_rtt_count as i32;
        cl20[5] = self.rtt_reduction_factor as i32;
        cl20[6] = self.silu_evals as i32;
        cl20[7] = self.rsqrt_evals as i32;
        cl20[8] = self.exp_evals as i32;
        cl20[9] = self.topk_evals as i32;
        cl20[10] = self.spdz_mac_checks_passed as i32;
        cl20[11] = self.spdz_mac_failures as i32;
        cl20[12] = self.silent_ot_base_count as i32;
        cl20[13] = self.silent_ot_expanded_count as i32;
        cl20[14] = self.dealerless_audit_passed as i32;
        cl20[15] = self.dealer_trusted_flag as i32;
        cl20[16] = self.last_wire_frame_bytes as i32;
        cl20[17] = self.audit_digest_w0 as i32;
        cl20[18] = self.audit_digest_w1 as i32;
        cl20[19] = self.audit_digest_w2 as i32;
        cl20[20] = self.audit_digest_w3 as i32;
        cl20[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl20[0..22]);
        cl20[22] = checksum as i32;
        for slot in &mut cl20[23..SAB_CL20_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl20(cl20: &[i32]) -> Result<Self, MpcFssError> {
        if cl20.len() < SAB_CL20_I32_WORDS {
            return Err(MpcFssError::InvalidTelemetrySlice);
        }
        if (cl20[0] as u32) != SAB_CL20_MAGIC || (cl20[1] as u32) != SAB_CL20_VERSION {
            return Err(MpcFssError::TelemetryMagicMismatch);
        }
        if (cl20[22] as u32) != Self::fnv1a_words(&cl20[0..22]) {
            return Err(MpcFssError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            dcf_depth: cl20[2] as u32,
            dcf_domain_size: cl20[3] as u32,
            online_rtt_count: cl20[4] as u32,
            rtt_reduction_factor: cl20[5] as u32,
            silu_evals: cl20[6] as u32,
            rsqrt_evals: cl20[7] as u32,
            exp_evals: cl20[8] as u32,
            topk_evals: cl20[9] as u32,
            spdz_mac_checks_passed: cl20[10] as u32,
            spdz_mac_failures: cl20[11] as u32,
            silent_ot_base_count: cl20[12] as u32,
            silent_ot_expanded_count: cl20[13] as u32,
            dealerless_audit_passed: cl20[14] as u32,
            dealer_trusted_flag: cl20[15] as u32,
            last_wire_frame_bytes: cl20[16] as u32,
            audit_digest_w0: cl20[17] as u32,
            audit_digest_w1: cl20[18] as u32,
            audit_digest_w2: cl20[19] as u32,
            audit_digest_w3: cl20[20] as u32,
            epoch_id: cl20[21] as u32,
        })
    }
}

pub const FSS64_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Prg64Branch {
    seed: [u64; 2],
    ctrl: u8,
    val: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dpf64CorrectionWord {
    pub s_cw: [u64; 2],
    pub t_cw_l: u8,
    pub t_cw_r: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dpf64Key {
    pub party: u8,
    pub root_seed: [u64; 2],
    pub cws: [Dpf64CorrectionWord; FSS64_DEPTH],
    pub cw_final: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dcf64CorrectionWord {
    pub s_cw: [u64; 2],
    pub v_cw: u64,
    pub t_cw_l: u8,
    pub t_cw_r: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dcf64Key {
    pub party: u8,
    pub root_seed: [u64; 2],
    pub cws: [Dcf64CorrectionWord; FSS64_DEPTH],
    pub cw_final: u64,
}

#[inline]
fn xor_mask_u64(bit: u8) -> u64 {
    core::hint::black_box(0u64.wrapping_sub(u64::from(bit & 1)))
}

#[inline]
fn select_u64_ct(bit: u8, when_zero: u64, when_one: u64) -> u64 {
    let mask = xor_mask_u64(bit);
    when_zero ^ ((when_zero ^ when_one) & mask)
}

#[inline]
fn select_u8_ct(bit: u8, when_zero: u8, when_one: u8) -> u8 {
    let mask = xor_mask_u64(bit) as u8;
    when_zero ^ ((when_zero ^ when_one) & mask)
}

#[inline]
fn select_seed2_ct(bit: u8, when_zero: [u64; 2], when_one: [u64; 2]) -> [u64; 2] {
    let mask = xor_mask_u64(bit);
    [
        when_zero[0] ^ ((when_zero[0] ^ when_one[0]) & mask),
        when_zero[1] ^ ((when_zero[1] ^ when_one[1]) & mask),
    ]
}

#[inline]
fn select_branch64_ct(bit: u8, when_zero: Prg64Branch, when_one: Prg64Branch) -> Prg64Branch {
    Prg64Branch {
        seed: select_seed2_ct(bit, when_zero.seed, when_one.seed),
        ctrl: select_u8_ct(bit, when_zero.ctrl, when_one.ctrl),
        val: select_u64_ct(bit, when_zero.val, when_one.val),
    }
}

#[inline]
fn xor_seed2(a: [u64; 2], b: [u64; 2]) -> [u64; 2] {
    [a[0] ^ b[0], a[1] ^ b[1]]
}

fn prg64_expand(seed: [u64; 2]) -> (Prg64Branch, Prg64Branch) {
    let mut block = [0u32; 16];
    block[0] = seed[0] as u32;
    block[1] = (seed[0] >> 32) as u32;
    block[2] = seed[1] as u32;
    block[3] = (seed[1] >> 32) as u32;
    block[4] = 0x4653_3634;
    let w = crate::dcf_comparison_tree::blake3_xof64(block, 0, 20);
    let left = Prg64Branch {
        seed: [
            u64::from(w[0]) | (u64::from(w[1]) << 32),
            u64::from(w[2]) | (u64::from(w[3]) << 32),
        ],
        ctrl: (w[4] & 1) as u8,
        val: u64::from(w[5]) | (u64::from(w[6]) << 32),
    };
    let right = Prg64Branch {
        seed: [
            u64::from(w[8]) | (u64::from(w[9]) << 32),
            u64::from(w[10]) | (u64::from(w[11]) << 32),
        ],
        ctrl: (w[12] & 1) as u8,
        val: u64::from(w[13]) | (u64::from(w[14]) << 32),
    };
    (left, right)
}

fn convert64_leaf(seed: [u64; 2]) -> u64 {
    let mut block = [0u32; 16];
    block[0] = seed[0] as u32;
    block[1] = (seed[0] >> 32) as u32;
    block[2] = seed[1] as u32;
    block[3] = (seed[1] >> 32) as u32;
    block[4] = 0x4C46_3634;
    let w = crate::dcf_comparison_tree::blake3_xof64(block, 1, 20);
    u64::from(w[0]) | (u64::from(w[1]) << 32)
}

pub fn dpf64_gen(
    alpha: u64,
    beta: u64,
    seed0: [u64; 2],
    seed1: [u64; 2],
) -> (Dpf64Key, Dpf64Key) {
    let mut s0 = seed0;
    let mut s1 = seed1;
    let mut t0: u8 = 0;
    let mut t1: u8 = 1;
    let mut cws = [Dpf64CorrectionWord {
        s_cw: [0; 2],
        t_cw_l: 0,
        t_cw_r: 0,
    }; FSS64_DEPTH];

    let mut level = 0usize;
    while level < FSS64_DEPTH {
        let shift = (FSS64_DEPTH - 1) - level;
        let alpha_bit = ((alpha >> shift) & 1) as u8;
        let (l0, r0) = prg64_expand(s0);
        let (l1, r1) = prg64_expand(s1);

        let keep0 = select_branch64_ct(alpha_bit, l0, r0);
        let keep1 = select_branch64_ct(alpha_bit, l1, r1);
        let lose0 = select_branch64_ct(alpha_bit, r0, l0);
        let lose1 = select_branch64_ct(alpha_bit, r1, l1);

        let s_cw = xor_seed2(lose0.seed, lose1.seed);
        let t_cw_l = l0.ctrl ^ l1.ctrl ^ alpha_bit ^ 1;
        let t_cw_r = r0.ctrl ^ r1.ctrl ^ alpha_bit;
        cws[level] = Dpf64CorrectionWord {
            s_cw,
            t_cw_l,
            t_cw_r,
        };

        let t_cw_keep = select_u8_ct(alpha_bit, t_cw_l, t_cw_r);
        let m0 = xor_mask_u64(t0);
        let m1 = xor_mask_u64(t1);
        s0 = [keep0.seed[0] ^ (s_cw[0] & m0), keep0.seed[1] ^ (s_cw[1] & m0)];
        s1 = [keep1.seed[0] ^ (s_cw[0] & m1), keep1.seed[1] ^ (s_cw[1] & m1)];
        t0 = keep0.ctrl ^ (t0 & t_cw_keep);
        t1 = keep1.ctrl ^ (t1 & t_cw_keep);
        level += 1;
    }

    let cw_final = beta ^ convert64_leaf(s0) ^ convert64_leaf(s1);
    (
        Dpf64Key {
            party: 0,
            root_seed: seed0,
            cws,
            cw_final,
        },
        Dpf64Key {
            party: 1,
            root_seed: seed1,
            cws,
            cw_final,
        },
    )
}

pub fn dpf64_eval_ct(key: &Dpf64Key, x: u64) -> Result<u64, MpcFssError> {
    if key.party > 1 {
        return Err(MpcFssError::InvalidPartyId);
    }
    let mut s = key.root_seed;
    let mut t = key.party & 1;
    let mut level = 0usize;
    while level < FSS64_DEPTH {
        let shift = (FSS64_DEPTH - 1) - level;
        let x_bit = ((x >> shift) & 1) as u8;
        let (l, r) = prg64_expand(s);
        let branch = select_branch64_ct(x_bit, l, r);
        let cw = &key.cws[level];
        let t_cw = select_u8_ct(x_bit, cw.t_cw_l, cw.t_cw_r);
        let mask_t = xor_mask_u64(t);
        s = [
            branch.seed[0] ^ (cw.s_cw[0] & mask_t),
            branch.seed[1] ^ (cw.s_cw[1] & mask_t),
        ];
        t = branch.ctrl ^ (t & t_cw);
        level += 1;
    }
    let leaf = convert64_leaf(s);
    let mask_t = xor_mask_u64(t);
    Ok(leaf ^ (key.cw_final & mask_t))
}

pub fn dcf64_gen(
    alpha: u64,
    beta: u64,
    seed0: [u64; 2],
    seed1: [u64; 2],
) -> (Dcf64Key, Dcf64Key) {
    let mut s0 = seed0;
    let mut s1 = seed1;
    let mut t0: u8 = 0;
    let mut t1: u8 = 1;
    let mut v_alpha: u64 = 0;
    let mut cws = [Dcf64CorrectionWord {
        s_cw: [0; 2],
        v_cw: 0,
        t_cw_l: 0,
        t_cw_r: 0,
    }; FSS64_DEPTH];

    let mut level = 0usize;
    while level < FSS64_DEPTH {
        let shift = (FSS64_DEPTH - 1) - level;
        let alpha_bit = ((alpha >> shift) & 1) as u8;
        let (l0, r0) = prg64_expand(s0);
        let (l1, r1) = prg64_expand(s1);

        let keep0 = select_branch64_ct(alpha_bit, l0, r0);
        let keep1 = select_branch64_ct(alpha_bit, l1, r1);
        let lose0 = select_branch64_ct(alpha_bit, r0, l0);
        let lose1 = select_branch64_ct(alpha_bit, r1, l1);
        let target_lose = select_u64_ct(alpha_bit, 0, beta);

        let s_cw = xor_seed2(lose0.seed, lose1.seed);
        let v_cw = v_alpha ^ lose0.val ^ lose1.val ^ target_lose;
        v_alpha ^= keep0.val ^ keep1.val ^ v_cw;

        let t_cw_l = l0.ctrl ^ l1.ctrl ^ alpha_bit ^ 1;
        let t_cw_r = r0.ctrl ^ r1.ctrl ^ alpha_bit;
        cws[level] = Dcf64CorrectionWord {
            s_cw,
            v_cw,
            t_cw_l,
            t_cw_r,
        };

        let t_cw_keep = select_u8_ct(alpha_bit, t_cw_l, t_cw_r);
        let m0 = xor_mask_u64(t0);
        let m1 = xor_mask_u64(t1);
        s0 = [keep0.seed[0] ^ (s_cw[0] & m0), keep0.seed[1] ^ (s_cw[1] & m0)];
        s1 = [keep1.seed[0] ^ (s_cw[0] & m1), keep1.seed[1] ^ (s_cw[1] & m1)];
        t0 = keep0.ctrl ^ (t0 & t_cw_keep);
        t1 = keep1.ctrl ^ (t1 & t_cw_keep);
        level += 1;
    }

    let cw_final = v_alpha ^ convert64_leaf(s0) ^ convert64_leaf(s1);
    (
        Dcf64Key {
            party: 0,
            root_seed: seed0,
            cws,
            cw_final,
        },
        Dcf64Key {
            party: 1,
            root_seed: seed1,
            cws,
            cw_final,
        },
    )
}

pub fn dcf64_eval_ct(key: &Dcf64Key, x: u64) -> Result<u64, MpcFssError> {
    if key.party > 1 {
        return Err(MpcFssError::InvalidPartyId);
    }
    let mut s = key.root_seed;
    let mut t = key.party & 1;
    let mut v_acc: u64 = 0;
    let mut level = 0usize;
    while level < FSS64_DEPTH {
        let shift = (FSS64_DEPTH - 1) - level;
        let x_bit = ((x >> shift) & 1) as u8;
        let (l, r) = prg64_expand(s);
        let branch = select_branch64_ct(x_bit, l, r);
        let cw = &key.cws[level];
        let t_cw = select_u8_ct(x_bit, cw.t_cw_l, cw.t_cw_r);
        let mask_t = xor_mask_u64(t);
        v_acc ^= branch.val ^ (cw.v_cw & mask_t);
        s = [
            branch.seed[0] ^ (cw.s_cw[0] & mask_t),
            branch.seed[1] ^ (cw.s_cw[1] & mask_t),
        ];
        t = branch.ctrl ^ (t & t_cw);
        level += 1;
    }
    let leaf = convert64_leaf(s);
    let mask_t = xor_mask_u64(t);
    Ok(v_acc ^ leaf ^ (key.cw_final & mask_t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn sab_cl20_alignment_and_roundtrip() -> Result<(), MpcFssError> {
        assert!(SAB_CL20_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL20_I32_BASE * 4, SAB_CL20_BYTE_OFFSET);
        assert_eq!(SAB_CL20_MAGIC, 0x504D_4653);
        assert_eq!(WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES, WIRE_MAX_FRAME_BYTES);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl20Telemetry {
            dcf_depth: 14,
            dcf_domain_size: 16_384,
            online_rtt_count: 1,
            rtt_reduction_factor: 16,
            silu_evals: 64,
            rsqrt_evals: 32,
            exp_evals: 64,
            topk_evals: 16,
            spdz_mac_checks_passed: 176,
            spdz_mac_failures: 0,
            silent_ot_base_count: 128,
            silent_ot_expanded_count: 4_096,
            dealerless_audit_passed: 1,
            dealer_trusted_flag: 0,
            last_wire_frame_bytes: 208,
            audit_digest_w0: 0xAA11_BB22,
            audit_digest_w1: 0xCC33_DD44,
            audit_digest_w2: 0xEE55_FF66,
            audit_digest_w3: 0x7788_9900,
            epoch_id: 42,
        };
        let mut buf = [0i32; SAB_CL20_I32_WORDS];
        sample.encode_to_cl20(&mut buf)?;
        let decoded = SabCl20Telemetry::decode_from_cl20(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl20Telemetry::decode_from_cl20(&buf),
            Err(MpcFssError::TelemetryChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn prop_dpf64_boundaries_zero_and_u64_max() -> Result<(), MpcFssError> {
        let seed0 = [0x0123_4567_89AB_CDEF, 0x1111_2222_3333_4444];
        let seed1 = [0xFEDC_BA98_7654_3210, 0xAAAA_BBBB_CCCC_DDDD];
        let beta = 0xDEAD_BEEF_CAFE_BABEu64;
        for &alpha in &[0u64, 1, 1u64 << 32, 1u64 << 63, u64::MAX - 1, u64::MAX] {
            let (k0, k1) = dpf64_gen(alpha, beta, seed0, seed1);
            let probes = [
                0u64,
                1,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1),
                u64::MAX - 1,
                u64::MAX,
            ];
            for &x in &probes {
                let y0 = dpf64_eval_ct(&k0, x)?;
                let y1 = dpf64_eval_ct(&k1, x)?;
                let expected = if x == alpha { beta } else { 0 };
                assert_eq!(y0 ^ y1, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn prop_dpf64_randomized_keys_and_betas() -> Result<(), MpcFssError> {
        let mut rng = 0xD9F6_4000_1234_5678u64;
        for _ in 0..16 {
            let alpha = splitmix64(&mut rng);
            let beta = splitmix64(&mut rng);
            let s0 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let s1 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let (k0, k1) = dpf64_gen(alpha, beta, s0, s1);
            let probes = [
                0u64,
                1,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1),
                u64::MAX,
                splitmix64(&mut rng),
                splitmix64(&mut rng),
            ];
            for &x in &probes {
                let y0 = dpf64_eval_ct(&k0, x)?;
                let y1 = dpf64_eval_ct(&k1, x)?;
                let expected = if x == alpha { beta } else { 0 };
                assert_eq!(y0 ^ y1, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn adv_dpf64_invalid_party_id_rejected() -> Result<(), MpcFssError> {
        let (mut k0, _) = dpf64_gen(7, 99, [1, 2], [3, 4]);
        k0.party = 2;
        assert_eq!(dpf64_eval_ct(&k0, 7), Err(MpcFssError::InvalidPartyId));
        k0.party = 255;
        assert_eq!(dpf64_eval_ct(&k0, 0), Err(MpcFssError::InvalidPartyId));
        Ok(())
    }

    #[test]
    fn prop_dpf64_single_server_marginal_uniformity() -> Result<(), MpcFssError> {
        let mut rng = 0x5EED_D9F6_0000_0001u64;
        let beta = 0x55AA_55AA_F00F_F00Fu64;
        let mut or_acc = 0u64;
        let mut and_acc = u64::MAX;
        let mut prev = 0u64;
        let mut changed = 0usize;
        for i in 0..128usize {
            let alpha = if (i & 1) == 0 {
                0x1122_3344_5566_7788u64
            } else {
                0x8877_6655_4433_2211u64
            };
            let s0 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let s1 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let (k0, _) = dpf64_gen(alpha, beta, s0, s1);
            let y0 = dpf64_eval_ct(&k0, alpha)?;
            or_acc |= y0;
            and_acc &= y0;
            if i > 0 && y0 != prev {
                changed += 1;
            }
            prev = y0;
        }
        assert_eq!(or_acc, u64::MAX);
        assert_eq!(and_acc, 0);
        assert!(changed >= 120);
        Ok(())
    }

    #[test]
    fn prop_dcf64_boundaries_zero_and_u64_max() -> Result<(), MpcFssError> {
        let seed0 = [0x0102_0304_0506_0708, 0x1112_1314_1516_1718];
        let seed1 = [0xF1F2_F3F4_F5F6_F7F8, 0xE1E2_E3E4_E5E6_E7E8];
        let beta = 0x0123_4567_89AB_CDEFu64;
        for &alpha in &[0u64, 1, 1u64 << 32, 1u64 << 63, u64::MAX - 1, u64::MAX] {
            let (k0, k1) = dcf64_gen(alpha, beta, seed0, seed1);
            let probes = [
                0u64,
                1,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1),
                u64::MAX - 1,
                u64::MAX,
            ];
            for &x in &probes {
                let y0 = dcf64_eval_ct(&k0, x)?;
                let y1 = dcf64_eval_ct(&k1, x)?;
                let expected = if x < alpha { beta } else { 0 };
                assert_eq!(y0 ^ y1, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn prop_dcf64_randomized_keys_and_betas() -> Result<(), MpcFssError> {
        let mut rng = 0xDCFC_6400_9876_5432u64;
        for _ in 0..16 {
            let alpha = splitmix64(&mut rng);
            let beta = splitmix64(&mut rng);
            let s0 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let s1 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let (k0, k1) = dcf64_gen(alpha, beta, s0, s1);
            let probes = [
                0u64,
                1,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1),
                1u64 << 63,
                u64::MAX,
                splitmix64(&mut rng),
                splitmix64(&mut rng),
            ];
            for &x in &probes {
                let y0 = dcf64_eval_ct(&k0, x)?;
                let y1 = dcf64_eval_ct(&k1, x)?;
                let expected = if x < alpha { beta } else { 0 };
                assert_eq!(y0 ^ y1, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn adv_dcf64_invalid_party_id_rejected() -> Result<(), MpcFssError> {
        let (mut k0, _) = dcf64_gen(42, 1234, [5, 6], [7, 8]);
        k0.party = 2;
        assert_eq!(dcf64_eval_ct(&k0, 10), Err(MpcFssError::InvalidPartyId));
        k0.party = 255;
        assert_eq!(dcf64_eval_ct(&k0, u64::MAX), Err(MpcFssError::InvalidPartyId));
        Ok(())
    }

    #[test]
    fn prop_dcf64_single_server_marginal_uniformity() -> Result<(), MpcFssError> {
        let mut rng = 0x5EED_DCF6_0000_0002u64;
        let beta = 0xA5A5_5A5A_33CC_CC33u64;
        let mut or_lt = 0u64;
        let mut and_lt = u64::MAX;
        let mut or_ge = 0u64;
        let mut and_ge = u64::MAX;
        let mut prev_lt = 0u64;
        let mut changed_lt = 0usize;
        for i in 0..128usize {
            let alpha = 1u64 << 63;
            let s0 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let s1 = [splitmix64(&mut rng), splitmix64(&mut rng)];
            let (k0, _) = dcf64_gen(alpha, beta, s0, s1);
            let y_lt = dcf64_eval_ct(&k0, alpha - 1)?;
            let y_ge = dcf64_eval_ct(&k0, alpha)?;
            or_lt |= y_lt;
            and_lt &= y_lt;
            or_ge |= y_ge;
            and_ge &= y_ge;
            if i > 0 && y_lt != prev_lt {
                changed_lt += 1;
            }
            prev_lt = y_lt;
        }
        assert_eq!(or_lt, u64::MAX);
        assert_eq!(and_lt, 0);
        assert_eq!(or_ge, u64::MAX);
        assert_eq!(and_ge, 0);
        assert!(changed_lt >= 120);
        Ok(())
    }

    #[test]
    fn adv_dpf64_correction_word_1bit_tamper_diverges() -> Result<(), MpcFssError> {
        let seed0 = [0x1122_3344_5566_7788, 0x99AA_BBCC_DDEE_FF00];
        let seed1 = [0x0102_0304_0506_0708, 0x090A_0B0C_0D0E_0F10];
        let alpha = 0x0012_3456_789A_BCDEu64;
        let beta = 0xCAFE_BABE_DEAD_BEEFu64;
        let (k0, k1) = dpf64_gen(alpha, beta, seed0, seed1);

        let mut bad_seed = k1;
        bad_seed.cws[0].s_cw[0] ^= 1;
        assert_ne!(dpf64_eval_ct(&k0, alpha)? ^ dpf64_eval_ct(&bad_seed, alpha)?, beta);

        let mut bad_ctrl = k1;
        bad_ctrl.cws[31].t_cw_l ^= 1;
        bad_ctrl.cws[31].t_cw_r ^= 1;
        assert_ne!(dpf64_eval_ct(&k0, alpha)? ^ dpf64_eval_ct(&bad_ctrl, alpha)?, beta);

        let mut bad_final = k1;
        bad_final.cw_final ^= 1;
        assert_ne!(dpf64_eval_ct(&k0, alpha)? ^ dpf64_eval_ct(&bad_final, alpha)?, beta);
        Ok(())
    }

    #[test]
    fn adv_dcf64_correction_word_1bit_tamper_diverges() -> Result<(), MpcFssError> {
        let seed0 = [0x2233_4455_6677_8899, 0xAABB_CCDD_EEFF_0011];
        let seed1 = [0x1020_3040_5060_7080, 0x90A0_B0C0_D0E0_F001];
        let alpha = 0x8000_0000_0000_1234u64;
        let beta = 0x0F1E_2D3C_4B5A_6978u64;
        let (k0, k1) = dcf64_gen(alpha, beta, seed0, seed1);
        let probe_lt = alpha - 1;

        let mut bad_v_0 = k0;
        bad_v_0.cws[0].v_cw ^= 1;
        let mut bad_v_1 = k1;
        bad_v_1.cws[0].v_cw ^= 1;
        let v0 = dcf64_eval_ct(&bad_v_0, probe_lt)? ^ dcf64_eval_ct(&k1, probe_lt)?;
        let v1 = dcf64_eval_ct(&k0, probe_lt)? ^ dcf64_eval_ct(&bad_v_1, probe_lt)?;
        assert!(v0 != beta || v1 != beta);

        let mut bad_s_0 = k0;
        bad_s_0.cws[31].s_cw[0] ^= 1;
        let mut bad_s_1 = k1;
        bad_s_1.cws[31].s_cw[0] ^= 1;
        let s0 = dcf64_eval_ct(&bad_s_0, probe_lt)? ^ dcf64_eval_ct(&k1, probe_lt)?;
        let s1 = dcf64_eval_ct(&k0, probe_lt)? ^ dcf64_eval_ct(&bad_s_1, probe_lt)?;
        assert!(s0 != beta || s1 != beta);

        let (k0_b, k1_b) = dcf64_gen(alpha, beta, seed0, seed1);
        let mut bad_ctrl_0 = k0_b;
        bad_ctrl_0.cws[63].t_cw_l ^= 1;
        bad_ctrl_0.cws[63].t_cw_r ^= 1;
        let mut bad_ctrl_1 = k1_b;
        bad_ctrl_1.cws[63].t_cw_l ^= 1;
        bad_ctrl_1.cws[63].t_cw_r ^= 1;
        let d0 = dcf64_eval_ct(&bad_ctrl_0, alpha)? ^ dcf64_eval_ct(&k1_b, alpha)?;
        let d1 = dcf64_eval_ct(&k0_b, alpha)? ^ dcf64_eval_ct(&bad_ctrl_1, alpha)?;
        assert!(d0 != 0 || d1 != 0);

        let mut bad_final_0 = k0;
        bad_final_0.cw_final ^= 1;
        let mut bad_final_1 = k1;
        bad_final_1.cw_final ^= 1;
        let f0 = dcf64_eval_ct(&bad_final_0, probe_lt)? ^ dcf64_eval_ct(&k1, probe_lt)?;
        let f1 = dcf64_eval_ct(&k0, probe_lt)? ^ dcf64_eval_ct(&bad_final_1, probe_lt)?;
        assert!(f0 != beta || f1 != beta);
        Ok(())
    }
}
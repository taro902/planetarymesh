use alloc::vec::Vec;

use crate::correlated_prg::{
    combine_coinflip_seeds, commit_coinflip_seed, commit_mac_discrepancy, derive_ext2_from_seed,
    Blake3Prg, PairwiseZeroPrg, DOMAIN_COINFLIP_CHI, DOMAIN_MAC_CHECK_BLIND,
};
use crate::field_fp61_ext2::{Fp61, Fp61Ext2};
use crate::matmul_1rtt::{
    communication_savings_report, complete_matrix_reshare, complete_random_auth_mask,
    compute_matrix_reshare_outbound, compute_random_auth_mask_outbound, MatrixReshareMsg,
};
use crate::rss_shares::{
    reconstruct_verified_ext2, AuthRssExt2, AuthRssMatrix, AuthRssScalar, RssGlobalKeyShare,
    RssShareExt2,
};
use crate::{MpcRssError, MpcRssTelemetry, PartyId};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MacCheckCommitMsg {
    pub session_id: u64,
    pub check_seq: u64,
    pub party: PartyId,
    pub commitment: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MacCheckOpenMsg {
    pub session_id: u64,
    pub check_seq: u64,
    pub party: PartyId,
    pub sigma_hat: Fp61Ext2,
    pub blinding_nonce: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CoinFlipCommitMsg {
    pub session_id: u64,
    pub check_seq: u64,
    pub party: PartyId,
    pub commitment: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CoinFlipOpenMsg {
    pub session_id: u64,
    pub check_seq: u64,
    pub party: PartyId,
    pub seed: [u8; 32],
}

pub fn prepare_coinflip_commit(
    session_id: u64,
    check_seq: u64,
    party: PartyId,
    local_prg: &mut Blake3Prg,
) -> (CoinFlipCommitMsg, CoinFlipOpenMsg) {
    let seed = local_prg.next_bytes_32();
    let commitment = commit_coinflip_seed(session_id, check_seq, party, &seed);
    (
        CoinFlipCommitMsg {
            session_id,
            check_seq,
            party,
            commitment,
        },
        CoinFlipOpenMsg {
            session_id,
            check_seq,
            party,
            seed,
        },
    )
}

#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

pub fn verify_coinflip_and_derive_seed(
    session_id: u64,
    check_seq: u64,
    commits: &[CoinFlipCommitMsg; 3],
    opens: &[CoinFlipOpenMsg; 3],
) -> Result<[u8; 32], MpcRssError> {
    let mut seeds = [[0u8; 32]; 3];
    for (idx, party) in PartyId::ALL.iter().enumerate() {
        let c = &commits[idx];
        let o = &opens[idx];
        if c.session_id != session_id || o.session_id != session_id {
            return Err(MpcRssError::SessionMismatch);
        }
        if c.check_seq != check_seq || o.check_seq != check_seq {
            return Err(MpcRssError::RoundNonceMismatch);
        }
        if c.party != *party || o.party != *party {
            return Err(MpcRssError::InvalidPartyId);
        }
        let expected = commit_coinflip_seed(session_id, check_seq, *party, &o.seed);
        if !ct_eq_32(&expected, &c.commitment) {
            return Err(MpcRssError::CommitmentMismatch { party: *party });
        }
        seeds[idx] = o.seed;
    }
    Ok(combine_coinflip_seeds(session_id, check_seq, &seeds))
}

pub fn accumulate_zk_batch_combination(
    blinding_mask: AuthRssExt2,
    items: &[AuthRssScalar],
    session_id: u64,
    check_seq: u64,
    coinflip_seed: &[u8; 32],
) -> Result<AuthRssExt2, MpcRssError> {
    if items.is_empty() {
        return Err(MpcRssError::EmptyBatch);
    }
    let mut acc = blinding_mask;
    for (idx, &item) in items.iter().enumerate() {
        let chi = derive_ext2_from_seed(
            coinflip_seed,
            session_id,
            DOMAIN_COINFLIP_CHI,
            check_seq,
            idx as u64,
        );
        acc = acc.add_scaled_scalar(item, chi);
    }
    Ok(acc)
}

pub fn accumulate_zk_matrix_combination(
    blinding_mask: AuthRssExt2,
    matrix: &AuthRssMatrix,
    session_id: u64,
    check_seq: u64,
    coinflip_seed: &[u8; 32],
) -> Result<AuthRssExt2, MpcRssError> {
    if matrix.is_empty() {
        return Err(MpcRssError::EmptyBatch);
    }
    let mut acc = blinding_mask;
    for idx in 0..matrix.len() {
        let chi = derive_ext2_from_seed(
            coinflip_seed,
            session_id,
            DOMAIN_COINFLIP_CHI,
            check_seq,
            idx as u64,
        );
        let scalar = AuthRssScalar {
            value: matrix.values[idx],
            mac: matrix.macs[idx],
        };
        acc = acc.add_scaled_scalar(scalar, chi);
    }
    Ok(acc)
}

pub fn prepare_mac_check_commit(
    session_id: u64,
    check_seq: u64,
    key: &RssGlobalKeyShare,
    opened_y: Fp61Ext2,
    mac_share: RssShareExt2,
    zero_prg: &PairwiseZeroPrg,
    local_prg: &mut Blake3Prg,
) -> Result<(MacCheckCommitMsg, MacCheckOpenMsg), MpcRssError> {
    if key.party != zero_prg.party() {
        return Err(MpcRssError::InvalidPartyId);
    }
    if session_id != zero_prg.session_id() {
        return Err(MpcRssError::SessionMismatch);
    }
    let gamma = zero_prg.zero_share_ext2(DOMAIN_MAC_CHECK_BLIND, check_seq, 0);
    let sigma_raw = mac_share.share_a.sub(key.delta.share_a.mul(opened_y));
    let sigma_hat = sigma_raw.add(gamma);
    let blinding_nonce = local_prg.next_bytes_32();
    let commitment = commit_mac_discrepancy(
        session_id,
        check_seq,
        key.party,
        sigma_hat,
        &blinding_nonce,
    );
    Ok((
        MacCheckCommitMsg {
            session_id,
            check_seq,
            party: key.party,
            commitment,
        },
        MacCheckOpenMsg {
            session_id,
            check_seq,
            party: key.party,
            sigma_hat,
            blinding_nonce,
        },
    ))
}

pub fn verify_spdz_mac_check(
    session_id: u64,
    check_seq: u64,
    commits: &[MacCheckCommitMsg; 3],
    opens: &[MacCheckOpenMsg; 3],
) -> Result<(), MpcRssError> {
    let mut sum = Fp61Ext2::ZERO;
    for (idx, party) in PartyId::ALL.iter().enumerate() {
        let c = &commits[idx];
        let o = &opens[idx];
        if c.session_id != session_id || o.session_id != session_id {
            return Err(MpcRssError::SessionMismatch);
        }
        if c.check_seq != check_seq || o.check_seq != check_seq {
            return Err(MpcRssError::RoundNonceMismatch);
        }
        if c.party != *party || o.party != *party {
            return Err(MpcRssError::InvalidPartyId);
        }
        let expected = commit_mac_discrepancy(
            session_id,
            check_seq,
            *party,
            o.sigma_hat,
            &o.blinding_nonce,
        );
        if !ct_eq_32(&expected, &c.commitment) {
            return Err(MpcRssError::CommitmentMismatch { party: *party });
        }
        sum = sum.add(o.sigma_hat);
    }
    if core::hint::black_box(sum.c0.raw() | sum.c1.raw()) != 0 {
        return Err(MpcRssError::SpdzMacForgeryDetected);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct MpcRssPartyNode {
    session_id: u64,
    key: RssGlobalKeyShare,
    zero_prg: PairwiseZeroPrg,
    local_prg: Blake3Prg,
    next_round_nonce: u64,
    next_check_seq: u64,
    aborted: bool,
    telemetry: MpcRssTelemetry,
}

impl MpcRssPartyNode {
    pub fn new(
        session_id: u64,
        key: RssGlobalKeyShare,
        zero_prg: PairwiseZeroPrg,
        local_seed: [u8; 32],
    ) -> Result<Self, MpcRssError> {
        if key.party != zero_prg.party() {
            return Err(MpcRssError::InvalidPartyId);
        }
        if session_id != zero_prg.session_id() {
            return Err(MpcRssError::SessionMismatch);
        }
        let mut telemetry = MpcRssTelemetry::new();
        telemetry.active_sessions = 1;
        Ok(Self {
            session_id,
            key,
            zero_prg,
            local_prg: Blake3Prg::new(local_seed, session_id),
            next_round_nonce: 1,
            next_check_seq: 1,
            aborted: false,
            telemetry,
        })
    }

    pub const fn party(&self) -> PartyId {
        self.key.party
    }

    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    pub const fn is_aborted(&self) -> bool {
        self.aborted
    }

    pub const fn telemetry(&self) -> MpcRssTelemetry {
        self.telemetry
    }

    pub const fn key_share(&self) -> &RssGlobalKeyShare {
        &self.key
    }

    fn alloc_round_nonce(&mut self) -> Result<u64, MpcRssError> {
        if self.aborted {
            return Err(MpcRssError::SessionAborted);
        }
        let cur = self.next_round_nonce;
        self.next_round_nonce = cur.checked_add(1).ok_or(MpcRssError::NonceExhausted)?;
        Ok(cur)
    }

    fn alloc_check_seq(&mut self) -> Result<u64, MpcRssError> {
        if self.aborted {
            return Err(MpcRssError::SessionAborted);
        }
        let cur = self.next_check_seq;
        self.next_check_seq = cur.checked_add(1).ok_or(MpcRssError::NonceExhausted)?;
        Ok(cur)
    }

    pub fn abort_and_zeroize(&mut self) {
        self.aborted = true;
        self.key.delta = RssShareExt2::ZERO;
        self.telemetry.active_sessions = 0;
    }

    pub fn matmul_phase1_outbound(
        &mut self,
        x: &AuthRssMatrix,
        y: &AuthRssMatrix,
    ) -> Result<MatrixReshareMsg, MpcRssError> {
        let nonce = self.alloc_round_nonce()?;
        let report = communication_savings_report(x.rows, x.cols, y.cols)?;
        let msg = compute_matrix_reshare_outbound(x, y, &self.zero_prg, nonce)?;
        let tx_bytes = report.matrix_reshare_elements_per_party.saturating_mul(24);
        self.telemetry.record_tx_bytes(tx_bytes);
        self.telemetry.last_beaver_savings_x = report.bandwidth_savings_factor as u32;
        Ok(msg)
    }

    pub fn matmul_phase2_complete(
        &mut self,
        outbound: &MatrixReshareMsg,
        inbound_from_next: &MatrixReshareMsg,
    ) -> Result<AuthRssMatrix, MpcRssError> {
        if self.aborted {
            return Err(MpcRssError::SessionAborted);
        }
        let mat = complete_matrix_reshare(self.key.party, outbound, inbound_from_next)?;
        self.telemetry.reshare_rounds_completed =
            self.telemetry.reshare_rounds_completed.saturating_add(1);
        self.telemetry.matmuls_authenticated =
            self.telemetry.matmuls_authenticated.saturating_add(1);
        Ok(mat)
    }

    pub fn run_mac_check_verify(
        &mut self,
        check_seq: u64,
        commits: &[MacCheckCommitMsg; 3],
        opens: &[MacCheckOpenMsg; 3],
    ) -> Result<(), MpcRssError> {
        if self.aborted {
            return Err(MpcRssError::SessionAborted);
        }
        match verify_spdz_mac_check(self.session_id, check_seq, commits, opens) {
            Ok(()) => {
                self.telemetry.mac_checks_passed =
                    self.telemetry.mac_checks_passed.saturating_add(1);
                Ok(())
            }
            Err(e) => {
                self.telemetry.mac_forgeries_detected =
                    self.telemetry.mac_forgeries_detected.saturating_add(1);
                self.abort_and_zeroize();
                Err(e)
            }
        }
    }
}

pub fn execute_zk_matrix_mac_check_3party(
    nodes: &mut [MpcRssPartyNode; 3],
    matrices: &[AuthRssMatrix; 3],
) -> Result<(), MpcRssError> {
    let session_id = nodes[0].session_id();
    let mask_nonce = nodes[0].alloc_round_nonce()?;
    let n1 = nodes[1].alloc_round_nonce()?;
    let n2 = nodes[2].alloc_round_nonce()?;
    if n1 != mask_nonce || n2 != mask_nonce {
        return Err(MpcRssError::RoundNonceMismatch);
    }

    let m0 = compute_random_auth_mask_outbound(&nodes[0].key, &nodes[0].zero_prg, mask_nonce)?;
    let m1 = compute_random_auth_mask_outbound(&nodes[1].key, &nodes[1].zero_prg, mask_nonce)?;
    let m2 = compute_random_auth_mask_outbound(&nodes[2].key, &nodes[2].zero_prg, mask_nonce)?;

    let r_mask = [
        complete_random_auth_mask(PartyId::P0, m0, m1)?,
        complete_random_auth_mask(PartyId::P1, m1, m2)?,
        complete_random_auth_mask(PartyId::P2, m2, m0)?,
    ];

    let check_seq = nodes[0].alloc_check_seq()?;
    let s1 = nodes[1].alloc_check_seq()?;
    let s2 = nodes[2].alloc_check_seq()?;
    if s1 != check_seq || s2 != check_seq {
        return Err(MpcRssError::RoundNonceMismatch);
    }

    let (cc0, co0) = prepare_coinflip_commit(session_id, check_seq, PartyId::P0, &mut nodes[0].local_prg);
    let (cc1, co1) = prepare_coinflip_commit(session_id, check_seq, PartyId::P1, &mut nodes[1].local_prg);
    let (cc2, co2) = prepare_coinflip_commit(session_id, check_seq, PartyId::P2, &mut nodes[2].local_prg);
    let coin_seed = verify_coinflip_and_derive_seed(
        session_id,
        check_seq,
        &[cc0, cc1, cc2],
        &[co0, co1, co2],
    )?;

    let comb0 = accumulate_zk_matrix_combination(r_mask[0], &matrices[0], session_id, check_seq, &coin_seed)?;
    let comb1 = accumulate_zk_matrix_combination(r_mask[1], &matrices[1], session_id, check_seq, &coin_seed)?;
    let comb2 = accumulate_zk_matrix_combination(r_mask[2], &matrices[2], session_id, check_seq, &coin_seed)?;

    let opened_y = match reconstruct_verified_ext2(&[comb0.value, comb1.value, comb2.value]) {
        Ok(y) => y,
        Err(e) => {
            for node in nodes.iter_mut() {
                node.telemetry.replication_mismatches =
                    node.telemetry.replication_mismatches.saturating_add(1);
                node.abort_and_zeroize();
            }
            return Err(e);
        }
    };

    let (mc0, mo0) = prepare_mac_check_commit(
        session_id,
        check_seq,
        &nodes[0].key,
        opened_y,
        comb0.mac,
        &nodes[0].zero_prg,
        &mut nodes[0].local_prg,
    )?;
    let (mc1, mo1) = prepare_mac_check_commit(
        session_id,
        check_seq,
        &nodes[1].key,
        opened_y,
        comb1.mac,
        &nodes[1].zero_prg,
        &mut nodes[1].local_prg,
    )?;
    let (mc2, mo2) = prepare_mac_check_commit(
        session_id,
        check_seq,
        &nodes[2].key,
        opened_y,
        comb2.mac,
        &nodes[2].zero_prg,
        &mut nodes[2].local_prg,
    )?;

    let commits = [mc0, mc1, mc2];
    let opens = [mo0, mo1, mo2];
    let mut first_err = None;
    for node in nodes.iter_mut() {
        if let Err(e) = node.run_mac_check_verify(check_seq, &commits, &opens)
            && first_err.is_none()
        {
            first_err = Some(e);
        }
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

pub fn reconstruct_authenticated_matrix_3party(
    nodes: &mut [MpcRssPartyNode; 3],
    matrices: &[AuthRssMatrix; 3],
) -> Result<Vec<Fp61>, MpcRssError> {
    execute_zk_matrix_mac_check_3party(nodes, matrices)?;
    let len = matrices[0].len();
    if matrices[1].len() != len || matrices[2].len() != len {
        return Err(MpcRssError::DimensionMismatch);
    }
    let mut clear = Vec::with_capacity(len);
    for i in 0..len {
        let val = crate::rss_shares::reconstruct_verified_fp61(&[
            matrices[0].values[i],
            matrices[1].values[i],
            matrices[2].values[i],
        ])?;
        clear.push(val);
    }
    Ok(clear)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::correlated_prg::blake3_hash_256;
    use crate::rss_shares::{deal_global_key, deal_matrix, deal_scalar, reconstruct_verified_fp61};
    use crate::wire_framing::{
        chunk_matrix_reshare, decode_mac_commit, decode_mac_open, decode_replicated_open_ext2,
        encode_mac_commit, encode_mac_open, encode_replicated_open_ext2, MatrixReshareReassembler,
    };
    use crate::{MAX_WIRE_PAYLOAD_BYTES, P61, WIRE_KIND_SPEC_MOE_MPC};

    fn make_3party_nodes(session_id: u64) -> Result<(Fp61Ext2, [MpcRssPartyNode; 3]), MpcRssError> {
        let mut dealer_prg = Blake3Prg::new([0xA5; 32], session_id);
        let delta = dealer_prg.next_ext2();
        let keys = deal_global_key(delta, &mut dealer_prg);
        let prgs = PairwiseZeroPrg::from_ring_seeds(
            session_id,
            [0x11; 32],
            [0x22; 32],
            [0x33; 32],
        );
        let n0 = MpcRssPartyNode::new(session_id, keys[0], prgs[0].clone(), [0x41; 32])?;
        let n1 = MpcRssPartyNode::new(session_id, keys[1], prgs[1].clone(), [0x42; 32])?;
        let n2 = MpcRssPartyNode::new(session_id, keys[2], prgs[2].clone(), [0x43; 32])?;
        Ok((delta, [n0, n1, n2]))
    }

    #[test]
    fn blake3_official_test_vectors_exact() {
        let h0 = blake3_hash_256(&[]);
        assert_eq!(
            h0,
            [
                0xaf, 0x13, 0x49, 0xb9, 0xf5, 0xf9, 0xa1, 0xa6,
                0xa0, 0x40, 0x4d, 0xea, 0x36, 0xdc, 0xc9, 0x49,
                0x9b, 0xcb, 0x25, 0xc9, 0xad, 0xc1, 0x12, 0xb7,
                0xcc, 0x9a, 0x93, 0xca, 0xe4, 0x1f, 0x32, 0x62,
            ]
        );
        let h1 = blake3_hash_256(&[0u8]);
        assert_eq!(
            h1,
            [
                0x2d, 0x3a, 0xde, 0xdf, 0xf1, 0x1b, 0x61, 0xf1,
                0x4c, 0x88, 0x6e, 0x35, 0xaf, 0xa0, 0x36, 0x73,
                0x6d, 0xcd, 0x87, 0xa7, 0x4d, 0x27, 0xb5, 0xc1,
                0x51, 0x02, 0x25, 0xd0, 0xf5, 0x92, 0xe2, 0x13,
            ]
        );
        let mut msg1025 = Vec::with_capacity(1025);
        for i in 0..1025usize {
            msg1025.push((i % 251) as u8);
        }
        let h1025 = blake3_hash_256(&msg1025);
        assert_eq!(
            h1025,
            [
                0xd0, 0x02, 0x78, 0xae, 0x47, 0xeb, 0x27, 0xb3,
                0x4f, 0xae, 0xcf, 0x67, 0xb4, 0xfe, 0x26, 0x3f,
                0x82, 0xd5, 0x41, 0x29, 0x16, 0xc1, 0xff, 0xd9,
                0x7c, 0x8c, 0xb7, 0xfb, 0x81, 0x4b, 0x84, 0x44,
            ]
        );
    }

    #[test]
    fn field_fp61_ext2_inverses_and_signed_roundtrip() {
        let samples = [
            1u64,
            2,
            7,
            42,
            P61 - 1,
            1_234_567_890_123_456_789,
            1u64 << 60,
        ];
        for &raw in &samples {
            let x = Fp61::from_u64_reduced(raw);
            let inv = x.inv();
            assert!(inv.is_some());
            if let Some(inv_v) = inv {
                assert_eq!(x.mul(inv_v), Fp61::ONE);
            }
        }
        assert_eq!(Fp61::ZERO.inv(), None);

        let a = Fp61Ext2::new(
            Fp61::from_u64_reduced(987_654_321_012_345),
            Fp61::from_u64_reduced(123_456_789_098_765),
        );
        let inv_a = a.inv();
        assert!(inv_a.is_some());
        if let Some(ia) = inv_a {
            assert_eq!(a.mul(ia), Fp61Ext2::ONE);
        }
        assert_eq!(a.sqr(), a.mul(a));

        for v in [0i64, 1, -1, 100_000, -100_000, i64::MIN, i64::MAX] {
            let f = Fp61::from_i64(v);
            assert!(f.raw() < P61);
            if (-(1i64 << 59)..=(1i64 << 59)).contains(&v) {
                assert_eq!(f.to_signed_centered(), v);
            }
        }
    }

    #[test]
    fn matmul_1rtt_spdz_honest_and_wire_roundtrip() -> Result<(), MpcRssError> {
        let session_id = 0x504D_0023_0000_0001u64;
        let (delta, mut nodes) = make_3party_nodes(session_id)?;
        let mut prg = Blake3Prg::new([0x77; 32], session_id);

        let m = 4usize;
        let k = 16usize;
        let n = 15usize;
        let mut x_clear = Vec::with_capacity(m * k);
        let mut w_clear = Vec::with_capacity(k * n);
        for i in 0..(m * k) {
            x_clear.push(Fp61::from_i64((i as i64) - 31));
        }
        for i in 0..(k * n) {
            w_clear.push(Fp61::from_i64(((i as i64) * 3) - 100));
        }

        let mut z_expected = Vec::with_capacity(m * n);
        for r in 0..m {
            for c in 0..n {
                let mut acc = Fp61::ZERO;
                for t in 0..k {
                    acc = acc.add(x_clear[r * k + t].mul(w_clear[t * n + c]));
                }
                z_expected.push(acc);
            }
        }

        let x_rss = deal_matrix(m, k, &x_clear, delta, &mut prg)?;
        let w_rss = deal_matrix(k, n, &w_clear, delta, &mut prg)?;

        let out0 = nodes[0].matmul_phase1_outbound(&x_rss[0], &w_rss[0])?;
        let out1 = nodes[1].matmul_phase1_outbound(&x_rss[1], &w_rss[1])?;
        let out2 = nodes[2].matmul_phase1_outbound(&x_rss[2], &w_rss[2])?;

        let frames1 = chunk_matrix_reshare(&out1)?;
        assert_eq!(frames1.len(), 2);
        let mut reasm1 = MatrixReshareReassembler::new(
            session_id,
            out1.round_nonce,
            PartyId::P1,
            PartyId::P0,
            m,
            n,
        )?;
        for frame in &frames1 {
            assert_eq!(frame.wire_kind, WIRE_KIND_SPEC_MOE_MPC);
            assert!(frame.len <= MAX_WIRE_PAYLOAD_BYTES);
            let _ = reasm1.push_payload(frame.as_slice())?;
        }
        let out1_decoded = reasm1.finalize()?;
        assert_eq!(out1_decoded, out1);

        let z0 = nodes[0].matmul_phase2_complete(&out0, &out1_decoded)?;
        let z1 = nodes[1].matmul_phase2_complete(&out1, &out2)?;
        let z2 = nodes[2].matmul_phase2_complete(&out2, &out0)?;

        let z_reconstructed = reconstruct_authenticated_matrix_3party(&mut nodes, &[z0, z1, z2])?;
        assert_eq!(z_reconstructed, z_expected);
        assert_eq!(nodes[0].telemetry().last_beaver_savings_x, (2 * k) as u32);
        assert_eq!(nodes[0].telemetry().mac_checks_passed, 1);
        assert_eq!(nodes[0].telemetry().mac_forgeries_detected, 0);
        Ok(())
    }

    #[test]
    fn spdz_detects_1bit_consistent_forgery_and_aborts() -> Result<(), MpcRssError> {
        let session_id = 0x504D_0023_0000_0002u64;
        let (delta, mut nodes) = make_3party_nodes(session_id)?;
        let mut prg = Blake3Prg::new([0x88; 32], session_id);

        let x_clear = [Fp61::from_u64_reduced(11), Fp61::from_u64_reduced(23)];
        let w_clear = [Fp61::from_u64_reduced(7), Fp61::from_u64_reduced(13)];
        let x_rss = deal_matrix(1, 2, &x_clear, delta, &mut prg)?;
        let w_rss = deal_matrix(2, 1, &w_clear, delta, &mut prg)?;

        let mut out0 = nodes[0].matmul_phase1_outbound(&x_rss[0], &w_rss[0])?;
        let out1 = nodes[1].matmul_phase1_outbound(&x_rss[1], &w_rss[1])?;
        let out2 = nodes[2].matmul_phase1_outbound(&x_rss[2], &w_rss[2])?;

        out0.z_shares[0] = out0.z_shares[0].add(Fp61::ONE);

        let z0 = nodes[0].matmul_phase2_complete(&out0, &out1)?;
        let z1 = nodes[1].matmul_phase2_complete(&out1, &out2)?;
        let z2 = nodes[2].matmul_phase2_complete(&out2, &out0)?;

        let res = execute_zk_matrix_mac_check_3party(&mut nodes, &[z0, z1, z2]);
        assert_eq!(res, Err(MpcRssError::SpdzMacForgeryDetected));
        assert!(nodes[0].is_aborted());
        assert!(nodes[1].is_aborted());
        assert!(nodes[2].is_aborted());
        assert_eq!(nodes[1].telemetry().mac_forgeries_detected, 1);
        assert_eq!(nodes[1].key_share().delta, RssShareExt2::ZERO);
        Ok(())
    }

    #[test]
    fn replicated_open_detects_inconsistent_party_share() -> Result<(), MpcRssError> {
        let session_id = 0x504D_0023_0000_0003u64;
        let (delta, mut nodes) = make_3party_nodes(session_id)?;
        let mut prg = Blake3Prg::new([0x99; 32], session_id);

        let x_clear = [Fp61::from_u64_reduced(19)];
        let w_clear = [Fp61::from_u64_reduced(29)];
        let x_rss = deal_matrix(1, 1, &x_clear, delta, &mut prg)?;
        let w_rss = deal_matrix(1, 1, &w_clear, delta, &mut prg)?;

        let out0 = nodes[0].matmul_phase1_outbound(&x_rss[0], &w_rss[0])?;
        let out1 = nodes[1].matmul_phase1_outbound(&x_rss[1], &w_rss[1])?;
        let out2 = nodes[2].matmul_phase1_outbound(&x_rss[2], &w_rss[2])?;

        let mut z0 = nodes[0].matmul_phase2_complete(&out0, &out1)?;
        let z1 = nodes[1].matmul_phase2_complete(&out1, &out2)?;
        let z2 = nodes[2].matmul_phase2_complete(&out2, &out0)?;

        z0.values[0].share_a = z0.values[0].share_a.add(Fp61::ONE);

        let res = execute_zk_matrix_mac_check_3party(&mut nodes, &[z0, z1, z2]);
        assert_eq!(
            res,
            Err(MpcRssError::ReplicationMismatch {
                conflicting_pair: (PartyId::P2, PartyId::P0),
            })
        );
        assert!(nodes[1].is_aborted());
        Ok(())
    }

    #[test]
    fn public_constant_add_and_wire_control_roundtrip() -> Result<(), MpcRssError> {
        let session_id = 0x504D_0023_0000_0004u64;
        let (delta, nodes) = make_3party_nodes(session_id)?;
        let mut prg = Blake3Prg::new([0x55; 32], session_id);
        let secret = Fp61::from_u64_reduced(1000);
        let c = Fp61::from_u64_reduced(337);
        let shares = deal_scalar(secret, delta, &mut prg);
        let shifted = [
            shares[0].add_public_constant(c, nodes[0].key_share()),
            shares[1].add_public_constant(c, nodes[1].key_share()),
            shares[2].add_public_constant(c, nodes[2].key_share()),
        ];
        let val = reconstruct_verified_fp61(&[shifted[0].value, shifted[1].value, shifted[2].value])?;
        let mac = reconstruct_verified_ext2(&[shifted[0].mac, shifted[1].mac, shifted[2].mac])?;
        assert_eq!(val, Fp61::from_u64_reduced(1337));
        assert_eq!(mac, delta.mul_base(val));

        let c_buf = encode_mac_commit(session_id, 7, PartyId::P0, PartyId::P1, &[0xAB; 32]);
        let (ch, c_dec) = decode_mac_commit(c_buf.as_slice())?;
        assert_eq!(ch.session_id, session_id);
        assert_eq!(c_dec, [0xAB; 32]);

        let o_buf = encode_mac_open(session_id, 7, PartyId::P0, PartyId::P1, mac, &[0xCD; 32]);
        let (_, sigma_dec, nonce_dec) = decode_mac_open(o_buf.as_slice())?;
        assert_eq!(sigma_dec, mac);
        assert_eq!(nonce_dec, [0xCD; 32]);

        let r_buf = encode_replicated_open_ext2(
            session_id,
            7,
            PartyId::P2,
            PartyId::P0,
            shifted[2].mac,
        );
        let (_, share_dec) = decode_replicated_open_ext2(r_buf.as_slice())?;
        assert_eq!(share_dec, shifted[2].mac);
        Ok(())
    }
}

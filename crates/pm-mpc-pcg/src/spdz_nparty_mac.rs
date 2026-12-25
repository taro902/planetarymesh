use alloc::vec::Vec;
use core::hint::black_box;

use crate::dual_lpn_expander::AuthBeaverTripleShare;
use crate::ggm_punctured_prf::blake3_hash_32;
use crate::{
    Fp61, Fp61Ext2, MAX_PARTIES, MIN_PARTIES, PCG_EXPANDED_OUTPUT_BYTES, PCG_GGM_DEPTH,
    PCG_NUM_BLOCKS, PCG_PRANGE_ISD_SECURITY_BITS, PCG_TOTAL_SEED_BYTES, PcgMpcError,
    SAB_CL13_MAGIC, SAB_CL13_VERSION, SAB_CL13_WORD_COUNT, SAB_CL13_WORD_OFFSET,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthShare {
    pub value: Fp61,
    pub mac: Fp61Ext2,
}

impl AuthShare {
    pub const ZERO: Self = Self {
        value: Fp61::ZERO,
        mac: Fp61Ext2::ZERO,
    };

    #[inline]
    pub const fn new(value: Fp61, mac: Fp61Ext2) -> Self {
        Self { value, mac }
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value.add(rhs.value),
            mac: self.mac.add(rhs.mac),
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            value: self.value.sub(rhs.value),
            mac: self.mac.sub(rhs.mac),
        }
    }

    #[inline]
    pub const fn scale_public(self, alpha: Fp61) -> Self {
        Self {
            value: self.value.mul(alpha),
            mac: self.mac.mul_base(alpha),
        }
    }

    #[inline]
    pub const fn add_public(self, party_id: u8, c: Fp61, delta_share: Fp61Ext2) -> Self {
        let value = if party_id == 0 {
            self.value.add(c)
        } else {
            self.value
        };
        let mac = self.mac.add(delta_share.mul_base(c));
        Self { value, mac }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BeaverMaskedOpening {
    pub party_id: u8,
    pub d_share: Fp61,
    pub e_share: Fp61,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OpenedAuthItem {
    pub opened_value: Fp61,
    pub mac_share: Fp61Ext2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MacCommitment {
    pub party_id: u8,
    pub digest: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MacOpening {
    pub party_id: u8,
    pub sigma: Fp61Ext2,
    pub salt: [u8; 16],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MacCheckOutcome {
    Verified,
    IdentifiableCommitmentAbort { culprit_party: u8 },
    MacForgeryAbort { residual: Fp61Ext2 },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SpdzPartyState {
    pub party_id: u8,
    pub num_parties: u8,
    delta_share: Fp61Ext2,
    pub aborted: bool,
    pub delta_zeroized: bool,
    pub triples_consumed: u32,
    pub mac_checks_passed: u32,
    pub aborts_triggered: u32,
    pub last_culprit: i32,
}

impl SpdzPartyState {
    pub fn new(
        party_id: u8,
        num_parties: u8,
        delta_share: Fp61Ext2,
    ) -> Result<Self, PcgMpcError> {
        let n = num_parties as usize;
        if !(MIN_PARTIES..=MAX_PARTIES).contains(&n) {
            return Err(PcgMpcError::InvalidPartyCount);
        }
        if (party_id as usize) >= n {
            return Err(PcgMpcError::InvalidPartyId);
        }
        Ok(Self {
            party_id,
            num_parties,
            delta_share,
            aborted: false,
            delta_zeroized: false,
            triples_consumed: 0,
            mac_checks_passed: 0,
            aborts_triggered: 0,
            last_culprit: -1,
        })
    }

    #[inline]
    pub const fn delta_share(&self) -> Result<Fp61Ext2, PcgMpcError> {
        if self.aborted || self.delta_zeroized {
            Err(PcgMpcError::SessionAborted)
        } else {
            Ok(self.delta_share)
        }
    }

    #[inline]
    pub const fn raw_delta_for_audit(&self) -> Fp61Ext2 {
        self.delta_share
    }

    pub fn zeroize_delta(&mut self, culprit_party: Option<u8>) {
        self.delta_share = Fp61Ext2::ZERO;
        let _ = black_box(self.delta_share);
        self.aborted = true;
        self.delta_zeroized = true;
        self.aborts_triggered = self.aborts_triggered.saturating_add(1);
        if let Some(c) = culprit_party {
            self.last_culprit = c as i32;
        }
    }

    pub fn beaver_prepare_round1(
        &self,
        x: AuthShare,
        y: AuthShare,
        triple: &AuthBeaverTripleShare,
    ) -> Result<(BeaverMaskedOpening, AuthShare, AuthShare), PcgMpcError> {
        if self.aborted || self.delta_zeroized {
            return Err(PcgMpcError::SessionAborted);
        }
        let d_auth = AuthShare::new(x.value.sub(triple.a), x.mac.sub(triple.mac_a));
        let e_auth = AuthShare::new(y.value.sub(triple.b), y.mac.sub(triple.mac_b));
        Ok((
            BeaverMaskedOpening {
                party_id: self.party_id,
                d_share: d_auth.value,
                e_share: e_auth.value,
            },
            d_auth,
            e_auth,
        ))
    }

    pub fn beaver_complete_online(
        &mut self,
        triple: &AuthBeaverTripleShare,
        all_openings: &[BeaverMaskedOpening],
    ) -> Result<(AuthShare, Fp61, Fp61), PcgMpcError> {
        if self.aborted || self.delta_zeroized {
            return Err(PcgMpcError::SessionAborted);
        }
        if all_openings.len() != self.num_parties as usize {
            return Err(PcgMpcError::InvalidPartyCount);
        }
        let mut d_pub = Fp61::ZERO;
        let mut e_pub = Fp61::ZERO;
        let mut seen_mask = 0u32;
        let mut i = 0usize;
        while i < all_openings.len() {
            let pid = all_openings[i].party_id as usize;
            if pid >= self.num_parties as usize {
                return Err(PcgMpcError::InvalidPartyId);
            }
            let bit = 1u32 << pid;
            if (seen_mask & bit) != 0 {
                return Err(PcgMpcError::InvalidPartyId);
            }
            seen_mask |= bit;
            d_pub = d_pub.add(all_openings[i].d_share);
            e_pub = e_pub.add(all_openings[i].e_share);
            i += 1;
        }
        let a_share = AuthShare::new(triple.a, triple.mac_a);
        let b_share = AuthShare::new(triple.b, triple.mac_b);
        let c_share = AuthShare::new(triple.c, triple.mac_c);
        let prod = c_share
            .add(b_share.scale_public(d_pub))
            .add(a_share.scale_public(e_pub))
            .add_public(self.party_id, d_pub.mul(e_pub), self.delta_share);
        self.triples_consumed = self.triples_consumed.saturating_add(1);
        Ok((prod, d_pub, e_pub))
    }

    pub fn compute_batch_mac_sigma(
        &self,
        session_id: u64,
        epoch: u32,
        items: &[OpenedAuthItem],
    ) -> Result<Fp61Ext2, PcgMpcError> {
        if self.aborted || self.delta_zeroized {
            return Err(PcgMpcError::SessionAborted);
        }
        if items.is_empty() {
            return Err(PcgMpcError::InvalidDimension);
        }
        let transcript = derive_batch_transcript(session_id, epoch, items);
        let mut y_agg = Fp61Ext2::ZERO;
        let mut m_agg = Fp61Ext2::ZERO;
        let mut k = 0usize;
        while k < items.len() {
            let chi = derive_fiat_shamir_ext2(&transcript, k as u32);
            y_agg = y_agg.add(chi.mul_base(items[k].opened_value));
            m_agg = m_agg.add(chi.mul(items[k].mac_share));
            k += 1;
        }
        Ok(m_agg.sub(self.delta_share.mul(y_agg)))
    }

    pub fn verify_commit_then_open_batch(
        &mut self,
        session_id: u64,
        epoch: u32,
        commits: &[MacCommitment],
        openings: &[MacOpening],
    ) -> Result<MacCheckOutcome, PcgMpcError> {
        if self.aborted || self.delta_zeroized {
            return Err(PcgMpcError::SessionAborted);
        }
        let n = self.num_parties as usize;
        if commits.len() != n || openings.len() != n {
            return Err(PcgMpcError::InvalidPartyCount);
        }
        let mut commit_by_party = [[0u8; 32]; MAX_PARTIES];
        let mut commit_mask = 0u32;
        let mut i = 0usize;
        while i < n {
            let pid = commits[i].party_id as usize;
            if pid >= n {
                return Err(PcgMpcError::InvalidPartyId);
            }
            let bit = 1u32 << pid;
            if (commit_mask & bit) != 0 {
                return Err(PcgMpcError::InvalidPartyId);
            }
            commit_mask |= bit;
            commit_by_party[pid] = commits[i].digest;
            i += 1;
        }

        let mut open_mask = 0u32;
        let mut residual = Fp61Ext2::ZERO;
        let mut j = 0usize;
        while j < n {
            let pid = openings[j].party_id as usize;
            if pid >= n {
                return Err(PcgMpcError::InvalidPartyId);
            }
            let bit = 1u32 << pid;
            if (open_mask & bit) != 0 {
                return Err(PcgMpcError::InvalidPartyId);
            }
            open_mask |= bit;
            let expected = compute_mac_commitment(
                session_id,
                epoch,
                openings[j].party_id,
                openings[j].sigma,
                &openings[j].salt,
            );
            if !ct_eq_32(&expected, &commit_by_party[pid]) {
                self.zeroize_delta(Some(openings[j].party_id));
                return Ok(MacCheckOutcome::IdentifiableCommitmentAbort {
                    culprit_party: openings[j].party_id,
                });
            }
            residual = residual.add(openings[j].sigma);
            j += 1;
        }

        if black_box(residual.c0.raw() | residual.c1.raw()) != 0 {
            self.zeroize_delta(None);
            return Ok(MacCheckOutcome::MacForgeryAbort { residual });
        }

        self.mac_checks_passed = self.mac_checks_passed.saturating_add(1);
        Ok(MacCheckOutcome::Verified)
    }

    pub fn to_sab_cl13_telemetry(
        &self,
        seed_chunks_rx: u32,
        ole_correlations_ready: u32,
    ) -> SabCl13PcgTelemetry {
        SabCl13PcgTelemetry {
            magic: SAB_CL13_MAGIC,
            version: SAB_CL13_VERSION,
            num_parties: self.num_parties as u32,
            dishonest_threshold: (self.num_parties as u32).saturating_sub(1),
            pcg_blocks: PCG_NUM_BLOCKS as u32,
            ggm_depth: PCG_GGM_DEPTH as u32,
            seed_chunks_rx,
            ole_correlations_ready,
            triples_consumed: self.triples_consumed,
            mac_checks_passed: self.mac_checks_passed,
            aborts_triggered: self.aborts_triggered,
            culprit_party: self.last_culprit,
            delta_zeroized: if self.delta_zeroized { 1 } else { 0 },
            prange_isd_bits: PCG_PRANGE_ISD_SECURITY_BITS,
            seed_bytes: PCG_TOTAL_SEED_BYTES as u32,
            expanded_bytes: PCG_EXPANDED_OUTPUT_BYTES as u32,
        }
    }
}

#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    black_box(diff) == 0
}

pub fn compute_mac_commitment(
    session_id: u64,
    epoch: u32,
    party_id: u8,
    sigma: Fp61Ext2,
    salt: &[u8; 16],
) -> [u8; 32] {
    let mut buf = [0u8; 49];
    buf[0] = b'S';
    buf[1] = b'P';
    buf[2] = b'D';
    buf[3] = b'Z';
    let sb = session_id.to_be_bytes();
    let mut i = 0usize;
    while i < 8 {
        buf[4 + i] = sb[i];
        i += 1;
    }
    let eb = epoch.to_be_bytes();
    buf[12] = eb[0];
    buf[13] = eb[1];
    buf[14] = eb[2];
    buf[15] = eb[3];
    buf[16] = party_id;
    let sig_b = sigma.to_le_bytes();
    let mut j = 0usize;
    while j < 16 {
        buf[17 + j] = sig_b[j];
        j += 1;
    }
    let mut k = 0usize;
    while k < 16 {
        buf[33 + k] = salt[k];
        k += 1;
    }
    blake3_hash_32(&buf)
}

fn derive_batch_transcript(session_id: u64, epoch: u32, items: &[OpenedAuthItem]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(16 + items.len() * 8);
    buf.extend_from_slice(b"BMAC");
    buf.extend_from_slice(&session_id.to_be_bytes());
    buf.extend_from_slice(&epoch.to_be_bytes());
    let mut i = 0usize;
    while i < items.len() {
        buf.extend_from_slice(&items[i].opened_value.to_le_bytes());
        i += 1;
    }
    blake3_hash_32(&buf)
}

fn derive_fiat_shamir_ext2(transcript: &[u8; 32], idx: u32) -> Fp61Ext2 {
    let mut buf = [0u8; 36];
    let mut i = 0usize;
    while i < 32 {
        buf[i] = transcript[i];
        i += 1;
    }
    let ib = idx.to_be_bytes();
    buf[32] = ib[0];
    buf[33] = ib[1];
    buf[34] = ib[2];
    buf[35] = ib[3];
    let d = blake3_hash_32(&buf);
    let w0 = u64::from_le_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]);
    let w1 = u64::from_le_bytes([d[8], d[9], d[10], d[11], d[12], d[13], d[14], d[15]]);
    let c0 = Fp61::from_u64_reduced(w0);
    let c1 = Fp61::from_u64_reduced(w1);
    if c0 == Fp61::ZERO && c1 == Fp61::ZERO {
        Fp61Ext2::ONE
    } else {
        Fp61Ext2::new(c0, c1)
    }
}

pub fn share_secret_authenticated(
    secret: Fp61,
    delta_shares: &[Fp61Ext2],
    nonce: &[u8; 32],
) -> Result<Vec<AuthShare>, PcgMpcError> {
    let n = delta_shares.len();
    if !(MIN_PARTIES..=MAX_PARTIES).contains(&n) {
        return Err(PcgMpcError::InvalidPartyCount);
    }
    let mut global_delta = Fp61Ext2::ZERO;
    let mut i = 0usize;
    while i < n {
        global_delta = global_delta.add(delta_shares[i]);
        i += 1;
    }
    let target_mac = global_delta.mul_base(secret);
    let mut shares = Vec::with_capacity(n);
    let mut val_acc = Fp61::ZERO;
    let mut mac_acc = Fp61Ext2::ZERO;
    let mut p = 0usize;
    while p + 1 < n {
        let mut msg = [0u8; 36];
        let mut k = 0usize;
        while k < 32 {
            msg[k] = nonce[k];
            k += 1;
        }
        msg[32] = p as u8;
        msg[33] = n as u8;
        msg[34] = b'S';
        msg[35] = b'H';
        let d = blake3_hash_32(&msg);
        let v = Fp61::from_u64_reduced(u64::from_le_bytes([
            d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7],
        ]));
        let m0 = Fp61::from_u64_reduced(u64::from_le_bytes([
            d[8], d[9], d[10], d[11], d[12], d[13], d[14], d[15],
        ]));
        let m1 = Fp61::from_u64_reduced(u64::from_le_bytes([
            d[16], d[17], d[18], d[19], d[20], d[21], d[22], d[23],
        ]));
        let m = Fp61Ext2::new(m0, m1);
        val_acc = val_acc.add(v);
        mac_acc = mac_acc.add(m);
        shares.push(AuthShare::new(v, m));
        p += 1;
    }
    shares.push(AuthShare::new(secret.sub(val_acc), target_mac.sub(mac_acc)));
    Ok(shares)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl13PcgTelemetry {
    pub magic: u32,
    pub version: u32,
    pub num_parties: u32,
    pub dishonest_threshold: u32,
    pub pcg_blocks: u32,
    pub ggm_depth: u32,
    pub seed_chunks_rx: u32,
    pub ole_correlations_ready: u32,
    pub triples_consumed: u32,
    pub mac_checks_passed: u32,
    pub aborts_triggered: u32,
    pub culprit_party: i32,
    pub delta_zeroized: u32,
    pub prange_isd_bits: u32,
    pub seed_bytes: u32,
    pub expanded_bytes: u32,
}

impl SabCl13PcgTelemetry {
    pub fn write_to_sab_cl13(&self, sab_words: &mut [i32]) -> Result<(), PcgMpcError> {
        let end = SAB_CL13_WORD_OFFSET + SAB_CL13_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PcgMpcError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL13_WORD_OFFSET;
        sab_words[base] = self.magic as i32;
        sab_words[base + 1] = self.version as i32;
        sab_words[base + 2] = self.num_parties as i32;
        sab_words[base + 3] = self.dishonest_threshold as i32;
        sab_words[base + 4] = self.pcg_blocks as i32;
        sab_words[base + 5] = self.ggm_depth as i32;
        sab_words[base + 6] = self.seed_chunks_rx as i32;
        sab_words[base + 7] = self.ole_correlations_ready as i32;
        sab_words[base + 8] = self.triples_consumed as i32;
        sab_words[base + 9] = self.mac_checks_passed as i32;
        sab_words[base + 10] = self.aborts_triggered as i32;
        sab_words[base + 11] = self.culprit_party;
        sab_words[base + 12] = self.delta_zeroized as i32;
        sab_words[base + 13] = self.prange_isd_bits as i32;
        sab_words[base + 14] = self.seed_bytes as i32;
        sab_words[base + 15] = self.expanded_bytes as i32;
        let mut i = 16usize;
        while i < SAB_CL13_WORD_COUNT {
            sab_words[base + i] = 0;
            i += 1;
        }
        Ok(())
    }

    pub fn read_from_sab_cl13(sab_words: &[i32]) -> Result<Self, PcgMpcError> {
        let end = SAB_CL13_WORD_OFFSET + SAB_CL13_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PcgMpcError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL13_WORD_OFFSET;
        let magic = sab_words[base] as u32;
        let version = sab_words[base + 1] as u32;
        if magic != SAB_CL13_MAGIC || version != SAB_CL13_VERSION {
            return Err(PcgMpcError::InvalidTelemetryHeader);
        }
        Ok(Self {
            magic,
            version,
            num_parties: sab_words[base + 2] as u32,
            dishonest_threshold: sab_words[base + 3] as u32,
            pcg_blocks: sab_words[base + 4] as u32,
            ggm_depth: sab_words[base + 5] as u32,
            seed_chunks_rx: sab_words[base + 6] as u32,
            ole_correlations_ready: sab_words[base + 7] as u32,
            triples_consumed: sab_words[base + 8] as u32,
            mac_checks_passed: sab_words[base + 9] as u32,
            aborts_triggered: sab_words[base + 10] as u32,
            culprit_party: sab_words[base + 11],
            delta_zeroized: sab_words[base + 12] as u32,
            prange_isd_bits: sab_words[base + 13] as u32,
            seed_bytes: sab_words[base + 14] as u32,
            expanded_bytes: sab_words[base + 15] as u32,
        })
    }
}

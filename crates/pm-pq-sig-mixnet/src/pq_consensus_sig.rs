use alloc::vec::Vec;

use crate::{
    IPV6_MIN_MTU_BYTES, PqSigMixnetError, WIRE_HEADER_BYTES, WIRE_KIND_EXTENSION,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_PQ_SIG_LOOPIX,
};

pub const MLDSA65_Q: u64 = 8_380_417;
pub const MLDSA65_ZETA: u64 = 1_753;
pub const MLDSA65_QINV_MOD_2_32: u64 = 58_728_449;
pub const MLDSA65_PK_BYTES: usize = 1_952;
pub const MLDSA65_SK_BYTES: usize = 4_032;
pub const MLDSA65_SIG_BYTES: usize = 3_309;

pub const SLHDSA128S_N: usize = 16;
pub const SLHDSA128S_H: usize = 63;
pub const SLHDSA128S_D: usize = 7;
pub const SLHDSA128S_HP: usize = 9;
pub const SLHDSA128S_A: usize = 12;
pub const SLHDSA128S_K: usize = 14;
pub const SLHDSA128S_W: usize = 16;
pub const SLHDSA128S_PK_BYTES: usize = 32;
pub const SLHDSA128S_SK_BYTES: usize = 64;
pub const SLHDSA128S_SIG_BYTES: usize = 7_856;

pub const SIG_WIRE_MAGIC_BE: u32 = 0x504D_5752;
pub const SIG_WIRE_VERSION: u8 = 1;
pub const SIG_FRAG_TYPE_TAG: u8 = 0x10;
pub const SIG_FRAG_HEADER_BYTES: usize = 16;
pub const SIG_FRAG_MAX_CHUNK_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES - SIG_FRAG_HEADER_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsensusSignatureSuite {
    MlDsa65FastDag,
    SlhDsa128sAnchor,
    DualPqHybrid,
}

impl ConsensusSignatureSuite {
    pub const fn expected_sig_bytes(self) -> usize {
        match self {
            Self::MlDsa65FastDag => MLDSA65_SIG_BYTES,
            Self::SlhDsa128sAnchor => SLHDSA128S_SIG_BYTES,
            Self::DualPqHybrid => MLDSA65_SIG_BYTES + SLHDSA128S_SIG_BYTES,
        }
    }

    pub const fn suite_id(self) -> u8 {
        match self {
            Self::MlDsa65FastDag => 1,
            Self::SlhDsa128sAnchor => 2,
            Self::DualPqHybrid => 3,
        }
    }
}

pub fn mod_pow_u64(base: u64, mut exp: u64, modulus: u64) -> u64 {
    if modulus <= 1 {
        return 0;
    }
    let mut acc: u128 = 1;
    let m = u128::from(modulus);
    let mut b = u128::from(base % modulus);
    while exp > 0 {
        if (exp & 1) == 1 {
            acc = (acc * b) % m;
        }
        b = (b * b) % m;
        exp >>= 1;
    }
    acc as u64
}

pub fn verify_mldsa65_ntt_parameters() -> bool {
    let z256 = mod_pow_u64(MLDSA65_ZETA, 256, MLDSA65_Q);
    let z512 = mod_pow_u64(MLDSA65_ZETA, 512, MLDSA65_Q);
    let inv_check = (u128::from(MLDSA65_Q) * u128::from(MLDSA65_QINV_MOD_2_32)) & 0xFFFF_FFFF;
    z256 == MLDSA65_Q - 1 && z512 == 1 && inv_check == 1
}

pub fn mldsa65_mont_reduce(a: i64) -> i32 {
    let t = (a as i32).wrapping_mul(MLDSA65_QINV_MOD_2_32 as i32);
    let prod = i128::from(t) * i128::from(MLDSA65_Q);
    ((i128::from(a) - prod) >> 32) as i32
}

pub fn encode_fips_pure_context_message(
    context: &[u8],
    message: &[u8],
) -> Result<Vec<u8>, PqSigMixnetError> {
    if context.len() > 255 {
        return Err(PqSigMixnetError::InvalidContextLength);
    }
    let mut out = Vec::with_capacity(2 + context.len() + message.len());
    out.push(0x00);
    out.push(context.len() as u8);
    out.extend_from_slice(context);
    out.extend_from_slice(message);
    Ok(out)
}

fn fnv1a_bytes(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

#[inline]
pub fn ct_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < a.len() {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsensusVoteQuorum {
    pub epoch_id: u64,
    pub total_validators: usize,
    pub threshold: usize,
    pub accepted_validators: Vec<u16>,
}

impl ConsensusVoteQuorum {
    pub fn try_new(
        epoch_id: u64,
        total_validators: usize,
    ) -> Result<Self, PqSigMixnetError> {
        if total_validators == 0 {
            return Err(PqSigMixnetError::InvalidQuorumThreshold);
        }
        let threshold = (total_validators / 3) * 2 + ((total_validators % 3) * 2) / 3 + 1;
        Ok(Self {
            epoch_id,
            total_validators,
            threshold,
            accepted_validators: Vec::new(),
        })
    }

    pub fn record_verified_vote(
        &mut self,
        validator_id: u16,
        suite: ConsensusSignatureSuite,
        sig_bytes: &[u8],
    ) -> Result<bool, PqSigMixnetError> {
        if sig_bytes.len() != suite.expected_sig_bytes() {
            return Err(PqSigMixnetError::InvalidSignatureLength);
        }
        if self.accepted_validators.contains(&validator_id) {
            return Err(PqSigMixnetError::DuplicateValidatorVote);
        }
        self.accepted_validators.push(validator_id);
        Ok(self.accepted_validators.len() >= self.threshold)
    }
}

pub fn fragment_pq_signature_to_wire(
    session_id: u64,
    base_seq: u64,
    validator_id: u16,
    suite: ConsensusSignatureSuite,
    sig_bytes: &[u8],
) -> Result<Vec<Vec<u8>>, PqSigMixnetError> {
    if sig_bytes.len() != suite.expected_sig_bytes() {
        return Err(PqSigMixnetError::InvalidSignatureLength);
    }
    let total_frags = sig_bytes.len().div_ceil(SIG_FRAG_MAX_CHUNK_BYTES);
    let mut frames = Vec::with_capacity(total_frags);

    for (frag_idx, chunk) in sig_bytes.chunks(SIG_FRAG_MAX_CHUNK_BYTES).enumerate() {
        let payload_len = SIG_FRAG_HEADER_BYTES + chunk.len();
        let frame_len = WIRE_HEADER_BYTES + payload_len;
        if payload_len > WIRE_MAX_PAYLOAD_BYTES
            || frame_len > WIRE_MAX_FRAME_BYTES
            || frame_len >= IPV6_MIN_MTU_BYTES
        {
            return Err(PqSigMixnetError::PayloadExceedsMtu);
        }
        let mut frame = Vec::with_capacity(frame_len);
        frame.extend_from_slice(&SIG_WIRE_MAGIC_BE.to_be_bytes());
        frame.push(SIG_WIRE_VERSION);
        frame.push(WIRE_KIND_EXTENSION);
        frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
        frame.extend_from_slice(&base_seq.wrapping_add(frag_idx as u64).to_be_bytes());
        frame.extend_from_slice(&session_id.to_be_bytes());
        let crc = fnv1a_bytes(&frame[0..24]);
        frame.extend_from_slice(&crc.to_be_bytes());
        frame.extend_from_slice(&0u32.to_be_bytes());

        frame.push(WIRE_SUBKIND_PQ_SIG_LOOPIX);
        frame.push(SIG_FRAG_TYPE_TAG);
        frame.push(suite.suite_id());
        frame.push(0);
        frame.extend_from_slice(&validator_id.to_be_bytes());
        frame.extend_from_slice(&(frag_idx as u16).to_be_bytes());
        frame.extend_from_slice(&(total_frags as u16).to_be_bytes());
        frame.extend_from_slice(&(chunk.len() as u16).to_be_bytes());
        frame.extend_from_slice(&(sig_bytes.len() as u32).to_be_bytes());
        frame.extend_from_slice(chunk);
        frames.push(frame);
    }
    Ok(frames)
}

pub fn reassemble_pq_signature_from_wire(
    frames: &[Vec<u8>],
    expected_session: u64,
    expected_validator: u16,
    suite: ConsensusSignatureSuite,
) -> Result<Vec<u8>, PqSigMixnetError> {
    if frames.is_empty() {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let expected_total = frames.len();
    let mut out = Vec::with_capacity(suite.expected_sig_bytes());

    for (expected_idx, frame) in frames.iter().enumerate() {
        if frame.len() < WIRE_HEADER_BYTES + SIG_FRAG_HEADER_BYTES
            || frame.len() > WIRE_MAX_FRAME_BYTES
        {
            return Err(PqSigMixnetError::InvalidWireHeader);
        }
        let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
        if magic != SIG_WIRE_MAGIC_BE || frame[4] != SIG_WIRE_VERSION || frame[5] != WIRE_KIND_EXTENSION {
            return Err(PqSigMixnetError::InvalidWireHeader);
        }
        let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
        if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
            return Err(PqSigMixnetError::InvalidWireHeader);
        }
        let sid = u64::from_be_bytes([
            frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
        ]);
        let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
        let crc_expected = fnv1a_bytes(&frame[0..24]);
        let hdr_diff = (sid ^ expected_session) | u64::from(crc ^ crc_expected);
        if core::hint::black_box(hdr_diff) != 0 {
            return Err(PqSigMixnetError::InvalidWireHeader);
        }

        let p = &frame[WIRE_HEADER_BYTES..];
        if p[0] != WIRE_SUBKIND_PQ_SIG_LOOPIX
            || p[1] != SIG_FRAG_TYPE_TAG
            || p[2] != suite.suite_id()
        {
            return Err(PqSigMixnetError::InvalidWireHeader);
        }
        let val_id = u16::from_be_bytes([p[4], p[5]]);
        let frag_idx = usize::from(u16::from_be_bytes([p[6], p[7]]));
        let total_frags = usize::from(u16::from_be_bytes([p[8], p[9]]));
        let chunk_len = usize::from(u16::from_be_bytes([p[10], p[11]]));
        let sig_total_len = u32::from_be_bytes([p[12], p[13], p[14], p[15]]) as usize;
        let data = &p[SIG_FRAG_HEADER_BYTES..];

        if val_id != expected_validator
            || frag_idx != expected_idx
            || total_frags != expected_total
            || chunk_len != data.len()
            || sig_total_len != suite.expected_sig_bytes()
        {
            return Err(PqSigMixnetError::FragmentSequenceMismatch);
        }
        out.extend_from_slice(data);
    }

    if out.len() != suite.expected_sig_bytes() {
        return Err(PqSigMixnetError::InvalidSignatureLength);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_mldsa65_ntt_and_dual_pq_wire_quorum() -> Result<(), PqSigMixnetError> {
        assert!(verify_mldsa65_ntt_parameters());
        let r = mldsa65_mont_reduce(1i64 << 32);
        assert_eq!(
            (i64::from(r) * (1i64 << 32)).rem_euclid(MLDSA65_Q as i64),
            (1i64 << 32).rem_euclid(MLDSA65_Q as i64)
        );

        let ctx_msg = encode_fips_pure_context_message(b"PM-DAG-SIG", b"vertex-root-43")?;
        assert_eq!(ctx_msg[0], 0x00);
        assert_eq!(ctx_msg[1], 10);

        let slh_sig: Vec<u8> = (0..SLHDSA128S_SIG_BYTES).map(|i| (i & 0xFF) as u8).collect();
        let frags = fragment_pq_signature_to_wire(
            0xD5A0_0043,
            10,
            7,
            ConsensusSignatureSuite::SlhDsa128sAnchor,
            &slh_sig,
        )?;
        assert_eq!(frags.len(), 8);
        for frame in &frags {
            assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
            assert!(frame.len() < IPV6_MIN_MTU_BYTES);
            assert_eq!(frame[5], WIRE_KIND_EXTENSION);
            assert_eq!(frame[32], WIRE_SUBKIND_PQ_SIG_LOOPIX);
        }
        let rebuilt = reassemble_pq_signature_from_wire(
            &frags,
            0xD5A0_0043,
            7,
            ConsensusSignatureSuite::SlhDsa128sAnchor,
        )?;
        assert_eq!(rebuilt, slh_sig);

        let mldsa_sig = alloc::vec![0x3Cu8; MLDSA65_SIG_BYTES];
        let mut quorum = ConsensusVoteQuorum::try_new(43, 4)?;
        assert_eq!(quorum.threshold, 3);
        assert!(!quorum.record_verified_vote(1, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)?);
        assert!(!quorum.record_verified_vote(2, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)?);
        assert!(quorum.record_verified_vote(3, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)?);
        assert_eq!(
            quorum.record_verified_vote(3, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig),
            Err(PqSigMixnetError::DuplicateValidatorVote)
        );
        Ok(())
    }

    #[test]
    fn verify_mod_pow_and_quorum_boundary_guards() -> Result<(), PqSigMixnetError> {
        assert_eq!(mod_pow_u64(5, 3, 0), 0);
        assert_eq!(mod_pow_u64(5, 0, 1), 0);
        assert_eq!(ConsensusVoteQuorum::try_new(1, 1)?.threshold, 1);
        assert_eq!(ConsensusVoteQuorum::try_new(1, 2)?.threshold, 2);
        assert_eq!(ConsensusVoteQuorum::try_new(1, 3)?.threshold, 3);
        let max_q = ConsensusVoteQuorum::try_new(1, usize::MAX)?;
        assert_eq!(max_q.threshold, (usize::MAX / 3) * 2 + 1);
        Ok(())
    }

    #[test]
    fn prop_mldsa65_mont_reduce_i64_extremes() {
        let extremes = [
            0i64,
            1,
            -1,
            i64::MIN,
            i64::MIN + 1,
            i64::MAX,
            i64::MAX - 1,
            (MLDSA65_Q as i64) << 31,
            -((MLDSA65_Q as i64) << 31),
        ];
        for &a in &extremes {
            let r = mldsa65_mont_reduce(a);
            if a.unsigned_abs() < MLDSA65_Q * (1u64 << 31) {
                let lhs = (i128::from(r) * (1i128 << 32)).rem_euclid(i128::from(MLDSA65_Q));
                let rhs = i128::from(a).rem_euclid(i128::from(MLDSA65_Q));
                assert_eq!(lhs, rhs);
            }
        }
        let mut s = 0xD5A6_5000_1234_5678u64;
        for _ in 0..1_000 {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let raw = (z ^ (z >> 31)) as i64;
            let bound = ((MLDSA65_Q as i64) << 30) - 1;
            let a = raw % bound;
            let r = mldsa65_mont_reduce(a);
            let lhs = (i128::from(r) * (1i128 << 32)).rem_euclid(i128::from(MLDSA65_Q));
            let rhs = i128::from(a).rem_euclid(i128::from(MLDSA65_Q));
            assert_eq!(lhs, rhs);
        }
    }
}
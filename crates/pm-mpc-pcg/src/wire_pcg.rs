use alloc::vec;
use alloc::vec::Vec;

use crate::{Fp61, Fp61Ext2, MAX_PARTIES, PCG_TOTAL_SEED_BYTES, PcgMpcError};

pub const WIRE_HEADER_LEN: usize = 32;
pub const MAX_WIRE_PAYLOAD: usize = 1120;
pub const MAX_WIRE_FRAME: usize = WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD;
pub const IPV6_MIN_MTU: usize = 1280;

pub const WIRE_KIND_MPC: u8 = 14;
pub const WIRE_SUBKIND_PCG_MPC: u8 = 0x04;

pub const MSG_PCG_SEED_CHUNK: u8 = 0x01;
pub const MSG_PCG_BEAVER_OPEN: u8 = 0x02;
pub const MSG_PCG_MAC_COMMIT: u8 = 0x03;
pub const MSG_PCG_MAC_OPEN: u8 = 0x04;

pub const PCG_WIRE_SUBHEADER_LEN: usize = 16;
pub const PCG_CHUNK_MAX_DATA: usize = MAX_WIRE_PAYLOAD - PCG_WIRE_SUBHEADER_LEN;
pub const PCG_SEED_CHUNKS: usize = 41;
pub const PCG_LAST_CHUNK_DATA: usize =
    PCG_TOTAL_SEED_BYTES - (PCG_SEED_CHUNKS - 1) * PCG_CHUNK_MAX_DATA;
pub const PCG_MAX_BEAVER_PAIRS_PER_FRAME: usize = PCG_CHUNK_MAX_DATA / 16;
pub const PCG_MAC_COMMIT_FRAME_LEN: usize = PCG_WIRE_SUBHEADER_LEN + 32;
pub const PCG_MAC_OPEN_FRAME_LEN: usize = PCG_WIRE_SUBHEADER_LEN + 32;

#[inline]
pub const fn expected_seed_chunk_len(chunk_idx: u8) -> Result<usize, PcgMpcError> {
    if (chunk_idx as usize) >= PCG_SEED_CHUNKS {
        return Err(PcgMpcError::IndexOutOfBounds);
    }
    if (chunk_idx as usize) + 1 == PCG_SEED_CHUNKS {
        Ok(PCG_LAST_CHUNK_DATA)
    } else {
        Ok(PCG_CHUNK_MAX_DATA)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcgSeedChunkHeader {
    pub session_id: u64,
    pub sender_party: u8,
    pub chunk_idx: u8,
    pub total_chunks: u8,
    pub data_len: u16,
}

pub fn encode_seed_chunk_frame(
    session_id: u64,
    sender_party: u8,
    full_seed: &[u8],
    chunk_idx: u8,
    out: &mut [u8],
) -> Result<usize, PcgMpcError> {
    if (sender_party as usize) >= MAX_PARTIES {
        return Err(PcgMpcError::InvalidPartyId);
    }
    if full_seed.len() != PCG_TOTAL_SEED_BYTES {
        return Err(PcgMpcError::InvalidSeedLength);
    }
    let data_len = expected_seed_chunk_len(chunk_idx)?;
    let total_len = PCG_WIRE_SUBHEADER_LEN + data_len;
    if total_len > MAX_WIRE_PAYLOAD || out.len() < total_len {
        return Err(PcgMpcError::InvalidWireFrame);
    }
    let offset = (chunk_idx as usize) * PCG_CHUNK_MAX_DATA;
    out[0] = WIRE_SUBKIND_PCG_MPC;
    out[1] = MSG_PCG_SEED_CHUNK;
    out[2] = sender_party;
    out[3] = chunk_idx;
    out[4] = PCG_SEED_CHUNKS as u8;
    out[5] = 0;
    let dl = (data_len as u16).to_be_bytes();
    out[6] = dl[0];
    out[7] = dl[1];
    let sid = session_id.to_be_bytes();
    let mut i = 0usize;
    while i < 8 {
        out[8 + i] = sid[i];
        i += 1;
    }
    let mut j = 0usize;
    while j < data_len {
        out[PCG_WIRE_SUBHEADER_LEN + j] = full_seed[offset + j];
        j += 1;
    }
    Ok(total_len)
}

pub fn decode_seed_chunk_frame(inp: &[u8]) -> Result<(PcgSeedChunkHeader, &[u8]), PcgMpcError> {
    if inp.len() < PCG_WIRE_SUBHEADER_LEN || inp.len() > MAX_WIRE_PAYLOAD {
        return Err(PcgMpcError::InvalidWireFrame);
    }
    if inp[0] != WIRE_SUBKIND_PCG_MPC || inp[1] != MSG_PCG_SEED_CHUNK {
        return Err(PcgMpcError::InvalidWireFrame);
    }
    let sender_party = inp[2];
    let chunk_idx = inp[3];
    let total_chunks = inp[4];
    if (sender_party as usize) >= MAX_PARTIES
        || total_chunks != PCG_SEED_CHUNKS as u8
        || inp[5] != 0
    {
        return Err(PcgMpcError::InvalidWireFrame);
    }
    let expected_len = expected_seed_chunk_len(chunk_idx)?;
    let data_len = u16::from_be_bytes([inp[6], inp[7]]);
    if (data_len as usize) != expected_len || inp.len() != PCG_WIRE_SUBHEADER_LEN + expected_len {
        return Err(PcgMpcError::InvalidWireFrame);
    }
    let session_id = u64::from_be_bytes([
        inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
    ]);
    Ok((
        PcgSeedChunkHeader {
            session_id,
            sender_party,
            chunk_idx,
            total_chunks,
            data_len,
        },
        &inp[PCG_WIRE_SUBHEADER_LEN..],
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PcgSeedReassembler {
    pub session_id: u64,
    pub sender_party: u8,
    received_mask: u64,
    received_count: u8,
    buffer: Vec<u8>,
}

impl PcgSeedReassembler {
    pub fn new(session_id: u64, sender_party: u8) -> Result<Self, PcgMpcError> {
        if (sender_party as usize) >= MAX_PARTIES {
            return Err(PcgMpcError::InvalidPartyId);
        }
        Ok(Self {
            session_id,
            sender_party,
            received_mask: 0,
            received_count: 0,
            buffer: vec![0u8; PCG_TOTAL_SEED_BYTES],
        })
    }

    pub fn push_chunk_frame(&mut self, frame: &[u8]) -> Result<u8, PcgMpcError> {
        let (hdr, data) = decode_seed_chunk_frame(frame)?;
        if hdr.session_id != self.session_id || hdr.sender_party != self.sender_party {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        let bit = 1u64 << hdr.chunk_idx;
        let offset = (hdr.chunk_idx as usize) * PCG_CHUNK_MAX_DATA;
        if (self.received_mask & bit) != 0 {
            let mut i = 0usize;
            while i < data.len() {
                if self.buffer[offset + i] != data[i] {
                    return Err(PcgMpcError::DuplicateConflictingChunk);
                }
                i += 1;
            }
            return Ok(self.received_count);
        }
        let mut i = 0usize;
        while i < data.len() {
            self.buffer[offset + i] = data[i];
            i += 1;
        }
        self.received_mask |= bit;
        self.received_count += 1;
        Ok(self.received_count)
    }

    #[inline]
    pub const fn chunks_received(&self) -> u8 {
        self.received_count
    }

    #[inline]
    pub const fn is_complete(&self) -> bool {
        let full_mask = (1u64 << PCG_SEED_CHUNKS) - 1;
        self.received_mask == full_mask && self.received_count == PCG_SEED_CHUNKS as u8
    }

    pub fn assembled_seed(&self) -> Result<&[u8], PcgMpcError> {
        if !self.is_complete() {
            return Err(PcgMpcError::IncompleteSeedStream);
        }
        Ok(&self.buffer)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcgBeaverOpenFrame {
    pub session_id: u64,
    pub gate_id: u32,
    pub sender_party: u8,
    pub d_share: Fp61,
    pub e_share: Fp61,
}

impl PcgBeaverOpenFrame {
    pub const WIRE_LEN: usize = PCG_WIRE_SUBHEADER_LEN + 16;

    pub fn encode(&self, out: &mut [u8]) -> Result<usize, PcgMpcError> {
        if (self.sender_party as usize) >= MAX_PARTIES || out.len() < Self::WIRE_LEN {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBKIND_PCG_MPC;
        out[1] = MSG_PCG_BEAVER_OPEN;
        out[2] = self.sender_party;
        out[3] = 1;
        let gb = self.gate_id.to_be_bytes();
        out[4] = gb[0];
        out[5] = gb[1];
        out[6] = gb[2];
        out[7] = gb[3];
        let sid = self.session_id.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            out[8 + i] = sid[i];
            i += 1;
        }
        let db = self.d_share.to_le_bytes();
        let eb = self.e_share.to_le_bytes();
        let mut j = 0usize;
        while j < 8 {
            out[16 + j] = db[j];
            out[24 + j] = eb[j];
            j += 1;
        }
        Ok(Self::WIRE_LEN)
    }

    pub fn decode(inp: &[u8]) -> Result<Self, PcgMpcError> {
        if inp.len() != Self::WIRE_LEN
            || inp[0] != WIRE_SUBKIND_PCG_MPC
            || inp[1] != MSG_PCG_BEAVER_OPEN
            || (inp[2] as usize) >= MAX_PARTIES
            || inp[3] != 1
        {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        let sender_party = inp[2];
        let gate_id = u32::from_be_bytes([inp[4], inp[5], inp[6], inp[7]]);
        let session_id = u64::from_be_bytes([
            inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
        ]);
        let d_share = Fp61::from_le_bytes(&[
            inp[16], inp[17], inp[18], inp[19], inp[20], inp[21], inp[22], inp[23],
        ])?;
        let e_share = Fp61::from_le_bytes(&[
            inp[24], inp[25], inp[26], inp[27], inp[28], inp[29], inp[30], inp[31],
        ])?;
        Ok(Self {
            session_id,
            gate_id,
            sender_party,
            d_share,
            e_share,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcgMacCommitFrame {
    pub session_id: u64,
    pub epoch: u32,
    pub sender_party: u8,
    pub commitment: [u8; 32],
}

impl PcgMacCommitFrame {
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, PcgMpcError> {
        if (self.sender_party as usize) >= MAX_PARTIES || out.len() < PCG_MAC_COMMIT_FRAME_LEN {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBKIND_PCG_MPC;
        out[1] = MSG_PCG_MAC_COMMIT;
        out[2] = self.sender_party;
        out[3] = 0;
        let eb = self.epoch.to_be_bytes();
        out[4] = eb[0];
        out[5] = eb[1];
        out[6] = eb[2];
        out[7] = eb[3];
        let sid = self.session_id.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            out[8 + i] = sid[i];
            i += 1;
        }
        let mut j = 0usize;
        while j < 32 {
            out[16 + j] = self.commitment[j];
            j += 1;
        }
        Ok(PCG_MAC_COMMIT_FRAME_LEN)
    }

    pub fn decode(inp: &[u8]) -> Result<Self, PcgMpcError> {
        if inp.len() != PCG_MAC_COMMIT_FRAME_LEN
            || inp[0] != WIRE_SUBKIND_PCG_MPC
            || inp[1] != MSG_PCG_MAC_COMMIT
            || (inp[2] as usize) >= MAX_PARTIES
            || inp[3] != 0
        {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        let sender_party = inp[2];
        let epoch = u32::from_be_bytes([inp[4], inp[5], inp[6], inp[7]]);
        let session_id = u64::from_be_bytes([
            inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
        ]);
        let mut commitment = [0u8; 32];
        let mut j = 0usize;
        while j < 32 {
            commitment[j] = inp[16 + j];
            j += 1;
        }
        Ok(Self {
            session_id,
            epoch,
            sender_party,
            commitment,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcgMacOpenFrame {
    pub session_id: u64,
    pub epoch: u32,
    pub sender_party: u8,
    pub sigma: Fp61Ext2,
    pub salt: [u8; 16],
}

impl PcgMacOpenFrame {
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, PcgMpcError> {
        if (self.sender_party as usize) >= MAX_PARTIES || out.len() < PCG_MAC_OPEN_FRAME_LEN {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBKIND_PCG_MPC;
        out[1] = MSG_PCG_MAC_OPEN;
        out[2] = self.sender_party;
        out[3] = 0;
        let eb = self.epoch.to_be_bytes();
        out[4] = eb[0];
        out[5] = eb[1];
        out[6] = eb[2];
        out[7] = eb[3];
        let sid = self.session_id.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            out[8 + i] = sid[i];
            i += 1;
        }
        let sig_b = self.sigma.to_le_bytes();
        let mut j = 0usize;
        while j < 16 {
            out[16 + j] = sig_b[j];
            out[32 + j] = self.salt[j];
            j += 1;
        }
        Ok(PCG_MAC_OPEN_FRAME_LEN)
    }

    pub fn decode(inp: &[u8]) -> Result<Self, PcgMpcError> {
        if inp.len() != PCG_MAC_OPEN_FRAME_LEN
            || inp[0] != WIRE_SUBKIND_PCG_MPC
            || inp[1] != MSG_PCG_MAC_OPEN
            || (inp[2] as usize) >= MAX_PARTIES
            || inp[3] != 0
        {
            return Err(PcgMpcError::InvalidWireFrame);
        }
        let sender_party = inp[2];
        let epoch = u32::from_be_bytes([inp[4], inp[5], inp[6], inp[7]]);
        let session_id = u64::from_be_bytes([
            inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
        ]);
        let sigma = Fp61Ext2::from_le_bytes(&[
            inp[16], inp[17], inp[18], inp[19], inp[20], inp[21], inp[22], inp[23], inp[24],
            inp[25], inp[26], inp[27], inp[28], inp[29], inp[30], inp[31],
        ])?;
        let mut salt = [0u8; 16];
        let mut j = 0usize;
        while j < 16 {
            salt[j] = inp[32 + j];
            j += 1;
        }
        Ok(Self {
            session_id,
            epoch,
            sender_party,
            sigma,
            salt,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dual_lpn_expander::{
        expand_party_authenticated_triples, generate_silent_pcg_triple_bundles,
    };
    use crate::spdz_nparty_mac::{
        MacCheckOutcome, MacCommitment, MacOpening, OpenedAuthItem, SabCl13PcgTelemetry,
        SpdzPartyState, compute_mac_commitment, share_secret_authenticated,
    };
    use crate::{
        PCG_EXPANDED_OUTPUT_BYTES, PCG_OUTPUT_CORRELATIONS, SAB_CL13_MAGIC, SAB_CL13_WORD_COUNT,
        SAB_CL13_WORD_OFFSET,
    };

    fn ensure(cond: bool) -> Result<(), PcgMpcError> {
        if cond {
            Ok(())
        } else {
            Err(PcgMpcError::VerificationFailed)
        }
    }

    #[test]
    fn test_41_chunk_seed_streaming_and_reassembly() -> Result<(), PcgMpcError> {
        ensure(PCG_TOTAL_SEED_BYTES == 44_928)?;
        ensure(PCG_EXPANDED_OUTPUT_BYTES == 37_748_736)?;
        ensure(PCG_SEED_CHUNKS == 41)?;
        ensure(PCG_CHUNK_MAX_DATA == 1104)?;
        ensure(PCG_LAST_CHUNK_DATA == 768)?;

        let mut seed = vec![0u8; PCG_TOTAL_SEED_BYTES];
        let mut i = 0usize;
        while i < seed.len() {
            seed[i] = ((i.wrapping_mul(131).wrapping_add(17)) & 0xFF) as u8;
            i += 1;
        }
        let session_id = 0xCAFE_BABE_1234_5678u64;
        let sender_party = 3u8;
        let mut reassembler = PcgSeedReassembler::new(session_id, sender_party)?;
        let mut frame_buf = [0u8; MAX_WIRE_PAYLOAD];

        let mut step = 0usize;
        while step < PCG_SEED_CHUNKS {
            let chunk_idx = ((step * 17) % PCG_SEED_CHUNKS) as u8;
            let len = encode_seed_chunk_frame(
                session_id,
                sender_party,
                &seed,
                chunk_idx,
                &mut frame_buf,
            )?;
            ensure(len <= MAX_WIRE_PAYLOAD)?;
            ensure(WIRE_HEADER_LEN + len <= MAX_WIRE_FRAME)?;
            ensure(MAX_WIRE_FRAME < IPV6_MIN_MTU)?;
            let count = reassembler.push_chunk_frame(&frame_buf[..len])?;
            ensure(count == (step + 1) as u8)?;
            step += 1;
        }
        ensure(reassembler.is_complete())?;
        let assembled = reassembler.assembled_seed()?;
        ensure(assembled == seed.as_slice())
    }

    #[test]
    fn test_n8_dishonest_majority_7_colluding_1bit_forgery_catch() -> Result<(), PcgMpcError> {
        let n = 8usize;
        let session_id = 0xDEAD_BEEF_0000_0008u64;
        let epoch = 1u32;

        let mut delta_shares = Vec::with_capacity(n);
        let mut i = 0usize;
        while i < n {
            delta_shares.push(Fp61Ext2::new(
                Fp61::from_u64_reduced(0x10_0001u64.wrapping_mul((i as u64) + 1) + 7),
                Fp61::from_u64_reduced(0x20_0003u64.wrapping_mul((i as u64) + 1) + 19),
            ));
            i += 1;
        }

        let master_seed = [0x42u8; 32];
        let bundles = generate_silent_pcg_triple_bundles(n, &delta_shares, &master_seed, 32, 4)?;
        let mut party_triples = Vec::with_capacity(n);
        let mut party_states = Vec::with_capacity(n);
        let mut p = 0usize;
        while p < n {
            party_triples.push(expand_party_authenticated_triples(&bundles[p], 32)?);
            party_states.push(SpdzPartyState::new(p as u8, n as u8, delta_shares[p])?);
            p += 1;
        }

        let x_val = Fp61::from_raw_u64(0x0012_3456_789A_BCDE)?;
        let y_val = Fp61::from_raw_u64(0x000F_EDCB_A987_6543)?;
        let x_shares = share_secret_authenticated(x_val, &delta_shares, &[0x11u8; 32])?;
        let y_shares = share_secret_authenticated(y_val, &delta_shares, &[0x22u8; 32])?;

        let mut openings = Vec::with_capacity(n);
        let mut d_auths = Vec::with_capacity(n);
        let mut e_auths = Vec::with_capacity(n);
        let mut q = 0usize;
        while q < n {
            let (op, da, ea) = party_states[q].beaver_prepare_round1(
                x_shares[q],
                y_shares[q],
                &party_triples[q][0],
            )?;
            openings.push(op);
            d_auths.push(da);
            e_auths.push(ea);
            q += 1;
        }

        let mut z_shares = Vec::with_capacity(n);
        let mut d_pub = Fp61::ZERO;
        let mut e_pub = Fp61::ZERO;
        let mut r = 0usize;
        while r < n {
            let (zs, dp, ep) =
                party_states[r].beaver_complete_online(&party_triples[r][0], &openings)?;
            z_shares.push(zs);
            d_pub = dp;
            e_pub = ep;
            r += 1;
        }

        let mut z_reconstructed = Fp61::ZERO;
        let mut s = 0usize;
        while s < n {
            z_reconstructed = z_reconstructed.add(z_shares[s].value);
            s += 1;
        }
        ensure(z_reconstructed == x_val.mul(y_val))?;

        let mut commits = Vec::with_capacity(n);
        let mut mac_opens = Vec::with_capacity(n);
        let mut u = 0usize;
        while u < n {
            let items = [
                OpenedAuthItem {
                    opened_value: d_pub,
                    mac_share: d_auths[u].mac,
                },
                OpenedAuthItem {
                    opened_value: e_pub,
                    mac_share: e_auths[u].mac,
                },
                OpenedAuthItem {
                    opened_value: z_reconstructed,
                    mac_share: z_shares[u].mac,
                },
            ];
            let sigma = party_states[u].compute_batch_mac_sigma(session_id, epoch, &items)?;
            let salt = [(u as u8).wrapping_mul(19).wrapping_add(5); 16];
            let digest = compute_mac_commitment(session_id, epoch, u as u8, sigma, &salt);
            commits.push(MacCommitment {
                party_id: u as u8,
                digest,
            });
            mac_opens.push(MacOpening {
                party_id: u as u8,
                sigma,
                salt,
            });
            u += 1;
        }

        let honest_idx = 7usize;
        let honest_outcome = party_states[honest_idx].verify_commit_then_open_batch(
            session_id,
            epoch,
            &commits,
            &mac_opens,
        )?;
        ensure(honest_outcome == MacCheckOutcome::Verified)?;

        let mut bit = 0u32;
        while bit < 61 {
            let mut honest_verifier =
                SpdzPartyState::new(honest_idx as u8, n as u8, delta_shares[honest_idx])?;
            let bit_delta = Fp61::from_raw_u64(1u64 << bit)?;
            let forged_z = z_reconstructed.add(bit_delta);

            let mut f_commits = Vec::with_capacity(n);
            let mut f_opens = Vec::with_capacity(n);
            let mut v = 0usize;
            while v < n {
                let items = [
                    OpenedAuthItem {
                        opened_value: d_pub,
                        mac_share: d_auths[v].mac,
                    },
                    OpenedAuthItem {
                        opened_value: e_pub,
                        mac_share: e_auths[v].mac,
                    },
                    OpenedAuthItem {
                        opened_value: forged_z,
                        mac_share: z_shares[v].mac,
                    },
                ];
                let sigma = if v == honest_idx {
                    honest_verifier.compute_batch_mac_sigma(session_id, epoch + 1 + bit, &items)?
                } else {
                    let collusion_state =
                        SpdzPartyState::new(v as u8, n as u8, delta_shares[v])?;
                    collusion_state.compute_batch_mac_sigma(session_id, epoch + 1 + bit, &items)?
                };
                let salt = [(v as u8).wrapping_add(bit as u8); 16];
                let digest =
                    compute_mac_commitment(session_id, epoch + 1 + bit, v as u8, sigma, &salt);
                f_commits.push(MacCommitment {
                    party_id: v as u8,
                    digest,
                });
                f_opens.push(MacOpening {
                    party_id: v as u8,
                    sigma,
                    salt,
                });
                v += 1;
            }
            let outcome = honest_verifier.verify_commit_then_open_batch(
                session_id,
                epoch + 1 + bit,
                &f_commits,
                &f_opens,
            )?;
            let caught = matches!(outcome, MacCheckOutcome::MacForgeryAbort { .. });
            ensure(caught)?;
            ensure(honest_verifier.delta_zeroized)?;
            ensure(honest_verifier.raw_delta_for_audit() == Fp61Ext2::ZERO)?;
            ensure(honest_verifier.delta_share().is_err())?;

            if bit == 0 {
                let mut sab = vec![0i32; SAB_CL13_WORD_OFFSET + SAB_CL13_WORD_COUNT];
                let telemetry = honest_verifier
                    .to_sab_cl13_telemetry(PCG_SEED_CHUNKS as u32, PCG_OUTPUT_CORRELATIONS as u32);
                telemetry.write_to_sab_cl13(&mut sab)?;
                let restored = SabCl13PcgTelemetry::read_from_sab_cl13(&sab)?;
                ensure(restored == telemetry)?;
                ensure(restored.magic == SAB_CL13_MAGIC)?;
                ensure(restored.delta_zeroized == 1)?;
                ensure(restored.aborts_triggered == 1)?;
                ensure(restored.num_parties == 8)?;
                ensure(restored.dishonest_threshold == 7)?;
            }
            bit += 1;
        }
        Ok(())
    }

    #[test]
    fn test_wire_beaver_commit_open_roundtrip() -> Result<(), PcgMpcError> {
        let mut buf = [0u8; 64];
        let b_frame = PcgBeaverOpenFrame {
            session_id: 0x0102_0304_0506_0708,
            gate_id: 42,
            sender_party: 5,
            d_share: Fp61::from_raw_u64(123_456)?,
            e_share: Fp61::from_raw_u64(789_012)?,
        };
        let n1 = b_frame.encode(&mut buf)?;
        ensure(n1 == PcgBeaverOpenFrame::WIRE_LEN && n1 <= MAX_WIRE_PAYLOAD)?;
        ensure(PcgBeaverOpenFrame::decode(&buf[..n1])? == b_frame)?;

        let c_frame = PcgMacCommitFrame {
            session_id: 0x1122_3344_5566_7788,
            epoch: 9,
            sender_party: 7,
            commitment: [0xABu8; 32],
        };
        let n2 = c_frame.encode(&mut buf)?;
        ensure(n2 == PCG_MAC_COMMIT_FRAME_LEN && n2 <= MAX_WIRE_PAYLOAD)?;
        ensure(PcgMacCommitFrame::decode(&buf[..n2])? == c_frame)?;

        let o_frame = PcgMacOpenFrame {
            session_id: 0x1122_3344_5566_7788,
            epoch: 9,
            sender_party: 7,
            sigma: Fp61Ext2::new(Fp61::from_raw_u64(555)?, Fp61::from_raw_u64(777)?),
            salt: [0x5Cu8; 16],
        };
        let n3 = o_frame.encode(&mut buf)?;
        ensure(n3 == PCG_MAC_OPEN_FRAME_LEN && n3 <= MAX_WIRE_PAYLOAD)?;
        ensure(PcgMacOpenFrame::decode(&buf[..n3])? == o_frame)
    }
}

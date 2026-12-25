use alloc::vec::Vec;

pub const WIRE_KIND_MIGRATION_0RTT: u8 = 15;
pub const MIGRATION_TOKEN_BYTES: usize = 96;
pub const MAX_ASN_SHARE_PCT: usize = 15;
pub const FIBER_LIGHT_SPEED_MPS: u64 = 204_000_000;
pub const REPLAY_WINDOW_SIZE: u64 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migration0RttToken {
    pub session_id: [u8; 32],
    pub epoch: u64,
    pub monotonic_counter: u64,
    pub endpoint_hash: [u8; 32],
    pub auth_tag_16: [u8; 16],
}

fn keyed_tag_16(session_key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    let mut s0 = u64::from_le_bytes([
        session_key[0], session_key[1], session_key[2], session_key[3], session_key[4],
        session_key[5], session_key[6], session_key[7],
    ]) ^ 0x736F_6D65_7073_6575;
    let mut s1 = u64::from_le_bytes([
        session_key[8], session_key[9], session_key[10], session_key[11], session_key[12],
        session_key[13], session_key[14], session_key[15],
    ]) ^ 0x646F_7261_6E64_6F6D;
    let mut s2 = u64::from_le_bytes([
        session_key[16], session_key[17], session_key[18], session_key[19], session_key[20],
        session_key[21], session_key[22], session_key[23],
    ]) ^ 0x6C79_6765_6E65_7261;
    let mut s3 = u64::from_le_bytes([
        session_key[24], session_key[25], session_key[26], session_key[27], session_key[28],
        session_key[29], session_key[30], session_key[31],
    ]) ^ 0x7465_6462_7974_6573;

    let mut pos = 0usize;
    while pos < msg.len() {
        let mut blk = [0u8; 8];
        let take = if pos + 8 <= msg.len() { 8 } else { msg.len() - pos };
        blk[..take].copy_from_slice(&msg[pos..pos + take]);
        let w = u64::from_le_bytes(blk);
        s3 ^= w;
        for _ in 0..4 {
            s0 = s0.wrapping_add(s1);
            s1 = s1.rotate_left(13) ^ s0;
            s0 = s0.rotate_left(32);
            s2 = s2.wrapping_add(s3);
            s3 = s3.rotate_left(16) ^ s2;
            s0 = s0.wrapping_add(s3);
            s3 = s3.rotate_left(21) ^ s0;
            s2 = s2.wrapping_add(s1);
            s1 = s1.rotate_left(17) ^ s2;
            s2 = s2.rotate_left(32);
        }
        s0 ^= w;
        pos += 8;
    }

    s2 ^= 0xEE;
    for _ in 0..6 {
        s0 = s0.wrapping_add(s1);
        s1 = s1.rotate_left(13) ^ s0;
        s0 = s0.rotate_left(32);
        s2 = s2.wrapping_add(s3);
        s3 = s3.rotate_left(16) ^ s2;
        s0 = s0.wrapping_add(s3);
        s3 = s3.rotate_left(21) ^ s0;
        s2 = s2.wrapping_add(s1);
        s1 = s1.rotate_left(17) ^ s2;
        s2 = s2.rotate_left(32);
    }
    let lo = (s0 ^ s1 ^ s2 ^ s3).to_le_bytes();
    s1 ^= 0xDD;
    for _ in 0..6 {
        s0 = s0.wrapping_add(s1);
        s1 = s1.rotate_left(13) ^ s0;
        s0 = s0.rotate_left(32);
        s2 = s2.wrapping_add(s3);
        s3 = s3.rotate_left(16) ^ s2;
        s0 = s0.wrapping_add(s3);
        s3 = s3.rotate_left(21) ^ s0;
        s2 = s2.wrapping_add(s1);
        s1 = s1.rotate_left(17) ^ s2;
        s2 = s2.rotate_left(32);
    }
    let hi = (s0 ^ s1 ^ s2 ^ s3).to_le_bytes();
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&lo);
    out[8..16].copy_from_slice(&hi);
    out
}

impl Migration0RttToken {
    pub fn issue(
        session_key: &[u8; 32],
        session_id: [u8; 32],
        epoch: u64,
        monotonic_counter: u64,
        endpoint_hash: [u8; 32],
    ) -> Self {
        let mut body = [0u8; 80];
        body[0..32].copy_from_slice(&session_id);
        body[32..40].copy_from_slice(&epoch.to_le_bytes());
        body[40..48].copy_from_slice(&monotonic_counter.to_le_bytes());
        body[48..80].copy_from_slice(&endpoint_hash);
        let auth_tag_16 = keyed_tag_16(session_key, &body);
        Self {
            session_id,
            epoch,
            monotonic_counter,
            endpoint_hash,
            auth_tag_16,
        }
    }

    pub fn encode(&self) -> [u8; MIGRATION_TOKEN_BYTES] {
        let mut out = [0u8; MIGRATION_TOKEN_BYTES];
        out[0..32].copy_from_slice(&self.session_id);
        out[32..40].copy_from_slice(&self.epoch.to_le_bytes());
        out[40..48].copy_from_slice(&self.monotonic_counter.to_le_bytes());
        out[48..80].copy_from_slice(&self.endpoint_hash);
        out[80..96].copy_from_slice(&self.auth_tag_16);
        out
    }

    pub fn decode(bytes: &[u8; MIGRATION_TOKEN_BYTES]) -> Self {
        let mut session_id = [0u8; 32];
        let mut endpoint_hash = [0u8; 32];
        let mut auth_tag_16 = [0u8; 16];
        session_id.copy_from_slice(&bytes[0..32]);
        let epoch = u64::from_le_bytes([
            bytes[32], bytes[33], bytes[34], bytes[35], bytes[36], bytes[37], bytes[38], bytes[39],
        ]);
        let monotonic_counter = u64::from_le_bytes([
            bytes[40], bytes[41], bytes[42], bytes[43], bytes[44], bytes[45], bytes[46], bytes[47],
        ]);
        endpoint_hash.copy_from_slice(&bytes[48..80]);
        auth_tag_16.copy_from_slice(&bytes[80..96]);
        Self {
            session_id,
            epoch,
            monotonic_counter,
            endpoint_hash,
            auth_tag_16,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MigrationReplayGuard {
    pub expected_session_id: [u8; 32],
    pub active_epoch: u64,
    pub highest_counter: u64,
    pub seen_bitmap: u64,
}

impl MigrationReplayGuard {
    pub const fn new(expected_session_id: [u8; 32], active_epoch: u64) -> Self {
        Self {
            expected_session_id,
            active_epoch,
            highest_counter: 0,
            seen_bitmap: 0,
        }
    }

    pub fn verify_and_consume(&mut self, session_key: &[u8; 32], token: &Migration0RttToken) -> bool {
        if token.session_id != self.expected_session_id || token.epoch != self.active_epoch {
            return false;
        }
        let expected = Migration0RttToken::issue(
            session_key,
            token.session_id,
            token.epoch,
            token.monotonic_counter,
            token.endpoint_hash,
        );
        let mut diff = 0u8;
        for i in 0..16 {
            diff |= expected.auth_tag_16[i] ^ token.auth_tag_16[i];
        }
        if diff != 0 || token.monotonic_counter == 0 {
            return false;
        }
        let ctr = token.monotonic_counter;
        if ctr > self.highest_counter {
            let shift = ctr - self.highest_counter;
            if shift >= REPLAY_WINDOW_SIZE {
                self.seen_bitmap = 1;
            } else {
                self.seen_bitmap = (self.seen_bitmap << (shift as u32)) | 1;
            }
            self.highest_counter = ctr;
            true
        } else {
            let age = self.highest_counter - ctr;
            if age >= REPLAY_WINDOW_SIZE {
                return false;
            }
            let mask = 1u64 << (age as u32);
            if (self.seen_bitmap & mask) != 0 {
                return false;
            }
            self.seen_bitmap |= mask;
            true
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PeerNetworkIdentity {
    pub node_id: [u8; 32],
    pub subnet_prefix: u64,
    pub asn: u32,
    pub claimed_distance_meters: u64,
    pub measured_rtt_us: u64,
}

pub const fn min_physical_fiber_rtt_us(distance_meters: u64) -> u64 {
    let num = (distance_meters as u128) * 2 * 1_000_000;
    (num / (FIBER_LIGHT_SPEED_MPS as u128)) as u64
}

pub fn filter_eclipse_resistant_peers(
    candidates: &[PeerNetworkIdentity],
    target_table_size: usize,
) -> Vec<PeerNetworkIdentity> {
    if target_table_size == 0 {
        return Vec::new();
    }
    let eff_target = target_table_size.min(candidates.len());
    let max_per_asn_raw = ((eff_target as u128) * (MAX_ASN_SHARE_PCT as u128) / 100) as usize;
    let max_per_asn = if max_per_asn_raw == 0 { 1 } else { max_per_asn_raw };

    let mut accepted: Vec<PeerNetworkIdentity> = Vec::with_capacity(eff_target);
    for &peer in candidates.iter() {
        if accepted.len() >= eff_target {
            break;
        }
        let min_rtt = min_physical_fiber_rtt_us(peer.claimed_distance_meters);
        if peer.measured_rtt_us < min_rtt {
            continue;
        }
        if accepted.iter().any(|p| p.subnet_prefix == peer.subnet_prefix) {
            continue;
        }
        let asn_count = accepted.iter().filter(|p| p.asn == peer.asn).count();
        if asn_count >= max_per_asn {
            continue;
        }
        accepted.push(peer);
    }
    accepted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_token_anti_replay_and_bgp_fiber_guard() {
        let key = [0x42u8; 32];
        let sid = [0x11u8; 32];
        let ep_hash = [0x99u8; 32];
        let tok1 = Migration0RttToken::issue(&key, sid, 5, 1, ep_hash);
        let raw = tok1.encode();
        assert_eq!(Migration0RttToken::decode(&raw), tok1);

        let mut guard = MigrationReplayGuard::new(sid, 5);
        assert!(guard.verify_and_consume(&key, &tok1));
        assert!(!guard.verify_and_consume(&key, &tok1));

        let mut bad_tok = Migration0RttToken::issue(&key, sid, 5, 2, ep_hash);
        bad_tok.auth_tag_16[0] ^= 1;
        assert!(!guard.verify_and_consume(&key, &bad_tok));

        assert!(min_physical_fiber_rtt_us(1_000_000) >= 9_803);
        let mut peers = Vec::new();
        for i in 0u64..30 {
            peers.push(PeerNetworkIdentity {
                node_id: [i as u8; 32],
                subnet_prefix: if i < 5 { 0xABCD } else { 0x1000 + i },
                asn: if i < 12 { 64500 } else { 64500 + (i as u32) },
                claimed_distance_meters: 1_000_000,
                measured_rtt_us: if i == 15 { 1_000 } else { 15_000 },
            });
        }
        let filtered = filter_eclipse_resistant_peers(&peers, 20);
        let asn_64500 = filtered.iter().filter(|p| p.asn == 64500).count();
        assert!(asn_64500 <= 3);
        assert!(filtered.iter().all(|p| p.measured_rtt_us >= min_physical_fiber_rtt_us(p.claimed_distance_meters)));
    }

    #[test]
    fn adv_migration_guard_rejects_replay_window_edge_and_wrong_epoch() {
        let key = [0x33u8; 32];
        let sid = [0x77u8; 32];
        let ep = [0x88u8; 32];
        let mut guard = MigrationReplayGuard::new(sid, 10);
        let zero_ctr = Migration0RttToken::issue(&key, sid, 10, 0, ep);
        assert!(!guard.verify_and_consume(&key, &zero_ctr));
        let wrong_epoch = Migration0RttToken::issue(&key, sid, 11, 1, ep);
        assert!(!guard.verify_and_consume(&key, &wrong_epoch));
        let high = Migration0RttToken::issue(&key, sid, 10, 100, ep);
        assert!(guard.verify_and_consume(&key, &high));
        let too_old = Migration0RttToken::issue(&key, sid, 10, 36, ep);
        assert!(!guard.verify_and_consume(&key, &too_old));
        let edge_ok = Migration0RttToken::issue(&key, sid, 10, 37, ep);
        assert!(guard.verify_and_consume(&key, &edge_ok));
        assert!(!guard.verify_and_consume(&key, &edge_ok));
        let jump_far = Migration0RttToken::issue(&key, sid, 10, 300, ep);
        assert!(guard.verify_and_consume(&key, &jump_far));
        assert!(!guard.verify_and_consume(&key, &high));
        assert!(filter_eclipse_resistant_peers(&[], 0).is_empty());
    }
}
pub const DHT_K_BUCKET_SIZE: usize = 20;
pub const DHT_MAX_PEERS: usize = 256;
pub const DHT_MAX_PEERS_PER_ASN_BUCKET: usize = 2;
pub const C1_STATIC_PUZZLE_BITS: u32 = 16;
pub const C2_DYNAMIC_PUZZLE_BITS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId256(pub [u8; 32]);

impl NodeId256 {
    pub const ZERO: Self = Self([0u8; 32]);

    #[must_use]
    pub const fn xor_distance(self, other: Self) -> [u8; 32] {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 {
            out[i] = self.0[i] ^ other.0[i];
            i += 1;
        }
        out
    }

    #[must_use]
    pub const fn leading_zeros_xor(self, other: Self) -> u16 {
        let dist = self.xor_distance(other);
        count_leading_zero_bits(&dist) as u16
    }

    #[must_use]
    pub const fn bucket_index(self, other: Self) -> Option<u8> {
        let lz = self.leading_zeros_xor(other);
        if lz >= 256 {
            return None;
        }
        Some((255 - lz) as u8)
    }
}

#[must_use]
pub const fn count_leading_zero_bits(bytes: &[u8; 32]) -> u32 {
    let mut total = 0u32;
    let mut i = 0;
    while i < 32 {
        let b = bytes[i];
        if b == 0 {
            total += 8;
        } else {
            total += b.leading_zeros();
            break;
        }
        i += 1;
    }
    total
}

#[must_use]
pub const fn verify_skademlia_crypto_puzzle(
    static_pk_hash: &[u8; 32],
    dynamic_id_nonce_hash: &[u8; 32],
    c1_bits: u32,
    c2_bits: u32,
) -> bool {
    count_leading_zero_bits(static_pk_hash) >= c1_bits
        && count_leading_zero_bits(dynamic_id_nonce_hash) >= c2_bits
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DhtError {
    SelfInsertionRejected,
    AsnBucketCapExceeded { bucket: u8, asn: u32 },
    RoutingTableFull,
    CryptoPuzzleInsufficient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DhtPeer {
    pub node_id: NodeId256,
    pub asn: u32,
    pub ipv4_prefix_24: u32,
    pub rtt_us: u32,
    pub last_seen_secs: u64,
    pub reputation_q8: u8,
}

impl DhtPeer {
    const EMPTY: Self = Self {
        node_id: NodeId256::ZERO,
        asn: 0,
        ipv4_prefix_24: 0,
        rtt_us: 0,
        last_seen_secs: 0,
        reputation_q8: 0,
    };
}

pub struct SKademliaRoutingTable {
    local_id: NodeId256,
    peers: [DhtPeer; DHT_MAX_PEERS],
    occupied: [bool; DHT_MAX_PEERS],
    count: usize,
}

impl SKademliaRoutingTable {
    #[must_use]
    pub const fn new(local_id: NodeId256) -> Self {
        Self {
            local_id,
            peers: [DhtPeer::EMPTY; DHT_MAX_PEERS],
            occupied: [false; DHT_MAX_PEERS],
            count: 0,
        }
    }

    #[must_use]
    pub const fn local_id(&self) -> NodeId256 {
        self.local_id
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[must_use]
    pub fn upsert_peer(&mut self, peer: DhtPeer) -> Result<(), DhtError> {
        let Some(bucket) = self.local_id.bucket_index(peer.node_id) else {
            return Err(DhtError::SelfInsertionRejected);
        };

        let mut i = 0;
        while i < DHT_MAX_PEERS {
            if self.occupied[i] && self.peers[i].node_id == peer.node_id {
                self.peers[i] = peer;
                return Ok(());
            }
            i += 1;
        }

        let mut bucket_count = 0usize;
        let mut asn_in_bucket = 0usize;
        let mut oldest_in_bucket: Option<(usize, u64)> = None;

        let mut j = 0;
        while j < DHT_MAX_PEERS {
            if self.occupied[j] && self.local_id.bucket_index(self.peers[j].node_id) == Some(bucket) {
                bucket_count += 1;
                if self.peers[j].asn == peer.asn && peer.asn != 0 {
                    asn_in_bucket += 1;
                }
                let ts = self.peers[j].last_seen_secs;
                match oldest_in_bucket {
                    Some((_, old_ts)) if ts >= old_ts => {}
                    _ => oldest_in_bucket = Some((j, ts)),
                }
            }
            j += 1;
        }

        if asn_in_bucket >= DHT_MAX_PEERS_PER_ASN_BUCKET {
            return Err(DhtError::AsnBucketCapExceeded {
                bucket,
                asn: peer.asn,
            });
        }

        if bucket_count >= DHT_K_BUCKET_SIZE
            && let Some((evict_idx, _)) = oldest_in_bucket {
                self.peers[evict_idx] = peer;
                return Ok(());
            }

        let mut slot = 0;
        while slot < DHT_MAX_PEERS {
            if !self.occupied[slot] {
                self.peers[slot] = peer;
                self.occupied[slot] = true;
                self.count += 1;
                return Ok(());
            }
            slot += 1;
        }
        Err(DhtError::RoutingTableFull)
    }

    pub fn remove_peer(&mut self, node_id: NodeId256) -> bool {
        let mut i = 0;
        while i < DHT_MAX_PEERS {
            if self.occupied[i] && self.peers[i].node_id == node_id {
                self.occupied[i] = false;
                self.peers[i] = DhtPeer::EMPTY;
                self.count -= 1;
                return true;
            }
            i += 1;
        }
        false
    }

    #[must_use]
    pub fn find_closest(&self, target: NodeId256, out: &mut [DhtPeer]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let mut found = 0usize;
        let mut i = 0;
        while i < DHT_MAX_PEERS {
            if self.occupied[i] {
                let cand = self.peers[i];
                let cand_dist = target.xor_distance(cand.node_id);

                if found < out.len() {
                    let mut pos = found;
                    while pos > 0 && cand_dist < target.xor_distance(out[pos - 1].node_id) {
                        out[pos] = out[pos - 1];
                        pos -= 1;
                    }
                    out[pos] = cand;
                    found += 1;
                } else if cand_dist < target.xor_distance(out[found - 1].node_id) {
                    let mut pos = found - 1;
                    while pos > 0 && cand_dist < target.xor_distance(out[pos - 1].node_id) {
                        out[pos] = out[pos - 1];
                        pos -= 1;
                    }
                    out[pos] = cand;
                }
            }
            i += 1;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skademlia_xor_buckets_asn_cap_and_closest_lookup() {
        let local = NodeId256([0u8; 32]);
        let mut rt = SKademliaRoutingTable::new(local);

        let mut id1 = [0u8; 32];
        id1[31] = 0x01;
        let mut id2 = [0u8; 32];
        id2[31] = 0x02;
        let mut id3 = [0u8; 32];
        id3[31] = 0x03;

        assert_eq!(local.bucket_index(NodeId256(id1)), Some(0));
        assert_eq!(local.bucket_index(NodeId256(id2)), Some(1));
        assert_eq!(local.bucket_index(NodeId256(id3)), Some(1));

        let mk = |id: [u8; 32], asn: u32| DhtPeer {
            node_id: NodeId256(id),
            asn,
            ipv4_prefix_24: asn,
            rtt_us: 20_000,
            last_seen_secs: 100,
            reputation_q8: 200,
        };
        assert_eq!(rt.upsert_peer(mk(id2, 13335)), Ok(()));
        assert_eq!(rt.upsert_peer(mk(id3, 13335)), Ok(()));

        let mut id4 = [0u8; 32];
        id4[31] = 0x02;
        id4[30] = 0x00;
        let mut id5 = [0u8; 32];
        id5[31] = 0x04;
        let mut id6 = [0u8; 32];
        id6[31] = 0x05;
        let mut id7 = [0u8; 32];
        id7[31] = 0x06;
        assert_eq!(rt.upsert_peer(mk(id5, 15169)), Ok(()));
        assert_eq!(rt.upsert_peer(mk(id6, 15169)), Ok(()));
        assert_eq!(
            rt.upsert_peer(mk(id7, 15169)),
            Err(DhtError::AsnBucketCapExceeded {
                bucket: 2,
                asn: 15169,
            })
        );

        let mut closest = [DhtPeer::EMPTY; 2];
        let n = rt.find_closest(NodeId256(id4), &mut closest);
        assert_eq!(n, 2);
        assert_eq!(closest[0].node_id, NodeId256(id2));
        assert!(verify_skademlia_crypto_puzzle(&[0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 16, 8));
    }
}
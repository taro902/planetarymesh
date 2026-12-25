use pm_abi::WIRE_MAX_PAYLOAD_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlicerError {
    EmptyPeers,
    OutputBufferTooSmall,
    ZeroTotalUploadCapacity,
    ZeroPayloadBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerUploadShare {
    pub peer_index: usize,
    pub upload_kbps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadSliceAllocation {
    pub peer_index: usize,
    pub symbol_offset: u64,
    pub symbol_count: u64,
    pub byte_len: u64,
}

#[must_use]
pub fn slice_payload_by_upload(
    payload_bytes: u64,
    peers: &[PeerUploadShare],
    out_allocs: &mut [UploadSliceAllocation],
) -> Result<usize, SlicerError> {
    if payload_bytes == 0 {
        return Err(SlicerError::ZeroPayloadBytes);
    }
    if peers.is_empty() {
        return Err(SlicerError::EmptyPeers);
    }
    if out_allocs.len() < peers.len() {
        return Err(SlicerError::OutputBufferTooSmall);
    }

    let mut total_upload: u64 = 0;
    let mut best_peer = 0usize;
    let mut best_up = 0u32;
    let mut i = 0;
    while i < peers.len() {
        total_upload = total_upload.saturating_add(peers[i].upload_kbps as u64);
        if peers[i].upload_kbps > best_up {
            best_up = peers[i].upload_kbps;
            best_peer = i;
        }
        i += 1;
    }
    if total_upload == 0 {
        return Err(SlicerError::ZeroTotalUploadCapacity);
    }

    let total_symbols = payload_bytes.div_ceil(WIRE_MAX_PAYLOAD_BYTES as u64);
    let mut assigned: u64 = 0;
    let mut k = 0;
    while k < peers.len() {
        let sym = ((total_symbols as u128) * (peers[k].upload_kbps as u128)
            / (total_upload as u128)) as u64;
        out_allocs[k] = UploadSliceAllocation {
            peer_index: peers[k].peer_index,
            symbol_offset: 0,
            symbol_count: sym,
            byte_len: sym.saturating_mul(WIRE_MAX_PAYLOAD_BYTES as u64),
        };
        assigned += sym;
        k += 1;
    }

    if assigned < total_symbols {
        let rem = total_symbols - assigned;
        out_allocs[best_peer].symbol_count =
            out_allocs[best_peer].symbol_count.saturating_add(rem);
        out_allocs[best_peer].byte_len = out_allocs[best_peer]
            .symbol_count
            .saturating_mul(WIRE_MAX_PAYLOAD_BYTES as u64);
    }

    let mut cursor = 0u64;
    let mut m = 0;
    while m < peers.len() {
        out_allocs[m].symbol_offset = cursor;
        cursor += out_allocs[m].symbol_count;
        m += 1;
    }

    Ok(peers.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_slicer_conserves_total_wire_symbols() {
        let peers = [
            PeerUploadShare { peer_index: 0, upload_kbps: 10_000 },
            PeerUploadShare { peer_index: 1, upload_kbps: 30_000 },
            PeerUploadShare { peer_index: 2, upload_kbps: 60_000 },
        ];
        let mut out = [UploadSliceAllocation {
            peer_index: 0,
            symbol_offset: 0,
            symbol_count: 0,
            byte_len: 0,
        }; 3];
        let bytes = 286_720u64;
        assert_eq!(slice_payload_by_upload(bytes, &peers, &mut out), Ok(3));
        assert_eq!(out[0].symbol_count + out[1].symbol_count + out[2].symbol_count, 256);
        assert!(out[2].symbol_count > out[1].symbol_count);
        assert!(out[1].symbol_count > out[0].symbol_count);
    }
}
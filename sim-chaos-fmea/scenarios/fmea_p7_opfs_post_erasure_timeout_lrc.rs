use pm_opfs_dag::opfs_post_vrf::{
    blake3_256, chunk_post_proof, decode_post_challenge, encode_post_challenge, verify_post_proof,
    OpfsLeafMerkleTree, OpfsPostChallenge, OpfsPostError, PostAuditDecision, PostProofReassembler,
    MAX_WIRE_PAYLOAD_BYTES, OPFS_LEAF_BYTES, OPFS_PAGES_PER_LEAF, OPFS_PAGE_BYTES,
    POST_DEADLINE_US, WIRE_KIND_ZK_SUMCHECK,
};

const fn comb_u128(n: u128, k: u128) -> u128 {
    let mut res = 1u128;
    let mut i = 1u128;
    while i <= k {
        res = (res * (n - k + i)) / i;
        i += 1;
    }
    res
}

pub fn run_scenario() -> Result<(), OpfsPostError> {
    if OPFS_PAGES_PER_LEAF * OPFS_PAGE_BYTES != OPFS_LEAF_BYTES {
        return Err(OpfsPostError::InvalidLeafSize);
    }

    let c56_16 = comb_u128(56, 16);
    let c70_16 = comb_u128(70, 16);
    let step1_ok = c56_16 * 100_000u128 < 1_680u128 * c70_16;
    let step2_ok = 1_680u128.pow(5) < 134u128 * 100_000_000_000_000u128;
    if !step1_ok || !step2_ok {
        return Err(OpfsPostError::MalformedProof);
    }

    let mut page_hashes = [[0u8; 32]; OPFS_PAGES_PER_LEAF];
    for (idx, slot) in page_hashes.iter_mut().enumerate() {
        *slot = blake3_256(&[idx as u8; 48]);
    }
    let tree = OpfsLeafMerkleTree::build_from_page_hashes(page_hashes);

    let mut consecutive = 0u32;
    for ep in 1..=5u64 {
        let ch = OpfsPostChallenge {
            epoch: ep,
            peer_id: 505,
            deadline_us: POST_DEADLINE_US,
            vrf_seed: blake3_256(&ep.to_le_bytes()),
            leaf_merkle_root: tree.root(),
        };
        let wire_ch = encode_post_challenge(&ch);
        if wire_ch.wire_kind != WIRE_KIND_ZK_SUMCHECK || wire_ch.len > MAX_WIRE_PAYLOAD_BYTES {
            return Err(OpfsPostError::WirePayloadTooLarge);
        }
        let dec_ch = decode_post_challenge(wire_ch.as_slice())?;
        let proof = tree.prove_challenge(&dec_ch, 8_200)?;
        let frames = chunk_post_proof(&proof)?;
        let mut reasm = PostProofReassembler::new(ep, 505);
        for f in &frames {
            if f.wire_kind != WIRE_KIND_ZK_SUMCHECK || f.len > MAX_WIRE_PAYLOAD_BYTES {
                return Err(OpfsPostError::WirePayloadTooLarge);
            }
            let _ = reasm.push_payload(f.as_slice())?;
        }
        let dec_proof = reasm.finalize()?;
        match verify_post_proof(&dec_ch, &dec_proof, 9_500, consecutive) {
            PostAuditDecision::Verified {
                consecutive_epochs_ok,
                ..
            } => {
                consecutive = consecutive_epochs_ok;
            }
            _ => return Err(OpfsPostError::MalformedProof),
        }
    }
    if consecutive != 5 {
        return Err(OpfsPostError::MalformedProof);
    }

    let ch_attack = OpfsPostChallenge {
        epoch: 6,
        peer_id: 505,
        deadline_us: POST_DEADLINE_US,
        vrf_seed: blake3_256(b"pm:fmea:safari-itp-erasure"),
        leaf_merkle_root: tree.root(),
    };
    let mut lazy_pages = page_hashes;
    for slot in lazy_pages.iter_mut().take(14) {
        *slot = [0u8; 32];
    }
    let lazy_tree = OpfsLeafMerkleTree::build_from_page_hashes(lazy_pages);
    let lazy_proof = lazy_tree.prove_challenge(&ch_attack, 9_000)?;
    if verify_post_proof(&ch_attack, &lazy_proof, 9_000, consecutive)
        != PostAuditDecision::SlashedInvalidProofTriggerLrcRepair
    {
        return Err(OpfsPostError::MalformedProof);
    }

    let honest_late = tree.prove_challenge(&ch_attack, 10_000)?;
    if verify_post_proof(&ch_attack, &honest_late, 100_001, consecutive)
        != (PostAuditDecision::SlashedTimeoutTriggerLrcRepair {
            latency_us: 100_001,
        })
    {
        return Err(OpfsPostError::MalformedProof);
    }
    Ok(())
}

#[test]
fn fmea_p7_opfs_post_erasure_timeout_lrc() -> Result<(), OpfsPostError> {
    run_scenario()
}
use pm_consensus_dag::{DagQuarantineError, QuarantineOutcome, QuarantineRegistry};
use pm_rln_dht::{
    P61, RlnSharePair, SLASHING_RECEIPT_BYTES, extract_rln_secret_and_receipt, fnv1a_64, fp61_add,
    fp61_mul, rln_id_commit_32, verify_slashing_receipt,
};

#[test]
fn fmea_51_rln_equivocation_extract_and_dag_quarantine() -> Result<(), &'static str> {
    let spammer_a0: u64 = 0x0A1B_2C3D_4E5F_6071 % P61;
    let spammer_a1: u64 = 0x0765_4321_FEDC_BA98 % P61;
    let spammer_peer = [0xDEu8; 32];
    let honest_peer = [0x12u8; 32];
    let epoch_id = 42u64;

    let id_com = rln_id_commit_32(spammer_a0).map_err(|_| "id commit failed")?;
    let x1 = 0x0011_2233_4455_6677u64;
    let x2 = 0x0088_99AA_BBCC_DDEEu64;
    let shares = RlnSharePair {
        x1,
        y1: fp61_add(spammer_a0, fp61_mul(spammer_a1, x1)),
        x2,
        y2: fp61_add(spammer_a0, fp61_mul(spammer_a1, x2)),
    };

    let receipt = extract_rln_secret_and_receipt(epoch_id, spammer_peer, id_com, shares)
        .map_err(|_| "secret extraction failed")?;
    if receipt.len() != SLASHING_RECEIPT_BYTES {
        return Err("receipt len != 128");
    }
    let dht_verified = verify_slashing_receipt(&receipt).map_err(|_| "dht verify failed")?;
    if dht_verified.recovered_a0 != spammer_a0 || dht_verified.peer_id != spammer_peer {
        return Err("dht recovered mismatch");
    }

    let mut registry = QuarantineRegistry::new();

    let mut bad_fnv = receipt;
    bad_fnv[127] ^= 0x01;
    if registry.apply_verified_slashing_receipt(&bad_fnv)
        != Err(DagQuarantineError::ReceiptChecksumMismatch)
    {
        return Err("dag accepted corrupted fnv receipt");
    }
    let mut forged = receipt;
    forged[80..88].copy_from_slice(&(spammer_a0 + 1).to_be_bytes());
    let new_tag = fnv1a_64(&forged[0..120]);
    forged[120..128].copy_from_slice(&new_tag.to_be_bytes());
    if registry.apply_verified_slashing_receipt(&forged)
        != Err(DagQuarantineError::CommitmentVerificationFailed)
    {
        return Err("dag accepted forged a0 receipt");
    }
    if registry.quarantined_count() != 0 {
        return Err("invalid receipt mutated quarantine registry");
    }

    let outcome = registry
        .apply_verified_slashing_receipt(&receipt)
        .map_err(|_| "dag rejected valid rln receipt")?;
    if outcome
        != (QuarantineOutcome::Quarantined {
            peer_id: spammer_peer,
            epoch_id,
            recovered_a0: spammer_a0,
        })
    {
        return Err("unexpected quarantine outcome");
    }
    if !registry.is_quarantined(&spammer_peer) || registry.is_quarantined(&honest_peer) {
        return Err("wrong quarantine state");
    }

    let dup = registry
        .apply_verified_slashing_receipt(&receipt)
        .map_err(|_| "duplicate receipt errored")?;
    if dup != (QuarantineOutcome::AlreadyQuarantined { peer_id: spammer_peer }) {
        return Err("duplicate receipt not idempotent");
    }
    Ok(())
}

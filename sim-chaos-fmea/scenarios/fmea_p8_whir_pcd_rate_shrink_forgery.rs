use pm_pcd_hypernova::ccs_instance::{CcsRole, DagInterval, build_valid_ccs_pair};
use pm_pcd_hypernova::hypernova_fold::{prove_hypernova_4ary_fold, verify_hypernova_4ary_fold};
use pm_pcd_hypernova::whir_rate_shrink::{
    WhirConfig, prove_whir_rate_shrink, verify_whir_production, verify_whir_rate_shrink,
};
use pm_pcd_hypernova::wire_pcd::{HyperNovaWhirPcdProof, SabCl14PcdTelemetry};
use pm_pcd_hypernova::{
    Fp61Ext2, MAX_PROOF_BYTES_N1024, NU_PCD, PcdError, SAB_CL14_WORD_COUNT, SAB_CL14_WORD_OFFSET,
};

pub fn run_scenario() -> Result<(), &'static str> {
    let i0 = DagInterval::new(1, 0).map_err(|_| "i0")?;
    let i1 = DagInterval::new(1, 4).map_err(|_| "i1")?;
    let i2 = DagInterval::new(1, 8).map_err(|_| "i2")?;
    let i3 = DagInterval::new(1, 12).map_err(|_| "i3")?;

    let (c0, w0) =
        build_valid_ccs_pair(CcsRole::MoeRouting, NU_PCD, 10, i0, &[1u8; 32]).map_err(|_| "c0")?;
    let (c1, w1) = build_valid_ccs_pair(CcsRole::DagBftQuorum, NU_PCD, 10, i1, &[2u8; 32])
        .map_err(|_| "c1")?;
    let (c2, w2) = build_valid_ccs_pair(CcsRole::OpfsPostAudit, NU_PCD, 10, i2, &[3u8; 32])
        .map_err(|_| "c2")?;
    let (c3, w3) = build_valid_ccs_pair(CcsRole::ParentEpochFold, NU_PCD, 10, i3, &[4u8; 32])
        .map_err(|_| "c3")?;

    let insts = [c0, c1, c2, c3];
    let wits = [w0, w1, w2, w3];
    let (fold_proof, lccs, folded_z) =
        prove_hypernova_4ary_fold(&insts, &wits).map_err(|_| "fold prove")?;
    let lccs_v = verify_hypernova_4ary_fold(&insts, &fold_proof).map_err(|_| "fold verify")?;
    if lccs != lccs_v {
        return Err("lccs mismatch");
    }

    let cfg = WhirConfig::for_testing(NU_PCD, 8).map_err(|_| "cfg")?;
    let whir = prove_whir_rate_shrink(&folded_z, &lccs.commitment, &cfg).map_err(|_| "whir")?;
    verify_whir_rate_shrink(&whir, &lccs.commitment, &cfg, false).map_err(|_| "whir verify")?;

    if verify_whir_production(&whir, &lccs.commitment) != Err(PcdError::PowVerificationFailed) {
        return Err("production pow gate did not enforce 20-bit grinding");
    }

    let full = HyperNovaWhirPcdProof {
        epoch: 11,
        fold_proof: fold_proof.clone(),
        whir_proof: whir.clone(),
    };
    let bytes = full.to_bytes().map_err(|_| "encode")?;
    if bytes.len() > MAX_PROOF_BYTES_N1024 {
        return Err("proof budget exceeded");
    }

    let mut bad_coset = whir.clone();
    bad_coset.round0_cosets[0][0] = bad_coset.round0_cosets[0][0].add(Fp61Ext2::ONE);
    if verify_whir_rate_shrink(&bad_coset, &lccs.commitment, &cfg, false)
        != Err(PcdError::MerkleProofInvalid)
    {
        return Err("coset forgery accepted");
    }

    let mut bad_poly = whir.clone();
    bad_poly.final_poly[0] = bad_poly.final_poly[0].add(Fp61Ext2::ONE);
    if verify_whir_rate_shrink(&bad_poly, &lccs.commitment, &cfg, false).is_ok() {
        return Err("final poly forgery accepted");
    }

    let mut sab = vec![0i32; SAB_CL14_WORD_OFFSET + SAB_CL14_WORD_COUNT];
    let tele = SabCl14PcdTelemetry::from_verified_fold(
        NU_PCD,
        cfg.pow_bits,
        lccs.interval,
        bytes.len(),
        whir.total_merkle_hashes(),
        cfg.num_rounds,
        24,
    );
    tele.write_to_sab_cl14(&mut sab).map_err(|_| "cl14 write")?;
    let back = SabCl14PcdTelemetry::read_from_sab_cl14(&sab).map_err(|_| "cl14 read")?;
    if back != tele {
        return Err("cl14 roundtrip mismatch");
    }
    Ok(())
}

#[test]
fn fmea_p8_whir_pcd_rate_shrink_forgery() -> Result<(), &'static str> {
    run_scenario()
}
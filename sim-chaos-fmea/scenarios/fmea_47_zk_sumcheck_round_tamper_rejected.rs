use pm_zk_sumcheck::field_ext2::Ext2;
use pm_zk_sumcheck::{
    MAX_ZK_SUMCHECK_VARS, MIN_SOUNDNESS_BITS_AT_V20, SeparableMaskPoly, SoundnessBudget,
    ZK_SUMCHECK_DST, ZkSumcheckContext, ZkSumcheckError, prove_zk_sumcheck_with_mask,
    verify_zk_sumcheck, verify_zk_sumcheck_with_dst, verify_zk_sumcheck_with_oracles,
};

fn build_context(num_vars: usize) -> ZkSumcheckContext {
    ZkSumcheckContext {
        abi_digest_32: [0xA1u8; 32],
        kernel_ir_hash_32: [0xB2u8; 32],
        pub_io_hash_32: [0xC3u8; 32],
        num_vars,
    }
}

#[test]
fn fmea_47_zk_sumcheck_round_tamper_rejected() -> Result<(), &'static str> {
    let budget_v20 = SoundnessBudget::for_vars(MAX_ZK_SUMCHECK_VARS)
        .map_err(|_| "soundness budget v20 failed")?;
    if budget_v20.soundness_bits < MIN_SOUNDNESS_BITS_AT_V20 {
        return Err("soundness bits below 116 at v=20");
    }

    let ctx = build_context(4);
    let n = 1usize << ctx.num_vars;
    let mut poly_a = Vec::with_capacity(n);
    let mut poly_b = Vec::with_capacity(n);
    for i in 0..n {
        let k = i as u64;
        poly_a.push(Ext2::new(k * 13 + 7, k * 29 + 3));
        poly_b.push(Ext2::new(k * 19 + 11, k * 37 + 5));
    }

    let mask = SeparableMaskPoly::<MAX_ZK_SUMCHECK_VARS>::from_seed(ctx.num_vars, &[0x47u8; 32])
        .map_err(|_| "mask seed failed")?;
    let proof = prove_zk_sumcheck_with_mask(&ctx, &poly_a, &poly_b, &mask, ZK_SUMCHECK_DST)
        .map_err(|_| "prove failed")?;
    let claim = verify_zk_sumcheck_with_oracles(
        &ctx,
        &proof,
        &poly_a,
        &poly_b,
        &mask,
        ZK_SUMCHECK_DST,
    )
    .map_err(|_| "honest verify failed")?;
    if claim.rho.is_zero() || claim.challenges.len() != ctx.num_vars {
        return Err("invalid honest claim");
    }

    for round_idx in 0..ctx.num_vars {
        for coeff_idx in 0..4usize {
            let mut tampered = proof.clone();
            tampered.rounds[round_idx].coeffs[coeff_idx] =
                tampered.rounds[round_idx].coeffs[coeff_idx].add(Ext2::ONE);
            if verify_zk_sumcheck(&ctx, &tampered).is_ok() {
                return Err("tampered round poly accepted");
            }
        }
    }

    let mut bad_claim = proof.clone();
    bad_claim.claim_h = bad_claim.claim_h.add(Ext2::ONE);
    if verify_zk_sumcheck(&ctx, &bad_claim).is_ok() {
        return Err("tampered claim_h accepted");
    }

    if verify_zk_sumcheck_with_dst(&ctx, &proof, b"PM-ZKSC-FP61E2-FORGED").is_ok() {
        return Err("wrong DST accepted");
    }

    let mut bad_ctx = ctx;
    bad_ctx.kernel_ir_hash_32[0] ^= 0x01;
    if verify_zk_sumcheck(&bad_ctx, &proof).is_ok() {
        return Err("wrong context accepted");
    }

    let mut bad_oracle = proof;
    bad_oracle.eval_a = bad_oracle.eval_a.add(Ext2::ONE);
    if verify_zk_sumcheck(&ctx, &bad_oracle) != Err(ZkSumcheckError::FinalOracleMismatch) {
        return Err("forged final oracle not rejected");
    }
    Ok(())
}

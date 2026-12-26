use pm_fec_transport::{
    GE_DEFAULT_EWMA_ALPHA_BPS, GE_FIXED_K, GE_MAX_R, GE_MIN_R, GeFecError,
    GilbertElliottFecController, RAPTORQ_SYMBOL_BYTES, cauchy_gf256_decode_systematic,
    cauchy_gf256_encode_systematic, isqrt_u128,
};

#[test]
fn fmea_52_gilbert_elliott_burst_loss_fec_recovery() -> Result<(), &'static str> {
    if isqrt_u128(u128::MAX) != u64::MAX {
        return Err("isqrt_u128 max mismatch");
    }
    let clean = GilbertElliottFecController::new();
    if clean.recommended_parity() != GE_MIN_R || clean.recommended_n() != 68 {
        return Err("clean channel did not yield R=4");
    }

    let burst = GilbertElliottFecController::with_params(300, 700, GE_DEFAULT_EWMA_ALPHA_BPS);
    let r = burst.recommended_parity();
    if !(36..=GE_MAX_R).contains(&r) {
        return Err("30% burst loss parity outside 36..=64");
    }
    let total_n = burst.recommended_n();

    let mut adaptive = GilbertElliottFecController::with_params(0, 2_000, 2_500);
    for step in 0..40usize {
        let lost = (step % 10) >= 7;
        adaptive.observe_packet_loss(lost);
    }
    if adaptive.recommended_parity() <= GE_MIN_R {
        return Err("adaptive EWMA did not increase parity under burst loss");
    }

    let mut source = Vec::with_capacity(GE_FIXED_K);
    for i in 0..GE_FIXED_K {
        let mut sym = vec![0u8; RAPTORQ_SYMBOL_BYTES];
        for (b, slot) in sym.iter_mut().enumerate() {
            *slot = ((i * 53 + b * 17 + 11) & 0xFF) as u8;
        }
        source.push(sym);
    }
    let frames = cauchy_gf256_encode_systematic(&source, r).map_err(|_| "cauchy encode failed")?;
    if frames.len() != total_n {
        return Err("unexpected encoded frame count");
    }

    if clean.recommended_n() >= total_n {
        return Err("clean channel did not save bandwidth vs burst channel");
    }

    let mut exact_burst_rx = Vec::with_capacity(GE_FIXED_K);
    for (idx, frame) in frames.iter().enumerate() {
        if !(10..10 + r).contains(&idx) {
            exact_burst_rx.push(frame.clone());
        }
    }
    if exact_burst_rx.len() != GE_FIXED_K {
        return Err("exact burst boundary surviving count != K");
    }
    let recovered = cauchy_gf256_decode_systematic(&exact_burst_rx, total_n)
        .map_err(|_| "cauchy exact burst boundary decode failed")?;
    if recovered != source {
        return Err("burst recovery payload mismatch");
    }

    if cauchy_gf256_decode_systematic(&exact_burst_rx[..GE_FIXED_K - 1], total_n)
        != Err(GeFecError::InsufficientShards)
    {
        return Err("insufficient shards accepted");
    }

    let mut sys_tampered = exact_burst_rx.clone();
    sys_tampered[0].payload[0] ^= 0x01;
    let sys_bad = cauchy_gf256_decode_systematic(&sys_tampered, total_n)
        .map_err(|_| "systematic tamper decode unexpectedly errored")?;
    if sys_bad == source {
        return Err("1-bit tampered systematic shard falsely matched source");
    }

    let mut parity_tampered = exact_burst_rx.clone();
    parity_tampered[GE_FIXED_K - 1].payload[17] ^= 0x01;
    let parity_bad = cauchy_gf256_decode_systematic(&parity_tampered, total_n)
        .map_err(|_| "parity tamper decode unexpectedly errored")?;
    if parity_bad == source {
        return Err("1-bit tampered parity shard falsely matched source");
    }

    let mut dup_rx = exact_burst_rx;
    dup_rx[GE_FIXED_K - 1] = dup_rx[0].clone();
    if cauchy_gf256_decode_systematic(&dup_rx, total_n) != Err(GeFecError::DuplicateShardIndex) {
        return Err("duplicate shard accepted");
    }
    Ok(())
}

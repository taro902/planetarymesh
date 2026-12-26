use pm_wgsl_jit::{
    Q16_SHIFT, ROOFLINE_MAX_DISPATCH_US, ROOFLINE_MAX_SMEM_BYTES, ROOFLINE_MIN_SMEM_BYTES,
    ROOFLINE_SMEM_ALIGN_BYTES, ROOFLINE_TILE_CANDIDATES, RooflineError, RooflineHwModel,
    RooflineProblem, RooflineTileSelector,
};

#[test]
fn fmea_53_roofline_governor_300us_microbatch_enforced() -> Result<(), &'static str> {
    let hw = RooflineHwModel {
        peak_gflops_q16: 1_000u64 << Q16_SHIFT,
        mem_bw_gbps_q16: 50u64 << Q16_SHIFT,
    };
    let selector = RooflineTileSelector::new(hw).map_err(|_| "selector init failed")?;

    let small_smem = RooflineProblem {
        m: 128,
        n: 128,
        k: 128,
        elem_bytes: 4,
        hw_smem_bytes: ROOFLINE_MIN_SMEM_BYTES,
        hw_max_invoc: 256,
    };
    let sel_small = selector.select(&small_smem).map_err(|_| "small smem select failed")?;
    if sel_small.candidate != ROOFLINE_TILE_CANDIDATES[0]
        || sel_small.smem_bytes != ROOFLINE_MIN_SMEM_BYTES
        || sel_small.per_batch_us > ROOFLINE_MAX_DISPATCH_US
    {
        return Err("minimal 2048 B SMEM tile selection violated");
    }

    let huge = RooflineProblem {
        m: 4_096,
        n: 4_096,
        k: 4_096,
        elem_bytes: 4,
        hw_smem_bytes: ROOFLINE_MAX_SMEM_BYTES,
        hw_max_invoc: 1_024,
    };
    let sel_huge = selector.select(&huge).map_err(|_| "huge select failed")?;
    if sel_huge.est_dispatch_us <= ROOFLINE_MAX_DISPATCH_US
        || sel_huge.micro_batches <= 1
        || sel_huge.per_batch_us > ROOFLINE_MAX_DISPATCH_US
        || !sel_huge.smem_bytes.is_multiple_of(ROOFLINE_SMEM_ALIGN_BYTES)
        || sel_huge.smem_bytes > ROOFLINE_MAX_SMEM_BYTES
    {
        return Err("300us micro-batch governor violated");
    }
    if u128::from(sel_huge.micro_batches) * u128::from(sel_huge.per_batch_us)
        < u128::from(sel_huge.est_dispatch_us)
    {
        return Err("micro-batch total budget under-covers dispatch");
    }

    let under_smem = RooflineProblem {
        hw_smem_bytes: ROOFLINE_MIN_SMEM_BYTES - 1,
        ..small_smem
    };
    if selector.select(&under_smem) != Err(RooflineError::InsufficientSharedMemory) {
        return Err("smem below 2048 B accepted");
    }
    let zero_k = RooflineProblem { k: 0, ..small_smem };
    if selector.select(&zero_k) != Err(RooflineError::ZeroDimension) {
        return Err("zero dimension accepted");
    }
    Ok(())
}

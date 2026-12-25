use crate::tier_classifier::HardwareProfileSummary;

pub const PORTABLE_MAX_SMEM_BYTES: u32 = 16_384;
pub const PORTABLE_MAX_INVOCATIONS: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct XorSwizzleParams {
    pub tile_k: u32,
    pub c_row_v4: u32,
    pub row_shift: u32,
    pub xor_mask: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutotunedTileSchedule {
    pub wg_tile_m: u32,
    pub wg_tile_n: u32,
    pub wg_tile_k: u32,
    pub thread_tile_m: u32,
    pub thread_tile_n: u32,
    pub wg_size_x: u32,
    pub wg_size_y: u32,
    pub smem_bytes: u32,
    pub double_buffered: bool,
    pub swizzle: XorSwizzleParams,
    pub estimated_regs_per_thread: u32,
    pub arithmetic_intensity: f32,
    pub is_compute_bound: bool,
}

#[must_use]
pub const fn compute_xor_swizzle(tile_k: u32) -> XorSwizzleParams {
    let tk = if tile_k == 64 {
        64
    } else if tile_k == 32 {
        32
    } else {
        16
    };
    let c_row_v4 = tk / 4;
    let row_shift = if tk == 16 { 1 } else { 0 };
    let cap = if c_row_v4 < 8 { c_row_v4 } else { 8 };
    let xor_mask = cap - 1;
    XorSwizzleParams {
        tile_k: tk,
        c_row_v4,
        row_shift,
        xor_mask,
    }
}

#[must_use]
pub const fn verify_swizzle_32_banks(swiz: XorSwizzleParams) -> bool {
    if swiz.tile_k != 16 && swiz.tile_k != 32 && swiz.tile_k != 64 {
        return false;
    }
    if swiz.c_row_v4 != swiz.tile_k / 4 || swiz.row_shift >= 32 {
        return false;
    }
    let mut c = 0u32;
    while c < swiz.c_row_v4 {
        let mut bank_mask = 0u32;
        let mut r = 0u32;
        while r < 8 {
            let mapped = c ^ ((r >> swiz.row_shift) & swiz.xor_mask);
            if mapped >= swiz.c_row_v4 {
                return false;
            }
            let base_word = r * swiz.tile_k + mapped * 4;
            let mut lane = 0u32;
            while lane < 4 {
                bank_mask |= 1u32 << ((base_word + lane) & 31);
                lane += 1;
            }
            r += 1;
        }
        if bank_mask != 0xFFFF_FFFF {
            return false;
        }
        c += 1;
    }
    true
}

#[must_use]
pub fn autotune_gemm_schedule(
    profile: &HardwareProfileSummary,
    m: u32,
    n: u32,
    k: u32,
    backend_reg_overhead: u32,
) -> AutotunedTileSchedule {
    let smem_limit = if profile.max_smem_bytes < PORTABLE_MAX_SMEM_BYTES {
        profile.max_smem_bytes
    } else {
        PORTABLE_MAX_SMEM_BYTES
    };
    let reg_budget = if profile.is_tbdr && profile.max_regs_per_thread > 48 {
        48
    } else {
        profile.max_regs_per_thread
    };

    let mut wg_m = if m >= 64 && !profile.is_tbdr { 64u32 } else { 32u32 };
    let mut wg_n = if n >= 64 && !profile.is_tbdr { 64u32 } else { 32u32 };
    let wg_k = if k >= 32 && wg_m == 32 && wg_n == 32 && smem_limit >= 16_384 {
        32u32
    } else {
        16u32
    };

    let wg_x = if wg_n >= 64 { 16u32 } else { 8u32 };
    let wg_y = if wg_m >= 64 { 16u32 } else { 8u32 };
    let mut tm = wg_m / wg_y;
    let mut tn = wg_n / wg_x;

    while (tm * tn)
        .saturating_add(tm)
        .saturating_add(tn)
        .saturating_add(backend_reg_overhead)
        > reg_budget
        && (tm > 2 || tn > 2)
    {
        if tm >= tn && tm > 2 {
            tm /= 2;
            wg_m = tm * wg_y;
        } else if tn > 2 {
            tn /= 2;
            wg_n = tn * wg_x;
        }
    }

    let single_buf = (wg_m * wg_k + wg_k * wg_n) * 4;
    let double_buffered = single_buf.saturating_mul(2) <= smem_limit;
    let smem_bytes = if double_buffered {
        single_buf * 2
    } else {
        single_buf
    };

    let flops_per_tile = 2.0 * (wg_m as f32) * (wg_n as f32) * (wg_k as f32);
    let bytes_per_tile = 4.0 * ((wg_m * wg_k + wg_k * wg_n) as f32);
    let ai = if bytes_per_tile > 0.0 {
        flops_per_tile / bytes_per_tile
    } else {
        0.0
    };

    AutotunedTileSchedule {
        wg_tile_m: wg_m,
        wg_tile_n: wg_n,
        wg_tile_k: wg_k,
        thread_tile_m: tm,
        thread_tile_n: tn,
        wg_size_x: wg_x,
        wg_size_y: wg_y,
        smem_bytes,
        double_buffered,
        swizzle: compute_xor_swizzle(wg_k),
        estimated_regs_per_thread: (tm * tn)
            .saturating_add(tm)
            .saturating_add(tn)
            .saturating_add(backend_reg_overhead),
        arithmetic_intensity: ai,
        is_compute_bound: ai >= profile.ridge_point_flops_per_byte,
    }
}

const _: () = {
    assert!(verify_swizzle_32_banks(compute_xor_swizzle(16)));
    assert!(verify_swizzle_32_banks(compute_xor_swizzle(32)));
    assert!(verify_swizzle_32_banks(compute_xor_swizzle(64)));
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch3_bank_tbdr_detector::GpuArchitectureClass;
    use crate::epoch4_golden_determinism_gate::DeterminismGrade;
    use crate::tier_classifier::ComputeTier;

    #[test]
    fn autotuner_respects_16kib_smem_and_tbdr_register_ceiling() {
        let mobile = HardwareProfileSummary {
            tier: ComputeTier::MobileTbdrHigh,
            arch_class: GpuArchitectureClass::MobileTbdr,
            determinism_grade: DeterminismGrade::BitExactVerified,
            effective_bandwidth_gbps: 45.0,
            peak_fp32_gflops: 1_200.0,
            ridge_point_flops_per_byte: 26.7,
            subgroup_size: 32,
            estimated_compute_units: 8,
            max_smem_bytes: 16_384,
            max_invocations: 256,
            max_regs_per_thread: 48,
            is_tbdr: true,
            has_shader_f16: true,
            baseline_cadence_us: 2_950.0,
            requires_async_rfp_fine_pass: false,
            measurement_rel_error: 0.004,
        };
        let sched = autotune_gemm_schedule(&mobile, 1024, 1024, 1024, 14);
        assert!(sched.smem_bytes <= PORTABLE_MAX_SMEM_BYTES);
        assert!(sched.wg_size_x * sched.wg_size_y <= PORTABLE_MAX_INVOCATIONS);
        assert!(sched.estimated_regs_per_thread <= 48);
        assert!(verify_swizzle_32_banks(sched.swizzle));
        assert!(!verify_swizzle_32_banks(XorSwizzleParams {
            tile_k: 32,
            c_row_v4: 8,
            row_shift: 32,
            xor_mask: 7,
        }));
        let sat = autotune_gemm_schedule(&mobile, 64, 64, 64, u32::MAX);
        assert_eq!(sat.estimated_regs_per_thread, u32::MAX);
    }
}
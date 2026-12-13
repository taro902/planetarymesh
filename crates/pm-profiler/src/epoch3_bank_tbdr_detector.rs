use crate::epoch0_adapter_limits::midpoint_elapsed_us;

pub const EPOCH3_BUDGET_US: u32 = 4_500;
pub const EPOCH3_BANK_STEPS: u32 = 5;
pub const EPOCH3_BANK_STEP_US: u32 = 500;
pub const EPOCH3_TBDR_PROBES: u32 = 2;
pub const EPOCH3_TBDR_PROBE_US: u32 = 1_000;

pub const TBDR_SCATTER_RATIO_THRESHOLD: f32 = 3.2;
pub const BANK_PROBE_STRIDES: [u32; 5] = [1, 2, 4, 8, 32];

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuArchitectureClass {
    ImmediateModeDiscrete = 0,
    UnifiedTileMemory = 1,
    MobileTbdr = 2,
    SoftwareFallback = 3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epoch3Report {
    pub shared_bank_count: u32,
    pub bank_conflict_penalty: f32,
    pub swizzle_speedup: f32,
    pub tbdr_scatter_ratio: f32,
    pub is_tbdr: bool,
    pub arch_class: GpuArchitectureClass,
}

#[must_use]
pub fn evaluate_epoch3(
    bank_stride_floor_us: &[f64; 5],
    swizzled_floor_us: f64,
    tiled_floor_us: f64,
    scattered_floor_us: f64,
    granularity_us: f32,
    peak_gflops: f32,
    bandwidth_gbps: f32,
) -> Epoch3Report {
    let base_bank = midpoint_elapsed_us(bank_stride_floor_us[0], granularity_us);
    let stride32_bank = midpoint_elapsed_us(bank_stride_floor_us[4], granularity_us);
    let swiz_bank = midpoint_elapsed_us(swizzled_floor_us, granularity_us);

    let bank_penalty = if base_bank > 0.1 {
        (stride32_bank / base_bank) as f32
    } else {
        1.0
    };
    let swizzle_speedup = if swiz_bank > 0.1 {
        (stride32_bank / swiz_bank) as f32
    } else {
        1.0
    };
    let bank_count = if bank_penalty >= 2.0 { 32u32 } else { 16u32 };

    let tiled_mid = midpoint_elapsed_us(tiled_floor_us, granularity_us);
    let scattered_mid = midpoint_elapsed_us(scattered_floor_us, granularity_us);
    let tbdr_ratio = if tiled_mid > 0.1 {
        (scattered_mid / tiled_mid) as f32
    } else {
        1.0
    };
    let is_tbdr = tbdr_ratio > TBDR_SCATTER_RATIO_THRESHOLD;

    let arch_class = if peak_gflops < 50.0 {
        GpuArchitectureClass::SoftwareFallback
    } else if is_tbdr && bandwidth_gbps >= 90.0 && peak_gflops >= 2_000.0 {
        GpuArchitectureClass::UnifiedTileMemory
    } else if is_tbdr {
        GpuArchitectureClass::MobileTbdr
    } else {
        GpuArchitectureClass::ImmediateModeDiscrete
    };

    Epoch3Report {
        shared_bank_count: bank_count,
        bank_conflict_penalty: bank_penalty,
        swizzle_speedup,
        tbdr_scatter_ratio: tbdr_ratio,
        is_tbdr,
        arch_class,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tbdr_ratio_threshold_3_2x_and_bank_conflict_detection() {
        let strides = [100.0, 140.0, 210.0, 350.0, 920.0];
        let rep_mobile = evaluate_epoch3(&strides, 110.0, 250.0, 950.0, 20.0, 600.0, 42.0);
        assert!(rep_mobile.is_tbdr);
        assert!(rep_mobile.tbdr_scatter_ratio > TBDR_SCATTER_RATIO_THRESHOLD);
        assert_eq!(rep_mobile.arch_class, GpuArchitectureClass::MobileTbdr);
        assert_eq!(rep_mobile.shared_bank_count, 32);
        assert!(rep_mobile.swizzle_speedup > 5.0);

        let rep_apple = evaluate_epoch3(&strides, 105.0, 220.0, 880.0, 5.0, 3_600.0, 150.0);
        assert!(rep_apple.is_tbdr);
        assert_eq!(rep_apple.arch_class, GpuArchitectureClass::UnifiedTileMemory);

        let rep_dgpu = evaluate_epoch3(&strides, 105.0, 300.0, 620.0, 5.0, 15_000.0, 500.0);
        assert!(!rep_dgpu.is_tbdr);
        assert_eq!(rep_dgpu.arch_class, GpuArchitectureClass::ImmediateModeDiscrete);
    }
}
use crate::RNS_SPLIT_K_CEILING;
use crate::egraph_cost_extractor::HardwareProfileCost;
use crate::micro_ir_bytecode::PrecisionMode;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PolyhedralSchedule {
    pub tile_m: u32,
    pub tile_n: u32,
    pub tile_k: u32,
    pub wg_x: u32,
    pub wg_y: u32,
    pub reg_m: u32,
    pub reg_n: u32,
    pub shared_mem_used_bytes: u32,
    pub regs_per_thread: u32,
    pub swizzle_shift: u32,
    pub swizzle_mask: u32,
    pub k_split: u32,
    pub rns8_two_pass_vec4: bool,
    pub objective_score: u32,
}

pub const fn xor_swizzle_v4(row: u32, col_v4: u32, tile_k: u32) -> Option<u32> {
    let c_row = tile_k / 4;
    if col_v4 >= c_row {
        return None;
    }
    match tile_k {
        16 => Some(col_v4 ^ ((row >> 1) & 3)),
        32 | 64 => Some(col_v4 ^ (row & 7)),
        _ => None,
    }
}

pub const fn swizzle_params_for_tk(tile_k: u32) -> Option<(u32, u32)> {
    match tile_k {
        16 => Some((1, 3)),
        32 | 64 => Some((0, 7)),
        _ => None,
    }
}

pub fn synthesize_polyhedral_schedule(
    hw: &HardwareProfileCost,
    precision: PrecisionMode,
    k_total: u32,
) -> Option<PolyhedralSchedule> {
    if hw.shared_mem_bytes < 4096 || hw.subgroup_size == 0 || hw.max_regs_no_spill < 16 || k_total == 0 {
        return None;
    }
    let k_split = if k_total < RNS_SPLIT_K_CEILING {
        k_total
    } else {
        RNS_SPLIT_K_CEILING
    };
    let pass_modes: [(u32, bool); 2] = match precision {
        PrecisionMode::Ozaki4Int8 | PrecisionMode::Q824Fixed => [(4, false), (4, false)],
        PrecisionMode::Rns4Vec4 => [(16, false), (16, false)],
        PrecisionMode::Rns5Fast | PrecisionMode::Rns8Full => [(32, false), (16, true)],
    };
    let num_modes = if matches!(precision, PrecisionMode::Rns5Fast | PrecisionMode::Rns8Full) {
        2usize
    } else {
        1usize
    };

    let tk_choices = [16u32, 32, 64];
    let wg_x_choices = [4u32, 8, 16, 32];
    let wg_y_choices = [1u32, 2, 4, 8, 16];
    let reg_choices = [1u32, 2, 4];

    for mode_idx in 0..num_modes {
        let (elem_bytes, two_pass) = pass_modes[mode_idx];
        let lanes_per_elem = if elem_bytes / 4 > 1 { elem_bytes / 4 } else { 1 };
        let mut best: Option<PolyhedralSchedule> = None;

        for &tk in tk_choices.iter() {
            let Some((swz_s, swz_m)) = swizzle_params_for_tk(tk) else {
                continue;
            };
            for &wg_x in wg_x_choices.iter() {
                for &wg_y in wg_y_choices.iter() {
                    let threads = wg_x * wg_y;
                    if threads < hw.subgroup_size || threads > 256 || (threads % hw.subgroup_size) != 0 {
                        continue;
                    }
                    for &reg_m in reg_choices.iter() {
                        for &reg_n in reg_choices.iter() {
                            let tm = wg_y * reg_m;
                            let tn = wg_x * reg_n;
                            if tm > 64 || tn > 64 {
                                continue;
                            }
                            let shared_bytes = (tm * tk + tk * tn) * elem_bytes;
                            if shared_bytes > hw.shared_mem_bytes {
                                continue;
                            }
                            let regs = (reg_m * reg_n + reg_m + reg_n) * lanes_per_elem + 8;
                            if regs > hw.max_regs_no_spill {
                                continue;
                            }
                            let ai_score = (2 * tm * tn * 1024) / (tm + tn);
                            let barrier_bonus = tk * 64;
                            let mut score = ai_score + barrier_bonus;
                            if hw.is_tbdr && shared_bytes > hw.shared_mem_bytes / 2 {
                                score = (score * 7) / 8;
                            }
                            let better = match best {
                                None => true,
                                Some(prev) => score > prev.objective_score,
                            };
                            if better {
                                best = Some(PolyhedralSchedule {
                                    tile_m: tm,
                                    tile_n: tn,
                                    tile_k: tk,
                                    wg_x,
                                    wg_y,
                                    reg_m,
                                    reg_n,
                                    shared_mem_used_bytes: shared_bytes,
                                    regs_per_thread: regs,
                                    swizzle_shift: swz_s,
                                    swizzle_mask: swz_m,
                                    k_split,
                                    rns8_two_pass_vec4: two_pass,
                                    objective_score: score,
                                });
                            }
                        }
                    }
                }
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyhedral_scheduler_covers_all_15_gpu_precision_profiles_without_spill() {
        let profiles = [
            HardwareProfileCost::mobile_tbdr_16k(),
            HardwareProfileCost {
                shared_mem_bytes: 32_768,
                subgroup_size: 32,
                max_regs_no_spill: 64,
                is_tbdr: true,
                global_mem_cost_per_pass: 110,
                alu_cost_rns4: 18,
                alu_cost_rns8: 40,
            },
            HardwareProfileCost::desktop_imr_32k(32),
            HardwareProfileCost::desktop_imr_32k(64),
            HardwareProfileCost {
                shared_mem_bytes: 16_384,
                subgroup_size: 4,
                max_regs_no_spill: 24,
                is_tbdr: true,
                global_mem_cost_per_pass: 220,
                alu_cost_rns4: 30,
                alu_cost_rns8: 68,
            },
        ];
        let modes = [
            PrecisionMode::Ozaki4Int8,
            PrecisionMode::Rns4Vec4,
            PrecisionMode::Rns8Full,
        ];
        for hw in profiles.iter() {
            for &mode in modes.iter() {
                let Some(sched) = synthesize_polyhedral_schedule(hw, mode, 16_384) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                assert!(sched.shared_mem_used_bytes <= hw.shared_mem_bytes);
                assert!(sched.regs_per_thread <= hw.max_regs_no_spill);
                assert!(sched.k_split <= RNS_SPLIT_K_CEILING);
                assert_eq!((sched.wg_x * sched.wg_y) % hw.subgroup_size, 0);
            }
        }
    }
}
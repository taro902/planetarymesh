const TARGET_BUDGET_US: u32 = 300;
const TRIGGER_US: u32 = 285;
const SETPOINT_US: u32 = 270;
const MIN_AGENTS: u32 = 1_024;
const MAX_AGENTS: u32 = 16_384;

fn governor_step(current_agents: u32, measured_gpu_us: u32) -> u32 {
    if measured_gpu_us > TRIGGER_US {
        let scaled = ((current_agents as u64) * (SETPOINT_US as u64)) / (measured_gpu_us as u64);
        let s32 = scaled as u32;
        if s32 < MIN_AGENTS {
            MIN_AGENTS
        } else if s32 > MAX_AGENTS {
            MAX_AGENTS
        } else {
            s32
        }
    } else {
        current_agents
    }
}

fn simulate_gpu_frame_us(agents: u32, thermal_slowdown_pct: u32) -> u32 {
    let base_fixed_us = 18u32 + 34 + 74 + 58 + 48;
    let instanced_pass3_us = (68u64 * (agents as u64)) / (MAX_AGENTS as u64);
    let nominal = base_fixed_us + (instanced_pass3_us as u32);
    ((nominal as u64) * (thermal_slowdown_pct as u64) / 100u64) as u32
}

pub fn run_scenario() -> Result<(), &'static str> {
    let pass_sum: u32 = 18 + 34 + 68 + 74 + 58 + 48;
    if pass_sum != TARGET_BUDGET_US {
        return Err("6-pass nominal budget != 300us");
    }

    let mut agents = MAX_AGENTS;
    let mut ring_gpu_us = [260u32; 3];
    let mut converged = false;
    let mut frame = 0usize;
    while frame < 16 {
        let measured_now = simulate_gpu_frame_us(agents, 125);
        let write_slot = frame % 3;
        ring_gpu_us[write_slot] = measured_now;
        if frame >= 2 {
            let read_slot = (frame - 2) % 3;
            let delayed_us = ring_gpu_us[read_slot];
            agents = governor_step(agents, delayed_us);
            if !(MIN_AGENTS..=MAX_AGENTS).contains(&agents) {
                return Err("agent count escaped clamp bounds");
            }
            if simulate_gpu_frame_us(agents, 125) <= TARGET_BUDGET_US {
                converged = true;
            }
        }
        frame += 1;
    }
    if !converged {
        return Err("timestamp governor failed to clamp GPU time <= 300us under 25% slowdown");
    }

    let extreme = governor_step(MAX_AGENTS, 10_000);
    if extreme != MIN_AGENTS {
        return Err("governor failed lower clamp at 1024 agents");
    }
    Ok(())
}

#[test]
fn fmea_p8_gpu_timestamp_governor_overrun() -> Result<(), &'static str> {
    run_scenario()
}
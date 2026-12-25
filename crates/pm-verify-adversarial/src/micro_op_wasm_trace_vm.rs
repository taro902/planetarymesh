use pm_numerics::{
    M8_HALF, encode_i64_residues, mersenne61_add, mersenne61_mul, reconstruct_signed,
};

use crate::fiat_shamir_transcript::FiatShamirTranscript;

pub const TRACE_MAGIC: u32 = 0x504D_5456;
pub const TRACE_REG_COUNT: usize = 32;
pub const TRACE_MAX_INSTRUCTIONS: usize = 256;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TraceOpcode {
    Nop = 0,
    LoadInput = 1,
    RnsEncode = 2,
    RnsFmaTile = 3,
    GarnerReconstruct = 4,
    SplitKReduce = 5,
    OzakiSlice = 6,
    OzakiFmaTile = 7,
    ThreeBinReduce = 8,
    Q824Activation = 9,
    BlockedEllpackSpmm = 10,
    WavefrontCompact = 11,
    SwizzleLoad = 12,
    SwizzleStore = 13,
    Barrier = 14,
    PadTo64 = 15,
    Halt = 255,
}

impl TraceOpcode {
    #[must_use]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Nop),
            1 => Some(Self::LoadInput),
            2 => Some(Self::RnsEncode),
            3 => Some(Self::RnsFmaTile),
            4 => Some(Self::GarnerReconstruct),
            5 => Some(Self::SplitKReduce),
            6 => Some(Self::OzakiSlice),
            7 => Some(Self::OzakiFmaTile),
            8 => Some(Self::ThreeBinReduce),
            9 => Some(Self::Q824Activation),
            10 => Some(Self::BlockedEllpackSpmm),
            11 => Some(Self::WavefrontCompact),
            12 => Some(Self::SwizzleLoad),
            13 => Some(Self::SwizzleStore),
            14 => Some(Self::Barrier),
            15 => Some(Self::PadTo64),
            255 => Some(Self::Halt),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceInstruction {
    pub opcode: u8,
    pub flags: u8,
    pub dst_reg: u16,
    pub src_reg_a: u16,
    pub src_reg_b: u16,
    pub imm0: u32,
    pub imm1: u32,
}

impl TraceInstruction {
    #[must_use]
    pub const fn from_le_bytes(b: &[u8; 16]) -> Self {
        Self {
            opcode: b[0],
            flags: b[1],
            dst_reg: u16::from_le_bytes([b[2], b[3]]),
            src_reg_a: u16::from_le_bytes([b[4], b[5]]),
            src_reg_b: u16::from_le_bytes([b[6], b[7]]),
            imm0: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            imm1: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TraceVmError {
    UnknownOpcode(u8),
    RegisterOutOfBounds(u16),
    AlreadyHalted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceVmState {
    pub pc: u32,
    pub regs: [u64; TRACE_REG_COUNT],
    pub halted: bool,
    pub step_count: u64,
}

impl TraceVmState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pc: 0,
            regs: [0; TRACE_REG_COUNT],
            halted: false,
            step_count: 0,
        }
    }
}

impl Default for TraceVmState {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
pub fn execute_single_micro_op(
    mut state: TraceVmState,
    inst: TraceInstruction,
) -> Result<TraceVmState, TraceVmError> {
    if state.halted {
        return Err(TraceVmError::AlreadyHalted);
    }
    let Some(op) = TraceOpcode::from_u8(inst.opcode) else {
        return Err(TraceVmError::UnknownOpcode(inst.opcode));
    };

    let dst = inst.dst_reg as usize;
    let src_a = inst.src_reg_a as usize;
    let src_b = inst.src_reg_b as usize;
    if dst >= TRACE_REG_COUNT {
        return Err(TraceVmError::RegisterOutOfBounds(inst.dst_reg));
    }
    if src_a >= TRACE_REG_COUNT {
        return Err(TraceVmError::RegisterOutOfBounds(inst.src_reg_a));
    }
    if src_b >= TRACE_REG_COUNT {
        return Err(TraceVmError::RegisterOutOfBounds(inst.src_reg_b));
    }

    match op {
        TraceOpcode::Nop | TraceOpcode::Barrier => {}
        TraceOpcode::LoadInput => {
            state.regs[dst] = ((inst.imm1 as u64) << 32) | (inst.imm0 as u64);
        }
        TraceOpcode::RnsEncode => {
            let signed = (state.regs[src_a] as i64).clamp(-(M8_HALF as i64), M8_HALF as i64);
            let res = encode_i64_residues(signed);
            state.regs[dst] = u64::from_le_bytes(res);
        }
        TraceOpcode::RnsFmaTile => {
            let prod = mersenne61_mul(state.regs[src_a], state.regs[src_b]);
            state.regs[dst] = mersenne61_add(state.regs[dst], prod);
        }
        TraceOpcode::GarnerReconstruct => {
            let bytes = state.regs[src_a].to_le_bytes();
            if let Ok(out) = reconstruct_signed(bytes) {
                state.regs[dst] = if (inst.flags & 1) != 0 {
                    out.mersenne61_value
                } else {
                    out.signed_value as u64
                };
            }
        }
        TraceOpcode::SplitKReduce | TraceOpcode::ThreeBinReduce => {
            state.regs[dst] = mersenne61_add(state.regs[src_a], state.regs[src_b]);
        }
        TraceOpcode::OzakiSlice | TraceOpcode::OzakiFmaTile => {
            let a = (state.regs[src_a] as i64).clamp(-127, 127);
            let b = (state.regs[src_b] as i64).clamp(-127, 127);
            state.regs[dst] = (state.regs[dst] as i64).wrapping_add(a * b) as u64;
        }
        TraceOpcode::Q824Activation => {
            let x = state.regs[src_a] as i32;
            let q = pm_numerics::tanh_q824(x);
            state.regs[dst] = (q as i64) as u64;
        }
        TraceOpcode::SwizzleLoad | TraceOpcode::SwizzleStore => {
            let row = state.regs[src_a] as u32;
            let col_v4 = state.regs[src_b] as u32;
            let shift = inst.imm0 & 31;
            let mask = inst.imm1 & 7;
            state.regs[dst] = (col_v4 ^ ((row >> shift) & mask)) as u64;
        }
        TraceOpcode::PadTo64 => {
            let logical = state.regs[src_a];
            state.regs[dst] = logical.div_ceil(64).saturating_mul(64);
        }
        TraceOpcode::BlockedEllpackSpmm | TraceOpcode::WavefrontCompact => {
            state.regs[dst] = state.regs[src_a].wrapping_add(state.regs[src_b]);
        }
        TraceOpcode::Halt => {
            state.halted = true;
        }
    }

    state.pc = state.pc.wrapping_add(1);
    state.step_count = state.step_count.wrapping_add(1);
    Ok(state)
}

#[must_use]
pub fn hash_vm_state(state: &TraceVmState) -> [u8; 32] {
    let mut tr = FiatShamirTranscript::new(b"PM-TRACE-VM-STATE");
    tr.append_u64(b"pc", state.pc as u64);
    tr.append_u64(b"steps", state.step_count);
    tr.append_u64(b"halted", if state.halted { 1 } else { 0 });
    let mut i = 0;
    while i < TRACE_REG_COUNT {
        tr.append_u64(b"reg", state.regs[i]);
        i += 1;
    }
    tr.challenge_bytes(b"state_root")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_to_64_saturates_near_u64_max() {
        let mut st = TraceVmState::new();
        st.regs[0] = u64::MAX;
        let inst = TraceInstruction {
            opcode: TraceOpcode::PadTo64 as u8,
            flags: 0,
            dst_reg: 1,
            src_reg_a: 0,
            src_reg_b: 0,
            imm0: 0,
            imm1: 0,
        };
        let Ok(out) = execute_single_micro_op(st, inst) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(out.regs[1], u64::MAX);
    }

    #[test]
    fn adv_trace_vm_rejects_unknown_op_oob_reg_and_post_halt() {
        let st = TraceVmState::new();
        let bad_op = TraceInstruction {
            opcode: 200,
            flags: 0,
            dst_reg: 0,
            src_reg_a: 0,
            src_reg_b: 0,
            imm0: 0,
            imm1: 0,
        };
        assert_eq!(execute_single_micro_op(st, bad_op), Err(TraceVmError::UnknownOpcode(200)));
        let bad_reg = TraceInstruction {
            opcode: TraceOpcode::Nop as u8,
            flags: 0,
            dst_reg: TRACE_REG_COUNT as u16,
            src_reg_a: 0,
            src_reg_b: 0,
            imm0: 0,
            imm1: 0,
        };
        assert_eq!(
            execute_single_micro_op(st, bad_reg),
            Err(TraceVmError::RegisterOutOfBounds(TRACE_REG_COUNT as u16))
        );
        let halt = TraceInstruction {
            opcode: TraceOpcode::Halt as u8,
            flags: 0,
            dst_reg: 0,
            src_reg_a: 0,
            src_reg_b: 0,
            imm0: 0,
            imm1: 0,
        };
        let Ok(halted) = execute_single_micro_op(st, halt) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(execute_single_micro_op(halted, halt), Err(TraceVmError::AlreadyHalted));
    }
}
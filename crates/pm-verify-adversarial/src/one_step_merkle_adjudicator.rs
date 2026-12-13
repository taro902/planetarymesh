use crate::micro_op_wasm_trace_vm::{
    TraceInstruction, TraceVmError, TraceVmState, execute_single_micro_op, hash_vm_state,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdjudicationError {
    PreStateRootMismatch,
    VmExecutionFault(TraceVmError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdjudicationClaim {
    pub agreed_pre_root: [u8; 32],
    pub pre_state: TraceVmState,
    pub instruction: TraceInstruction,
    pub defender_claimed_post_root: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdjudicationVerdict {
    pub true_post_root: [u8; 32],
    pub defender_matches_truth: bool,
    pub slash_defender: bool,
    pub slash_challenger: bool,
}

#[must_use]
pub fn adjudicate_one_step(claim: &AdjudicationClaim) -> Result<AdjudicationVerdict, AdjudicationError> {
    let actual_pre_root = hash_vm_state(&claim.pre_state);
    if actual_pre_root != claim.agreed_pre_root {
        return Err(AdjudicationError::PreStateRootMismatch);
    }

    let post_state = match execute_single_micro_op(claim.pre_state, claim.instruction) {
        Ok(s) => s,
        Err(e) => return Err(AdjudicationError::VmExecutionFault(e)),
    };
    let true_post_root = hash_vm_state(&post_state);
    let defender_correct = true_post_root == claim.defender_claimed_post_root;

    Ok(AdjudicationVerdict {
        true_post_root,
        defender_matches_truth: defender_correct,
        slash_defender: !defender_correct,
        slash_challenger: defender_correct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::micro_op_wasm_trace_vm::TraceOpcode;

    #[test]
    fn one_step_adjudicator_slashes_fraudulent_defender_and_protects_honest_defender() {
        let mut pre = TraceVmState::new();
        pre.regs[1] = 100;
        pre.regs[2] = 25;
        let pre_root = hash_vm_state(&pre);
        let inst = TraceInstruction {
            opcode: TraceOpcode::RnsFmaTile as u8,
            flags: 0,
            dst_reg: 3,
            src_reg_a: 1,
            src_reg_b: 2,
            imm0: 1024,
            imm1: 125,
        };

        let Ok(honest_post) = execute_single_micro_op(pre, inst) else {
            assert_eq!(0, 1);
            return;
        };
        let honest_root = hash_vm_state(&honest_post);

        let Ok(v_honest) = adjudicate_one_step(&AdjudicationClaim {
            agreed_pre_root: pre_root,
            pre_state: pre,
            instruction: inst,
            defender_claimed_post_root: honest_root,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(v_honest.defender_matches_truth);
        assert!(v_honest.slash_challenger);

        let mut forged_root = honest_root;
        forged_root[0] ^= 1;
        let Ok(v_fraud) = adjudicate_one_step(&AdjudicationClaim {
            agreed_pre_root: pre_root,
            pre_state: pre,
            instruction: inst,
            defender_claimed_post_root: forged_root,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(!v_fraud.defender_matches_truth);
        assert!(v_fraud.slash_defender);
    }
}
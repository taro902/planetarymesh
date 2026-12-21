use pm_verify_adversarial::{
    AdjudicationClaim, BisectionEvent, BisectionState, LazyBisectionFsm, TraceInstruction,
    TraceOpcode, TraceVmState, adjudicate_one_step, execute_single_micro_op, hash_vm_state,
};

#[test]
fn fmea_p4_6round_bisection_resolves_dispute_and_slashes_griefing_challenger() {
    let Ok(mut fsm) = LazyBisectionFsm::try_new(0, 16_777_216, 16, 5_000, 5_000) else {
        assert_eq!(0, 1);
        return;
    };
    for _ in 0..6 {
        assert!(fsm
            .step(BisectionEvent::DefenderCommitsSegments { segment_count: 16 })
            .is_ok());
        assert!(fsm
            .step(BisectionEvent::ChallengerSelectsSegment { segment_index: 3 })
            .is_ok());
    }
    assert_eq!(fsm.round(), 6);
    assert_eq!(fsm.state(), BisectionState::ReadyForOneStepAdjudication);

    let mut pre = TraceVmState::new();
    pre.regs[1] = 42;
    pre.regs[2] = 9;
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
    let Ok(post) = execute_single_micro_op(pre, inst) else {
        assert_eq!(0, 1);
        return;
    };
    let honest_post_root = hash_vm_state(&post);

    let Ok(verdict) = adjudicate_one_step(&AdjudicationClaim {
        agreed_pre_root: pre_root,
        pre_state: pre,
        instruction: inst,
        defender_claimed_post_root: honest_post_root,
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(verdict.defender_matches_truth && verdict.slash_challenger);

    let Ok(final_out) = fsm.step(BisectionEvent::OneStepVerdict {
        challenger_won: verdict.slash_defender,
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(final_out.slashed_challenger);
    assert_eq!(fsm.bonds(), (5_000, 0));
}
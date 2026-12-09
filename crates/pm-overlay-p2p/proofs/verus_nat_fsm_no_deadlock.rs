use vstd::prelude::*;

verus! {

pub const STATE_IDLE: u8 = 0;
pub const STATE_DUAL_STUN: u8 = 1;
pub const STATE_LAN_HAIRPIN: u8 = 2;
pub const STATE_DIRECT_ICE: u8 = 3;
pub const STATE_BIRTHDAY_PUNCH: u8 = 4;
pub const STATE_MESH_TURN: u8 = 5;
pub const STATE_WEBTRANSPORT: u8 = 6;
pub const STATE_CONNECTED_DIRECT: u8 = 7;
pub const STATE_CONNECTED_RELAYED: u8 = 8;
pub const STATE_FAILED: u8 = 9;

pub const MAX_RETRIES: u8 = 4;
pub spec const MAX_FSM_RANK: nat = 116;

pub struct SpecNatFsm {
    pub state: u8,
    pub retries: u8,
}

pub enum SpecNatEvent {
    ProgressSuccess,
    RetryOrEscalate,
}

pub open spec fn is_terminal(state: u8) -> bool {
    state == STATE_CONNECTED_DIRECT
        || state == STATE_CONNECTED_RELAYED
        || state == STATE_FAILED
}

pub open spec fn phase_rank(state: u8) -> nat {
    if state == STATE_IDLE {
        7nat
    } else if state == STATE_DUAL_STUN {
        6nat
    } else if state == STATE_LAN_HAIRPIN {
        5nat
    } else if state == STATE_DIRECT_ICE {
        4nat
    } else if state == STATE_BIRTHDAY_PUNCH {
        3nat
    } else if state == STATE_MESH_TURN {
        2nat
    } else if state == STATE_WEBTRANSPORT {
        1nat
    } else {
        0nat
    }
}

pub open spec fn fsm_valid(s: SpecNatFsm) -> bool {
    s.state <= STATE_FAILED
        && s.retries <= MAX_RETRIES
        && (is_terminal(s.state) ==> s.retries == 0)
}

pub open spec fn fsm_rank(s: SpecNatFsm) -> nat {
    phase_rank(s.state) * 16nat + (s.retries as nat)
}

pub open spec fn fsm_step(s: SpecNatFsm, ev: SpecNatEvent) -> SpecNatFsm {
    if is_terminal(s.state) {
        s
    } else {
        match ev {
            SpecNatEvent::ProgressSuccess => {
                if s.state == STATE_IDLE {
                    SpecNatFsm { state: STATE_DUAL_STUN, retries: 3u8 }
                } else if s.state == STATE_DUAL_STUN {
                    SpecNatFsm { state: STATE_LAN_HAIRPIN, retries: 1u8 }
                } else if s.state == STATE_LAN_HAIRPIN
                    || s.state == STATE_DIRECT_ICE
                    || s.state == STATE_BIRTHDAY_PUNCH
                {
                    SpecNatFsm { state: STATE_CONNECTED_DIRECT, retries: 0u8 }
                } else {
                    SpecNatFsm { state: STATE_CONNECTED_RELAYED, retries: 0u8 }
                }
            }
            SpecNatEvent::RetryOrEscalate => {
                if s.retries > 0u8 {
                    SpecNatFsm { state: s.state, retries: (s.retries - 1) as u8 }
                } else if s.state == STATE_IDLE {
                    SpecNatFsm { state: STATE_DUAL_STUN, retries: 3u8 }
                } else if s.state == STATE_DUAL_STUN {
                    SpecNatFsm { state: STATE_WEBTRANSPORT, retries: 0u8 }
                } else if s.state == STATE_LAN_HAIRPIN {
                    SpecNatFsm { state: STATE_DIRECT_ICE, retries: 4u8 }
                } else if s.state == STATE_DIRECT_ICE {
                    SpecNatFsm { state: STATE_BIRTHDAY_PUNCH, retries: 4u8 }
                } else if s.state == STATE_BIRTHDAY_PUNCH {
                    SpecNatFsm { state: STATE_MESH_TURN, retries: 2u8 }
                } else if s.state == STATE_MESH_TURN {
                    SpecNatFsm { state: STATE_WEBTRANSPORT, retries: 0u8 }
                } else {
                    SpecNatFsm { state: STATE_FAILED, retries: 0u8 }
                }
            }
        }
    }
}

pub open spec fn run_fsm_trace(init: SpecNatFsm, trace: Seq<SpecNatEvent>) -> SpecNatFsm
    decreases trace.len()
{
    if trace.len() == 0 {
        init
    } else {
        fsm_step(run_fsm_trace(init, trace.drop_last()), trace.last())
    }
}

pub proof fn lemma_non_terminal_strictly_decreases_rank(s: SpecNatFsm, ev: SpecNatEvent)
    requires
        fsm_valid(s),
    ensures
        fsm_valid(fsm_step(s, ev)),
        !is_terminal(s.state) ==> fsm_rank(fsm_step(s, ev)) < fsm_rank(s),
        is_terminal(s.state) ==> fsm_step(s, ev) == s,
        fsm_rank(fsm_step(s, ev)) <= fsm_rank(s),
{
}

pub proof fn lemma_rank_zero_implies_terminal(s: SpecNatFsm)
    requires
        fsm_valid(s),
        fsm_rank(s) == 0nat,
    ensures
        is_terminal(s.state),
{
}

pub proof fn lemma_trace_monotone_and_bounded_termination(
    init: SpecNatFsm,
    trace: Seq<SpecNatEvent>,
)
    requires
        fsm_valid(init),
    ensures
        fsm_valid(run_fsm_trace(init, trace)),
        is_terminal(run_fsm_trace(init, trace).state)
            || fsm_rank(run_fsm_trace(init, trace)) + trace.len() <= fsm_rank(init),
    decreases trace.len()
{
    if trace.len() > 0 {
        lemma_trace_monotone_and_bounded_termination(init, trace.drop_last());
        let prev = run_fsm_trace(init, trace.drop_last());
        let next = fsm_step(prev, trace.last());
        lemma_non_terminal_strictly_decreases_rank(prev, trace.last());
        if !is_terminal(next.state) {
            assert(!is_terminal(prev.state));
            assert(fsm_rank(next) < fsm_rank(prev));
        }
    }
}

pub proof fn lemma_guaranteed_termination_within_116_steps(
    init: SpecNatFsm,
    trace: Seq<SpecNatEvent>,
)
    requires
        fsm_valid(init),
        trace.len() >= MAX_FSM_RANK,
    ensures
        is_terminal(run_fsm_trace(init, trace).state),
{
    lemma_trace_monotone_and_bounded_termination(init, trace);
    assert(fsm_rank(init) <= MAX_FSM_RANK);
    let final_s = run_fsm_trace(init, trace);
    if !is_terminal(final_s.state) {
        assert(fsm_rank(final_s) >= 1nat);
        assert(fsm_rank(final_s) + trace.len() <= MAX_FSM_RANK);
        assert(false);
    }
}

pub fn exec_nat_fsm_step(state: u8, retries: u8, success_signal: bool) -> (res: (u8, u8))
    requires
        fsm_valid(SpecNatFsm { state, retries }),
    ensures
        ({
            let ev = if success_signal {
                SpecNatEvent::ProgressSuccess
            } else {
                SpecNatEvent::RetryOrEscalate
            };
            let spec_next = fsm_step(SpecNatFsm { state, retries }, ev);
            res.0 == spec_next.state
                && res.1 == spec_next.retries
                && fsm_valid(spec_next)
                && (!is_terminal(state) ==> fsm_rank(spec_next) < fsm_rank(SpecNatFsm { state, retries }))
        }),
{
    if state == STATE_CONNECTED_DIRECT
        || state == STATE_CONNECTED_RELAYED
        || state == STATE_FAILED
    {
        return (state, retries);
    }
    if success_signal {
        if state == STATE_IDLE {
            (STATE_DUAL_STUN, 3u8)
        } else if state == STATE_DUAL_STUN {
            (STATE_LAN_HAIRPIN, 1u8)
        } else if state == STATE_LAN_HAIRPIN
            || state == STATE_DIRECT_ICE
            || state == STATE_BIRTHDAY_PUNCH
        {
            (STATE_CONNECTED_DIRECT, 0u8)
        } else {
            (STATE_CONNECTED_RELAYED, 0u8)
        }
    } else if retries > 0u8 {
        (state, retries - 1u8)
    } else if state == STATE_IDLE {
        (STATE_DUAL_STUN, 3u8)
    } else if state == STATE_DUAL_STUN {
        (STATE_WEBTRANSPORT, 0u8)
    } else if state == STATE_LAN_HAIRPIN {
        (STATE_DIRECT_ICE, 4u8)
    } else if state == STATE_DIRECT_ICE {
        (STATE_BIRTHDAY_PUNCH, 4u8)
    } else if state == STATE_BIRTHDAY_PUNCH {
        (STATE_MESH_TURN, 2u8)
    } else if state == STATE_MESH_TURN {
        (STATE_WEBTRANSPORT, 0u8)
    } else {
        (STATE_FAILED, 0u8)
    }
}

}
use crate::coupled_multipath_olia::{
    CoupledOliaController, DCSCTP_HARD_CAP_BYTES, MAX_CWND_BYTES, MIN_CWND_BYTES,
    MSS_PAYLOAD_BYTES,
};

#[kani::proof]
fn proof_dcsctp_send_ceiling_never_exceeds_64kib_or_half_bdp() {
    let ctrl = CoupledOliaController::new_dual_path(40_000, 30_000);
    let bdp: u32 = kani::any();
    let ceiling = ctrl.legs[0].dcsctp_send_ceiling(bdp);
    assert!(ceiling <= DCSCTP_HARD_CAP_BYTES);
    assert!(ceiling <= bdp / 2);
}

#[kani::proof]
fn proof_coupled_olia_ack_and_loss_preserve_cwnd_bounds() {
    let rtt0: u32 = kani::any();
    let rtt1: u32 = kani::any();
    let owd0: u32 = kani::any();
    if !(rtt0 >= 1_000 && rtt0 <= 500_000) { return; }
    if !(rtt1 >= 1_000 && rtt1 <= 500_000) { return; }
    if !(owd0 <= 500_000) { return; }
    let mut ctrl = CoupledOliaController::new_dual_path(rtt0, rtt1);
    ctrl.on_ack(0, MSS_PAYLOAD_BYTES, owd0, rtt0);
    assert!(ctrl.legs[0].cwnd_bytes >= MIN_CWND_BYTES);
    assert!(ctrl.legs[0].cwnd_bytes <= MAX_CWND_BYTES);
    ctrl.on_loss(0);
    assert!(ctrl.legs[0].cwnd_bytes >= MIN_CWND_BYTES);
    assert!(ctrl.legs[0].cwnd_bytes <= MAX_CWND_BYTES);
}
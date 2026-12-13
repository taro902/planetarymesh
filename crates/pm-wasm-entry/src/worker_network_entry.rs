use pm_abi::{WIRE_MAX_PACKET_BYTES, WireHeader256};
use pm_fec_transport::{
    DcsctpBackpressureDecision, DcsctpBufferedAmountCoupler, LedbatBbrHybridPacer,
    MultipathEsiStriper, RlsQuartzSkewOwdFilter,
};
use pm_overlay_p2p::{
    NatFsmConfig, NatStateMachine, NodeId256, SKademliaRoutingTable, VivaldiCoord,
    WeibullChurnProber,
};

use crate::SpinLock;

pub struct NetworkWorkerRuntime {
    pub dcsctp: DcsctpBufferedAmountCoupler,
    pub pacer: LedbatBbrHybridPacer,
    pub rls_filter: RlsQuartzSkewOwdFilter,
    pub striper: MultipathEsiStriper,
    pub nat_fsm: NatStateMachine,
    pub vivaldi: VivaldiCoord,
    pub dht: SKademliaRoutingTable,
    pub weibull: WeibullChurnProber,
}

impl NetworkWorkerRuntime {
    #[must_use]
    pub const fn new_default() -> Self {
        Self {
            dcsctp: DcsctpBufferedAmountCoupler::new(),
            pacer: LedbatBbrHybridPacer::new(5_000_000, 30_000),
            rls_filter: RlsQuartzSkewOwdFilter::new(),
            striper: MultipathEsiStriper::new(0),
            nat_fsm: NatStateMachine::new(NatFsmConfig::DEFAULT),
            vivaldi: VivaldiCoord::origin(),
            dht: SKademliaRoutingTable::new(NodeId256::ZERO),
            weibull: WeibullChurnProber::DEFAULT,
        }
    }

    #[must_use]
    pub fn evaluate_dcsctp_send(
        &mut self,
        buffered_bytes: usize,
        bdp_bytes: usize,
        packet_bytes: usize,
    ) -> bool {
        if bdp_bytes > 0 {
            self.dcsctp.update_bdp_bytes(bdp_bytes);
        }
        matches!(
            self.dcsctp.evaluate_send(buffered_bytes, packet_bytes),
            DcsctpBackpressureDecision::SendNow { .. }
        )
    }
}

static NET_RT: SpinLock<NetworkWorkerRuntime> = SpinLock::new(NetworkWorkerRuntime::new_default());

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_net_decode_wire_header(
    pkt_ptr: *const u8,
    pkt_len: usize,
    out_meta_u32x4: *mut u32,
) -> u32 {
    if pkt_ptr.is_null() || out_meta_u32x4.is_null() || pkt_len > WIRE_MAX_PACKET_BYTES {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(pkt_ptr, pkt_len) };
    let Ok(hdr) = WireHeader256::decode_from_slice(slice) else {
        return 0;
    };
    let out = unsafe { core::slice::from_raw_parts_mut(out_meta_u32x4, 4) };
    out[0] = hdr.kind.as_u8() as u32;
    out[1] = hdr.payload_len as u32;
    out[2] = hdr.epoch as u32;
    out[3] = hdr.qos.as_u8() as u32;
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_net_dcsctp_can_send(
    buffered_bytes: usize,
    bdp_bytes: usize,
    packet_bytes: usize,
) -> u32 {
    let mut rt = NET_RT.lock();
    if rt.evaluate_dcsctp_send(buffered_bytes, bdp_bytes, packet_bytes) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_net_rls_observe_owd(
    now_us: u64,
    raw_owd_us: i64,
    out_queue_delay_us: *mut i64,
) -> i32 {
    let mut rt = NET_RT.lock();
    let res = rt.rls_filter.observe(now_us, raw_owd_us);
    if !out_queue_delay_us.is_null() {
        unsafe {
            *out_queue_delay_us = res.queuing_delay_us;
        }
    }
    (res.estimated_skew_ppm * 1_000.0) as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_net_weibull_probe_secs(session_age_secs: u64) -> u32 {
    let rt = NET_RT.lock();
    rt.weibull.evaluate_session_age(session_age_secs).next_probe_interval_secs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_entry_gates_dcsctp_and_probes_weibull() {
        let mut rt = NetworkWorkerRuntime::new_default();
        assert!(rt.evaluate_dcsctp_send(10_000, 100_000, 1_152));
        assert!(!rt.evaluate_dcsctp_send(55_000, 100_000, 1_152));
        let fresh = rt.weibull.evaluate_session_age(10);
        let old = rt.weibull.evaluate_session_age(3_600);
        assert!(fresh.next_probe_interval_secs <= old.next_probe_interval_secs);
    }
}
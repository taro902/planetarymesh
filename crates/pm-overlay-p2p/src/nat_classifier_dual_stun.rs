#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NatBehaviorClass {
    OpenInternet = 0,
    FullCone = 1,
    RestrictedCone = 2,
    PortRestrictedCone = 3,
    SymmetricPredictable = 4,
    SymmetricRandom = 5,
    FirewalledUdpBlocked = 6,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TraversalStrategy {
    DirectConnect = 0,
    StandardIceHolePunch = 1,
    BirthdayPortPrediction = 2,
    MeshTurnRelay = 3,
    WebTransportHttpFallback = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualStunProbeResult {
    pub stun1_responded: bool,
    pub stun2_responded: bool,
    pub local_ip_v4: u32,
    pub local_port: u16,
    pub mapped1_ip_v4: u32,
    pub mapped1_port: u16,
    pub mapped2_ip_v4: u32,
    pub mapped2_port: u16,
    pub mapped3_port: Option<u16>,
    pub accepted_unsolicited_ip_port: bool,
    pub accepted_same_ip_diff_port: bool,
}

#[must_use]
pub const fn classify_nat_dual_stun(probe: DualStunProbeResult) -> NatBehaviorClass {
    if !probe.stun1_responded && !probe.stun2_responded {
        return NatBehaviorClass::FirewalledUdpBlocked;
    }
    if !probe.stun1_responded || !probe.stun2_responded {
        return NatBehaviorClass::PortRestrictedCone;
    }

    if probe.local_ip_v4 == probe.mapped1_ip_v4
        && probe.local_port == probe.mapped1_port
        && probe.mapped1_ip_v4 == probe.mapped2_ip_v4
        && probe.mapped1_port == probe.mapped2_port
    {
        return NatBehaviorClass::OpenInternet;
    }

    if probe.mapped1_ip_v4 == probe.mapped2_ip_v4 && probe.mapped1_port == probe.mapped2_port {
        if probe.accepted_unsolicited_ip_port {
            return NatBehaviorClass::FullCone;
        }
        if probe.accepted_same_ip_diff_port {
            return NatBehaviorClass::RestrictedCone;
        }
        return NatBehaviorClass::PortRestrictedCone;
    }

    let delta1 = probe.mapped2_port.wrapping_sub(probe.mapped1_port) as i16;
    let abs_d1 = delta1.saturating_abs();
    if abs_d1 >= 1 && abs_d1 <= 32 {
        if let Some(p3) = probe.mapped3_port {
            let delta2 = p3.wrapping_sub(probe.mapped2_port) as i16;
            if delta2 == delta1 {
                return NatBehaviorClass::SymmetricPredictable;
            }
            return NatBehaviorClass::SymmetricRandom;
        }
        return NatBehaviorClass::SymmetricPredictable;
    }
    NatBehaviorClass::SymmetricRandom
}

#[must_use]
pub const fn recommended_strategy(
    local: NatBehaviorClass,
    remote: NatBehaviorClass,
) -> TraversalStrategy {
    if matches!(local, NatBehaviorClass::FirewalledUdpBlocked)
        || matches!(remote, NatBehaviorClass::FirewalledUdpBlocked)
    {
        return TraversalStrategy::WebTransportHttpFallback;
    }
    if matches!(local, NatBehaviorClass::OpenInternet | NatBehaviorClass::FullCone)
        || matches!(remote, NatBehaviorClass::OpenInternet | NatBehaviorClass::FullCone)
    {
        return TraversalStrategy::DirectConnect;
    }
    if matches!(local, NatBehaviorClass::SymmetricRandom)
        && matches!(
            remote,
            NatBehaviorClass::SymmetricRandom
                | NatBehaviorClass::SymmetricPredictable
                | NatBehaviorClass::PortRestrictedCone
        )
    {
        return TraversalStrategy::MeshTurnRelay;
    }
    if matches!(remote, NatBehaviorClass::SymmetricRandom)
        && matches!(
            local,
            NatBehaviorClass::SymmetricPredictable | NatBehaviorClass::PortRestrictedCone
        )
    {
        return TraversalStrategy::MeshTurnRelay;
    }
    if matches!(local, NatBehaviorClass::SymmetricPredictable)
        || matches!(remote, NatBehaviorClass::SymmetricPredictable)
    {
        return TraversalStrategy::BirthdayPortPrediction;
    }
    TraversalStrategy::StandardIceHolePunch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_stun_classifies_all_nat_archetypes() {
        let sym_pred = DualStunProbeResult {
            stun1_responded: true,
            stun2_responded: true,
            local_ip_v4: 0xC0A8_0105,
            local_port: 50000,
            mapped1_ip_v4: 0xCB00_7101,
            mapped1_port: 40000,
            mapped2_ip_v4: 0xCB00_7101,
            mapped2_port: 40002,
            mapped3_port: Some(40004),
            accepted_unsolicited_ip_port: false,
            accepted_same_ip_diff_port: false,
        };
        assert_eq!(
            classify_nat_dual_stun(sym_pred),
            NatBehaviorClass::SymmetricPredictable
        );
        assert_eq!(
            recommended_strategy(
                NatBehaviorClass::SymmetricRandom,
                NatBehaviorClass::PortRestrictedCone,
            ),
            TraversalStrategy::MeshTurnRelay
        );
        assert_eq!(
            recommended_strategy(
                NatBehaviorClass::FirewalledUdpBlocked,
                NatBehaviorClass::OpenInternet,
            ),
            TraversalStrategy::WebTransportHttpFallback
        );
    }
}
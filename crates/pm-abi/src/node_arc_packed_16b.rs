use core::mem::{align_of, offset_of, size_of};

pub const PACKED_NODE_BYTES: usize = 16;
pub const PACKED_ARC_BYTES: usize = 16;

pub const CANONICAL_NAN_F32_BITS: u32 = 0x7FC0_0000;
pub const CANONICAL_NAN_F16_BITS: u16 = 0x7E00;

pub const NODE_TIER_SHIFT: u32 = 0;
pub const NODE_TIER_MASK: u32 = 0x0000_0007;
pub const NODE_REPUTATION_SHIFT: u32 = 3;
pub const NODE_REPUTATION_MASK: u32 = 0x0000_00FF;
pub const NODE_COHORT_SHIFT: u32 = 11;
pub const NODE_COHORT_MASK: u32 = 0x0000_001F;
pub const NODE_NAT_STATE_SHIFT: u32 = 16;
pub const NODE_NAT_STATE_MASK: u32 = 0x0000_000F;
pub const NODE_THERMAL_SHIFT: u32 = 20;
pub const NODE_THERMAL_MASK: u32 = 0x0000_0003;
pub const NODE_ASN_CLUSTER_SHIFT: u32 = 22;
pub const NODE_ASN_CLUSTER_MASK: u32 = 0x0000_03FF;

pub const ARC_KIND_SHIFT: u32 = 0;
pub const ARC_KIND_MASK: u32 = 0x0000_000F;
pub const ARC_QOS_SHIFT: u32 = 4;
pub const ARC_QOS_MASK: u32 = 0x0000_0003;
pub const ARC_HEALTH_SHIFT: u32 = 6;
pub const ARC_HEALTH_MASK: u32 = 0x0000_0003;
pub const ARC_LOSS_SHIFT: u32 = 8;
pub const ARC_LOSS_MASK: u32 = 0x0000_00FF;
pub const ARC_HEIGHT_SHIFT: u32 = 16;
pub const ARC_HEIGHT_MASK: u32 = 0x0000_00FF;
pub const ARC_OPACITY_SHIFT: u32 = 24;
pub const ARC_OPACITY_MASK: u32 = 0x0000_00FF;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeStatusFields {
    pub tier_code: u8,
    pub reputation_q8: u8,
    pub cohort_id: u8,
    pub nat_state_code: u8,
    pub thermal_zone: u8,
    pub asn_cluster_id: u16,
}

impl NodeStatusFields {
    #[must_use]
    pub const fn try_pack(self) -> Option<u32> {
        if (self.tier_code as u32) > NODE_TIER_MASK {
            return None;
        }
        if (self.cohort_id as u32) > NODE_COHORT_MASK {
            return None;
        }
        if (self.nat_state_code as u32) > NODE_NAT_STATE_MASK {
            return None;
        }
        if (self.thermal_zone as u32) > NODE_THERMAL_MASK {
            return None;
        }
        if (self.asn_cluster_id as u32) > NODE_ASN_CLUSTER_MASK {
            return None;
        }
        Some(
            ((self.tier_code as u32) << NODE_TIER_SHIFT)
                | ((self.reputation_q8 as u32) << NODE_REPUTATION_SHIFT)
                | ((self.cohort_id as u32) << NODE_COHORT_SHIFT)
                | ((self.nat_state_code as u32) << NODE_NAT_STATE_SHIFT)
                | ((self.thermal_zone as u32) << NODE_THERMAL_SHIFT)
                | ((self.asn_cluster_id as u32) << NODE_ASN_CLUSTER_SHIFT),
        )
    }

    #[must_use]
    pub const fn unpack(status_bits: u32) -> Self {
        Self {
            tier_code: ((status_bits >> NODE_TIER_SHIFT) & NODE_TIER_MASK) as u8,
            reputation_q8: ((status_bits >> NODE_REPUTATION_SHIFT) & NODE_REPUTATION_MASK) as u8,
            cohort_id: ((status_bits >> NODE_COHORT_SHIFT) & NODE_COHORT_MASK) as u8,
            nat_state_code: ((status_bits >> NODE_NAT_STATE_SHIFT) & NODE_NAT_STATE_MASK) as u8,
            thermal_zone: ((status_bits >> NODE_THERMAL_SHIFT) & NODE_THERMAL_MASK) as u8,
            asn_cluster_id: ((status_bits >> NODE_ASN_CLUSTER_SHIFT) & NODE_ASN_CLUSTER_MASK)
                as u16,
        }
    }
}

#[repr(C, align(16))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PackedNodeRecord {
    pub oct_uv: u32,
    pub status_bits: u32,
    pub load_pulse_fp16: u32,
    pub spatial_cell: u32,
}

impl PackedNodeRecord {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            oct_uv: 0,
            status_bits: 0,
            load_pulse_fp16: 0,
            spatial_cell: 0,
        }
    }

    #[must_use]
    pub const fn try_new(
        oct_u: u16,
        oct_v: u16,
        status: NodeStatusFields,
        load_f16_bits: u16,
        pulse_f16_bits: u16,
        spatial_cell: u32,
    ) -> Option<Self> {
        let Some(status_bits) = status.try_pack() else {
            return None;
        };
        Some(Self {
            oct_uv: pack_oct_uv(oct_u, oct_v),
            status_bits,
            load_pulse_fp16: pack_f16_pair(load_f16_bits, pulse_f16_bits),
            spatial_cell,
        })
    }

    #[must_use]
    pub const fn oct_uv_pair(self) -> (u16, u16) {
        unpack_oct_uv(self.oct_uv)
    }

    #[must_use]
    pub const fn status(self) -> NodeStatusFields {
        NodeStatusFields::unpack(self.status_bits)
    }

    #[must_use]
    pub const fn load_pulse_bits(self) -> (u16, u16) {
        unpack_f16_pair(self.load_pulse_fp16)
    }

    #[must_use]
    pub const fn load_pulse_f32(self) -> (f32, f32) {
        let (load_bits, pulse_bits) = self.load_pulse_bits();
        (f16_bits_to_f32(load_bits), f16_bits_to_f32(pulse_bits))
    }

    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; PACKED_NODE_BYTES] {
        let a = self.oct_uv.to_le_bytes();
        let b = self.status_bits.to_le_bytes();
        let c = self.load_pulse_fp16.to_le_bytes();
        let d = self.spatial_cell.to_le_bytes();
        [
            a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], d[0], d[1],
            d[2], d[3],
        ]
    }

    #[must_use]
    pub const fn from_le_bytes(bytes: &[u8; PACKED_NODE_BYTES]) -> Self {
        Self {
            oct_uv: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            status_bits: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            load_pulse_fp16: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            spatial_cell: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArcStyleFields {
    pub arc_kind: u8,
    pub qos_class: u8,
    pub health_state: u8,
    pub loss_rate_q8: u8,
    pub height_curve_q8: u8,
    pub opacity_q8: u8,
}

impl ArcStyleFields {
    #[must_use]
    pub const fn try_pack(self) -> Option<u32> {
        if (self.arc_kind as u32) > ARC_KIND_MASK {
            return None;
        }
        if (self.qos_class as u32) > ARC_QOS_MASK {
            return None;
        }
        if (self.health_state as u32) > ARC_HEALTH_MASK {
            return None;
        }
        Some(
            ((self.arc_kind as u32) << ARC_KIND_SHIFT)
                | ((self.qos_class as u32) << ARC_QOS_SHIFT)
                | ((self.health_state as u32) << ARC_HEALTH_SHIFT)
                | ((self.loss_rate_q8 as u32) << ARC_LOSS_SHIFT)
                | ((self.height_curve_q8 as u32) << ARC_HEIGHT_SHIFT)
                | ((self.opacity_q8 as u32) << ARC_OPACITY_SHIFT),
        )
    }

    #[must_use]
    pub const fn unpack(style_bits: u32) -> Self {
        Self {
            arc_kind: ((style_bits >> ARC_KIND_SHIFT) & ARC_KIND_MASK) as u8,
            qos_class: ((style_bits >> ARC_QOS_SHIFT) & ARC_QOS_MASK) as u8,
            health_state: ((style_bits >> ARC_HEALTH_SHIFT) & ARC_HEALTH_MASK) as u8,
            loss_rate_q8: ((style_bits >> ARC_LOSS_SHIFT) & ARC_LOSS_MASK) as u8,
            height_curve_q8: ((style_bits >> ARC_HEIGHT_SHIFT) & ARC_HEIGHT_MASK) as u8,
            opacity_q8: ((style_bits >> ARC_OPACITY_SHIFT) & ARC_OPACITY_MASK) as u8,
        }
    }
}

#[repr(C, align(16))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PackedArcRecord {
    pub endpoints: u32,
    pub metrics_packed: u32,
    pub style_bits: u32,
    pub phase_epoch: u32,
}

impl PackedArcRecord {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            endpoints: 0,
            metrics_packed: 0,
            style_bits: 0,
            phase_epoch: 0,
        }
    }

    #[must_use]
    pub const fn try_new(
        src_node_idx: u16,
        dst_node_idx: u16,
        bandwidth_q16: u16,
        rtt_q16: u16,
        style: ArcStyleFields,
        phase_q16: u16,
        epoch_lo16: u16,
    ) -> Option<Self> {
        let Some(style_bits) = style.try_pack() else {
            return None;
        };
        Some(Self {
            endpoints: (src_node_idx as u32) | ((dst_node_idx as u32) << 16),
            metrics_packed: (bandwidth_q16 as u32) | ((rtt_q16 as u32) << 16),
            style_bits,
            phase_epoch: (phase_q16 as u32) | ((epoch_lo16 as u32) << 16),
        })
    }

    #[must_use]
    pub const fn endpoint_indices(self) -> (u16, u16) {
        (self.endpoints as u16, (self.endpoints >> 16) as u16)
    }

    #[must_use]
    pub const fn metrics_pair(self) -> (u16, u16) {
        (
            self.metrics_packed as u16,
            (self.metrics_packed >> 16) as u16,
        )
    }

    #[must_use]
    pub const fn style(self) -> ArcStyleFields {
        ArcStyleFields::unpack(self.style_bits)
    }

    #[must_use]
    pub const fn phase_and_epoch(self) -> (u16, u16) {
        (self.phase_epoch as u16, (self.phase_epoch >> 16) as u16)
    }

    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; PACKED_ARC_BYTES] {
        let a = self.endpoints.to_le_bytes();
        let b = self.metrics_packed.to_le_bytes();
        let c = self.style_bits.to_le_bytes();
        let d = self.phase_epoch.to_le_bytes();
        [
            a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], d[0], d[1],
            d[2], d[3],
        ]
    }

    #[must_use]
    pub const fn from_le_bytes(bytes: &[u8; PACKED_ARC_BYTES]) -> Self {
        Self {
            endpoints: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            metrics_packed: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            style_bits: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            phase_epoch: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        }
    }
}

#[must_use]
pub const fn pack_oct_uv(u: u16, v: u16) -> u32 {
    (u as u32) | ((v as u32) << 16)
}

#[must_use]
pub const fn unpack_oct_uv(oct_uv: u32) -> (u16, u16) {
    (oct_uv as u16, (oct_uv >> 16) as u16)
}

#[must_use]
pub const fn pack_f16_pair(lo_bits: u16, hi_bits: u16) -> u32 {
    (lo_bits as u32) | ((hi_bits as u32) << 16)
}

#[must_use]
pub const fn unpack_f16_pair(packed: u32) -> (u16, u16) {
    (packed as u16, (packed >> 16) as u16)
}

#[must_use]
pub const fn f32_to_f16_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mant = bits & 0x007F_FFFF;

    if exp == 0xFF {
        if mant == 0 {
            return sign | 0x7C00;
        }
        return CANONICAL_NAN_F16_BITS;
    }

    let unbiased = exp - 127;
    if unbiased > 15 {
        return sign | 0x7C00;
    }

    if unbiased < -14 {
        if unbiased < -25 {
            return sign;
        }
        let shift = (-14 - unbiased) as u32;
        let full_mant = 0x0080_0000u32 | mant;
        let rshift = 13 + shift;
        let mut truncated = full_mant >> rshift;
        let halfway = 1u32 << (rshift - 1);
        let rem_mask = (1u32 << rshift) - 1;
        let rem = full_mant & rem_mask;
        if rem > halfway || (rem == halfway && (truncated & 1) != 0) {
            truncated += 1;
        }
        return sign | (truncated as u16);
    }

    let mut f16_exp = (unbiased + 15) as u32;
    let mut truncated = mant >> 13;
    let rem = mant & 0x1FFF;
    if rem > 0x1000 || (rem == 0x1000 && (truncated & 1) != 0) {
        truncated += 1;
        if truncated == 0x0400 {
            truncated = 0;
            f16_exp += 1;
            if f16_exp == 31 {
                return sign | 0x7C00;
            }
        }
    }
    sign | ((f16_exp << 10) as u16) | (truncated as u16)
}

#[must_use]
pub const fn f16_bits_to_f32(half_bits: u16) -> f32 {
    let sign = ((half_bits & 0x8000) as u32) << 16;
    let exp = ((half_bits >> 10) & 0x1F) as u32;
    let mant = (half_bits & 0x03FF) as u32;

    let f32_bits = if exp == 0 {
        if mant == 0 {
            sign
        } else {
            let mut e: i32 = -14;
            let mut m = mant;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03FF;
            sign | (((e + 127) as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        if mant == 0 {
            sign | 0x7F80_0000
        } else {
            CANONICAL_NAN_F32_BITS
        }
    } else {
        sign | ((exp + 112) << 23) | (mant << 13)
    };

    f32::from_bits(f32_bits)
}

const _: () = {
    assert!(size_of::<PackedNodeRecord>() == PACKED_NODE_BYTES);
    assert!(align_of::<PackedNodeRecord>() == PACKED_NODE_BYTES);
    assert!(offset_of!(PackedNodeRecord, oct_uv) == 0);
    assert!(offset_of!(PackedNodeRecord, status_bits) == 4);
    assert!(offset_of!(PackedNodeRecord, load_pulse_fp16) == 8);
    assert!(offset_of!(PackedNodeRecord, spatial_cell) == 12);

    assert!(size_of::<PackedArcRecord>() == PACKED_ARC_BYTES);
    assert!(align_of::<PackedArcRecord>() == PACKED_ARC_BYTES);
    assert!(offset_of!(PackedArcRecord, endpoints) == 0);
    assert!(offset_of!(PackedArcRecord, metrics_packed) == 4);
    assert!(offset_of!(PackedArcRecord, style_bits) == 8);
    assert!(offset_of!(PackedArcRecord, phase_epoch) == 12);

    assert!(
        (NODE_TIER_MASK << NODE_TIER_SHIFT)
            | (NODE_REPUTATION_MASK << NODE_REPUTATION_SHIFT)
            | (NODE_COHORT_MASK << NODE_COHORT_SHIFT)
            | (NODE_NAT_STATE_MASK << NODE_NAT_STATE_SHIFT)
            | (NODE_THERMAL_MASK << NODE_THERMAL_SHIFT)
            | (NODE_ASN_CLUSTER_MASK << NODE_ASN_CLUSTER_SHIFT)
            == u32::MAX
    );

    assert!(
        (ARC_KIND_MASK << ARC_KIND_SHIFT)
            | (ARC_QOS_MASK << ARC_QOS_SHIFT)
            | (ARC_HEALTH_MASK << ARC_HEALTH_SHIFT)
            | (ARC_LOSS_MASK << ARC_LOSS_SHIFT)
            | (ARC_HEIGHT_MASK << ARC_HEIGHT_SHIFT)
            | (ARC_OPACITY_MASK << ARC_OPACITY_SHIFT)
            == u32::MAX
    );
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_and_arc_bitfield_roundtrips() {
        let status = NodeStatusFields {
            tier_code: 5,
            reputation_q8: 180,
            cohort_id: 23,
            nat_state_code: 9,
            thermal_zone: 2,
            asn_cluster_id: 777,
        };
        let Some(node) = PackedNodeRecord::try_new(
            0x1234,
            0xABCD,
            status,
            f32_to_f16_bits(0.75),
            f32_to_f16_bits(1.5),
            0xDEAD_BEEF,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(node.oct_uv_pair(), (0x1234, 0xABCD));
        assert_eq!(node.status(), status);
        assert_eq!(node.load_pulse_f32(), (0.75, 1.5));
        assert_eq!(PackedNodeRecord::from_le_bytes(&node.to_le_bytes()), node);

        let style = ArcStyleFields {
            arc_kind: 11,
            qos_class: 3,
            health_state: 1,
            loss_rate_q8: 12,
            height_curve_q8: 200,
            opacity_q8: 240,
        };
        let Some(arc) = PackedArcRecord::try_new(100, 65_000, 4_096, 85, style, 32_768, 42) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(arc.endpoint_indices(), (100, 65_000));
        assert_eq!(arc.metrics_pair(), (4_096, 85));
        assert_eq!(arc.style(), style);
        assert_eq!(arc.phase_and_epoch(), (32_768, 42));
        assert_eq!(PackedArcRecord::from_le_bytes(&arc.to_le_bytes()), arc);
    }

    #[test]
    fn f16_special_values_and_rounding() {
        assert_eq!(f32_to_f16_bits(0.0), 0x0000);
        assert_eq!(f32_to_f16_bits(-0.0), 0x8000);
        assert_eq!(f32_to_f16_bits(1.0), 0x3C00);
        assert_eq!(f32_to_f16_bits(-2.0), 0xC000);
        assert_eq!(f32_to_f16_bits(65_504.0), 0x7BFF);
        assert_eq!(f32_to_f16_bits(65_536.0), 0x7C00);
        assert_eq!(f32_to_f16_bits(f32::INFINITY), 0x7C00);
        assert_eq!(f32_to_f16_bits(f32::NEG_INFINITY), 0xFC00);
        assert_eq!(f32_to_f16_bits(f32::NAN), CANONICAL_NAN_F16_BITS);
        assert_eq!(f16_bits_to_f32(CANONICAL_NAN_F16_BITS).to_bits(), CANONICAL_NAN_F32_BITS);
        assert_eq!(f16_bits_to_f32(0x0001).to_bits(), 0x3380_0000);
        assert_eq!(f32_to_f16_bits(f16_bits_to_f32(0x0001)), 0x0001);
    }
}

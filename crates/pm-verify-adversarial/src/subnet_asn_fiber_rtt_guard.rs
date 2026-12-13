use pm_overlay_p2p::vivaldi_r4_height_coords::det_sqrt_f32;

pub const EARTH_RADIUS_KM: f32 = 6_371.0;
pub const FIBER_EFFECTIVE_SPEED_KM_PER_MS: f32 = 204.2;
pub const FIBER_RTT_DIVISOR_KM_PER_MS: f32 = 105.0;
pub const SUBNET_LEDGER_MAX_PEERS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GeoGuardError {
    SubnetCapExceeded { subnet24: u32 },
    AsnCapExceeded { asn: u32 },
    LedgerFull,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiberRttCheck {
    pub distance_km: f32,
    pub min_physical_rtt_ms: f32,
    pub measured_rtt_ms: f32,
    pub physically_plausible: bool,
}

#[must_use]
pub fn decode_octahedral_unit_vec(u16_val: u16, v16_val: u16) -> [f32; 3] {
    let u = ((u16_val as f32) / 65_535.0) * 2.0 - 1.0;
    let v = ((v16_val as f32) / 65_535.0) * 2.0 - 1.0;
    let abs_u = if u < 0.0 { -u } else { u };
    let abs_v = if v < 0.0 { -v } else { v };
    let z = 1.0 - abs_u - abs_v;
    let (x, y) = if z < 0.0 {
        let ox = (1.0 - abs_v) * if u >= 0.0 { 1.0 } else { -1.0 };
        let oy = (1.0 - abs_u) * if v >= 0.0 { 1.0 } else { -1.0 };
        (ox, oy)
    } else {
        (u, v)
    };
    let norm = det_sqrt_f32(x * x + y * y + z * z).max(1e-6);
    [x / norm, y / norm, z / norm]
}

#[must_use]
pub fn great_circle_distance_km(a_oct_uv: (u16, u16), b_oct_uv: (u16, u16)) -> f32 {
    let va = decode_octahedral_unit_vec(a_oct_uv.0, a_oct_uv.1);
    let vb = decode_octahedral_unit_vec(b_oct_uv.0, b_oct_uv.1);
    let dx = va[0] - vb[0];
    let dy = va[1] - vb[1];
    let dz = va[2] - vb[2];
    let chord = det_sqrt_f32(dx * dx + dy * dy + dz * dz).clamp(0.0, 2.0);
    let half_c = chord * 0.5;
    let half_c2 = half_c * half_c;
    let asin_approx = half_c * (1.0 + half_c2 * (0.166_666_67 + half_c2 * 0.075));
    2.0 * EARTH_RADIUS_KM * asin_approx
}

#[must_use]
pub fn check_fiber_rtt_physical_bound(
    a_oct_uv: (u16, u16),
    b_oct_uv: (u16, u16),
    measured_rtt_ms: f32,
) -> FiberRttCheck {
    let dist_km = great_circle_distance_km(a_oct_uv, b_oct_uv);
    let min_rtt = dist_km / FIBER_RTT_DIVISOR_KM_PER_MS;
    let plausible = measured_rtt_ms + 1.5 >= min_rtt;
    FiberRttCheck {
        distance_km: dist_km,
        min_physical_rtt_ms: min_rtt,
        measured_rtt_ms,
        physically_plausible: plausible,
    }
}

pub struct SubnetDiversityLedger {
    subnets: [u32; SUBNET_LEDGER_MAX_PEERS],
    asns: [u32; SUBNET_LEDGER_MAX_PEERS],
    count: usize,
    max_per_subnet24: usize,
    max_per_asn: usize,
}

impl SubnetDiversityLedger {
    #[must_use]
    pub const fn new(max_per_subnet24: usize, max_per_asn: usize) -> Self {
        Self {
            subnets: [0; SUBNET_LEDGER_MAX_PEERS],
            asns: [0; SUBNET_LEDGER_MAX_PEERS],
            count: 0,
            max_per_subnet24: if max_per_subnet24 == 0 { 1 } else { max_per_subnet24 },
            max_per_asn: if max_per_asn == 0 { 1 } else { max_per_asn },
        }
    }

    #[must_use]
    pub fn admit_peer(&mut self, ipv4_subnet24: u32, asn: u32) -> Result<(), GeoGuardError> {
        if self.count >= SUBNET_LEDGER_MAX_PEERS {
            return Err(GeoGuardError::LedgerFull);
        }
        let mut sub_cnt = 0usize;
        let mut asn_cnt = 0usize;
        let mut i = 0;
        while i < self.count {
            if self.subnets[i] == ipv4_subnet24 {
                sub_cnt += 1;
            }
            if asn != 0 && self.asns[i] == asn {
                asn_cnt += 1;
            }
            i += 1;
        }
        if sub_cnt >= self.max_per_subnet24 {
            return Err(GeoGuardError::SubnetCapExceeded {
                subnet24: ipv4_subnet24,
            });
        }
        if asn != 0 && asn_cnt >= self.max_per_asn {
            return Err(GeoGuardError::AsnCapExceeded { asn });
        }
        self.subnets[self.count] = ipv4_subnet24;
        self.asns[self.count] = asn;
        self.count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fiber_speed_of_light_rejects_impossible_rtt_and_enforces_subnet_cap() {
        let antipode_a = (32_768u16, 32_768u16);
        let antipode_b = (0u16, 0u16);
        let check_fake = check_fiber_rtt_physical_bound(antipode_a, antipode_b, 5.0);
        assert!(!check_fake.physically_plausible);
        assert!(check_fake.min_physical_rtt_ms > 50.0);

        let check_real = check_fiber_rtt_physical_bound(antipode_a, antipode_b, 220.0);
        assert!(check_real.physically_plausible);

        let mut ledger = SubnetDiversityLedger::new(1, 2);
        assert_eq!(ledger.admit_peer(0xCB00_7100, 13335), Ok(()));
        assert_eq!(
            ledger.admit_peer(0xCB00_7100, 15169),
            Err(GeoGuardError::SubnetCapExceeded {
                subnet24: 0xCB00_7100,
            })
        );
    }
}
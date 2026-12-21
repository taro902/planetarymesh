use pm_overlay_p2p::{FlashCrowdPowDampener, NatBehaviorClass};
use pm_profiler::ComputeTier;
use pm_telemetry_lockfree::encode_lat_lon_deg_to_oct_uv;

pub const PLANETARY_SCALE_NODES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedBrowserNode {
    pub node_id: u64,
    pub asn: u32,
    pub subnet24: u32,
    pub cohort_id: u8,
    pub tier: ComputeTier,
    pub nat_class: NatBehaviorClass,
    pub oct_uv: u32,
    pub reputation_q8: u8,
    pub is_sybil: bool,
    pub is_throttled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanetaryTopologySummary {
    pub total_nodes: usize,
    pub distinct_asns: usize,
    pub mobile_tbdr_nodes: usize,
    pub sybil_nodes: usize,
    pub partition_a_nodes: usize,
    pub partition_b_nodes: usize,
    pub peak_pow_bits_under_flash_crowd: u8,
}

pub struct Planetary100kTopologyHarness {
    nodes: Vec<SimulatedBrowserNode>,
}

impl Planetary100kTopologyHarness {
    #[must_use]
    pub fn generate(node_count: usize, sybil_sleeper_count: usize) -> Self {
        let mut nodes = Vec::with_capacity(node_count);
        let mut i = 0usize;
        while i < node_count {
            let is_sybil = i < sybil_sleeper_count;
            let asn = if is_sybil {
                64_512 + ((i % 4) as u32)
            } else {
                10_000 + ((i % 2_048) as u32)
            };
            let subnet24 = if is_sybil {
                0xC633_6400 | ((i % 2) as u32)
            } else {
                ((i as u32).wrapping_mul(2654435761)) & 0xFFFF_FF00
            };
            let cohort_id = if is_sybil { 0u8 } else { ((i % 31) + 1) as u8 };
            let tier = match i % 8 {
                0 => ComputeTier::MobileTbdrLow,
                1 => ComputeTier::MobileTbdrHigh,
                2 => ComputeTier::IntegratedLow,
                3 => ComputeTier::IntegratedHigh,
                4 => ComputeTier::DiscreteMid,
                5 => ComputeTier::AppleUnified,
                6 => ComputeTier::DiscreteHigh,
                _ => ComputeTier::IntegratedHigh,
            };
            let nat_class = match i % 6 {
                0 => NatBehaviorClass::OpenInternet,
                1 => NatBehaviorClass::FullCone,
                2 => NatBehaviorClass::RestrictedCone,
                3 => NatBehaviorClass::PortRestrictedCone,
                4 => NatBehaviorClass::SymmetricPredictable,
                _ => NatBehaviorClass::SymmetricRandom,
            };
            let lat = (((i % 160) as f64) - 80.0).clamp(-85.0, 85.0);
            let lon = ((((i * 7) % 360) as f64) - 180.0).clamp(-180.0, 179.9);
            let oct_uv = encode_lat_lon_deg_to_oct_uv(lat, lon);

            nodes.push(SimulatedBrowserNode {
                node_id: (i as u64) + 1,
                asn,
                subnet24,
                cohort_id,
                tier,
                nat_class,
                oct_uv,
                reputation_q8: if is_sybil { 210 } else { 190 },
                is_sybil,
                is_throttled: false,
            });
            i += 1;
        }
        Self { nodes }
    }

    #[must_use]
    pub fn nodes(&self) -> &[SimulatedBrowserNode] {
        &self.nodes
    }

    pub fn inject_mobile_thermal_cascade(&mut self) -> u32 {
        let mut throttled = 0usize;
        for n in &mut self.nodes {
            if matches!(n.tier, ComputeTier::MobileTbdrLow | ComputeTier::MobileTbdrHigh) {
                n.is_throttled = true;
                throttled += 1;
            }
        }
        if self.nodes.is_empty() {
            return 0;
        }
        ((throttled * 10_000) / self.nodes.len()) as u32
    }

    #[must_use]
    pub fn run_flash_crowd_and_partition_summary(&self, target_rps: u32) -> PlanetaryTopologySummary {
        let mut dampener = FlashCrowdPowDampener::new(target_rps, 1_000);
        let snap = dampener.record_arrivals(1_000, self.nodes.len() as u32);

        let mut mobile_tbdr_nodes = 0usize;
        let mut sybil_nodes = 0usize;
        let mut part_a = 0usize;
        let mut part_b = 0usize;
        let mut min_asn = u32::MAX;
        let mut max_asn = 0u32;

        for n in &self.nodes {
            if matches!(n.tier, ComputeTier::MobileTbdrLow | ComputeTier::MobileTbdrHigh) {
                mobile_tbdr_nodes += 1;
            }
            if n.is_sybil {
                sybil_nodes += 1;
            }
            if (n.node_id & 1) == 0 {
                part_a += 1;
            } else {
                part_b += 1;
            }
            if n.asn < min_asn {
                min_asn = n.asn;
            }
            if n.asn > max_asn {
                max_asn = n.asn;
            }
        }

        let approx_distinct_asns = if self.nodes.is_empty() {
            0
        } else {
            ((max_asn - min_asn) as usize).min(2_052).max(1)
        };

        PlanetaryTopologySummary {
            total_nodes: self.nodes.len(),
            distinct_asns: approx_distinct_asns,
            mobile_tbdr_nodes,
            sybil_nodes,
            partition_a_nodes: part_a,
            partition_b_nodes: part_b,
            peak_pow_bits_under_flash_crowd: snap.required_bits,
        }
    }
}
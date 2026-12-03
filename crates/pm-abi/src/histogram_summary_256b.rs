use core::mem::{align_of, offset_of, size_of};

pub const HISTOGRAM_SUMMARY_BYTES: usize = 256;
pub const HISTOGRAM_LATENCY_BIN_COUNT: usize = 52;
pub const GPU_FRAME_BUDGET_US: u32 = 300;
pub const RESOLUTION_SCALE_ONE_Q12: u16 = 4_096;

#[repr(C, align(256))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HistogramSummary256 {
    pub frame_seq: u32,
    pub epoch_seq: u32,
    pub total_nodes: u32,
    pub visible_nodes: u32,
    pub total_arcs: u32,
    pub visible_arcs: u32,
    pub gpu_pass_total_us: u32,
    pub pass1_cull_us: u32,
    pub pass2_globe_us: u32,
    pub pass3_nodes_us: u32,
    pub pass4_arcs_hud_us: u32,
    pub active_lod_level: u8,
    pub defcon_level: u8,
    pub resolution_scale_q12: u16,
    pub latency_bins: [u32; HISTOGRAM_LATENCY_BIN_COUNT],
}

impl HistogramSummary256 {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            frame_seq: 0,
            epoch_seq: 0,
            total_nodes: 0,
            visible_nodes: 0,
            total_arcs: 0,
            visible_arcs: 0,
            gpu_pass_total_us: 0,
            pass1_cull_us: 0,
            pass2_globe_us: 0,
            pass3_nodes_us: 0,
            pass4_arcs_hud_us: 0,
            active_lod_level: 0,
            defcon_level: 0,
            resolution_scale_q12: RESOLUTION_SCALE_ONE_Q12,
            latency_bins: [0; HISTOGRAM_LATENCY_BIN_COUNT],
        }
    }

    #[must_use]
    pub const fn exceeds_gpu_budget(&self) -> bool {
        self.gpu_pass_total_us > GPU_FRAME_BUDGET_US
    }

    #[must_use]
    pub const fn total_latency_samples(&self) -> u64 {
        let mut total: u64 = 0;
        let mut i = 0;
        while i < HISTOGRAM_LATENCY_BIN_COUNT {
            total += self.latency_bins[i] as u64;
            i += 1;
        }
        total
    }

    #[must_use]
    pub const fn percentile_bin(&self, permille: u16) -> Option<usize> {
        if permille > 1_000 {
            return None;
        }
        let total = self.total_latency_samples();
        if total == 0 {
            return None;
        }
        let rank = if permille == 0 {
            1
        } else {
            (total * (permille as u64)).div_ceil(1_000)
        };
        let mut cumulative: u64 = 0;
        let mut i = 0;
        while i < HISTOGRAM_LATENCY_BIN_COUNT {
            cumulative += self.latency_bins[i] as u64;
            if cumulative >= rank {
                return Some(i);
            }
            i += 1;
        }
        Some(HISTOGRAM_LATENCY_BIN_COUNT - 1)
    }

    #[must_use]
    pub const fn to_le_bytes(&self) -> [u8; HISTOGRAM_SUMMARY_BYTES] {
        let mut out = [0u8; HISTOGRAM_SUMMARY_BYTES];
        let header_words = [
            self.frame_seq,
            self.epoch_seq,
            self.total_nodes,
            self.visible_nodes,
            self.total_arcs,
            self.visible_arcs,
            self.gpu_pass_total_us,
            self.pass1_cull_us,
            self.pass2_globe_us,
            self.pass3_nodes_us,
            self.pass4_arcs_hud_us,
        ];
        let mut w = 0;
        while w < header_words.len() {
            let le = header_words[w].to_le_bytes();
            let base = w * 4;
            out[base] = le[0];
            out[base + 1] = le[1];
            out[base + 2] = le[2];
            out[base + 3] = le[3];
            w += 1;
        }
        out[44] = self.active_lod_level;
        out[45] = self.defcon_level;
        let rs = self.resolution_scale_q12.to_le_bytes();
        out[46] = rs[0];
        out[47] = rs[1];

        let mut b = 0;
        while b < HISTOGRAM_LATENCY_BIN_COUNT {
            let le = self.latency_bins[b].to_le_bytes();
            let base = 48 + b * 4;
            out[base] = le[0];
            out[base + 1] = le[1];
            out[base + 2] = le[2];
            out[base + 3] = le[3];
            b += 1;
        }
        out
    }

    #[must_use]
    pub const fn from_le_bytes(bytes: &[u8; HISTOGRAM_SUMMARY_BYTES]) -> Self {
        let mut latency_bins = [0u32; HISTOGRAM_LATENCY_BIN_COUNT];
        let mut b = 0;
        while b < HISTOGRAM_LATENCY_BIN_COUNT {
            let base = 48 + b * 4;
            latency_bins[b] = u32::from_le_bytes([
                bytes[base],
                bytes[base + 1],
                bytes[base + 2],
                bytes[base + 3],
            ]);
            b += 1;
        }
        Self {
            frame_seq: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            epoch_seq: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            total_nodes: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            visible_nodes: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
            total_arcs: u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
            visible_arcs: u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
            gpu_pass_total_us: u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]),
            pass1_cull_us: u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
            pass2_globe_us: u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]),
            pass3_nodes_us: u32::from_le_bytes([bytes[36], bytes[37], bytes[38], bytes[39]]),
            pass4_arcs_hud_us: u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]),
            active_lod_level: bytes[44],
            defcon_level: bytes[45],
            resolution_scale_q12: u16::from_le_bytes([bytes[46], bytes[47]]),
            latency_bins,
        }
    }
}

impl Default for HistogramSummary256 {
    fn default() -> Self {
        Self::zeroed()
    }
}

const _: () = {
    assert!(size_of::<HistogramSummary256>() == HISTOGRAM_SUMMARY_BYTES);
    assert!(align_of::<HistogramSummary256>() == HISTOGRAM_SUMMARY_BYTES);
    assert!(offset_of!(HistogramSummary256, frame_seq) == 0);
    assert!(offset_of!(HistogramSummary256, epoch_seq) == 4);
    assert!(offset_of!(HistogramSummary256, total_nodes) == 8);
    assert!(offset_of!(HistogramSummary256, visible_nodes) == 12);
    assert!(offset_of!(HistogramSummary256, total_arcs) == 16);
    assert!(offset_of!(HistogramSummary256, visible_arcs) == 20);
    assert!(offset_of!(HistogramSummary256, gpu_pass_total_us) == 24);
    assert!(offset_of!(HistogramSummary256, pass1_cull_us) == 28);
    assert!(offset_of!(HistogramSummary256, pass2_globe_us) == 32);
    assert!(offset_of!(HistogramSummary256, pass3_nodes_us) == 36);
    assert!(offset_of!(HistogramSummary256, pass4_arcs_hud_us) == 40);
    assert!(offset_of!(HistogramSummary256, active_lod_level) == 44);
    assert!(offset_of!(HistogramSummary256, defcon_level) == 45);
    assert!(offset_of!(HistogramSummary256, resolution_scale_q12) == 46);
    assert!(offset_of!(HistogramSummary256, latency_bins) == 48);
    assert!(48 + HISTOGRAM_LATENCY_BIN_COUNT * 4 == HISTOGRAM_SUMMARY_BYTES);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_roundtrip_and_percentiles() {
        let mut summary = HistogramSummary256::zeroed();
        summary.frame_seq = 120;
        summary.epoch_seq = 42;
        summary.total_nodes = 65_536;
        summary.visible_nodes = 14_320;
        summary.total_arcs = 16_384;
        summary.visible_arcs = 4_096;
        summary.gpu_pass_total_us = 298;
        summary.pass1_cull_us = 22;
        summary.pass2_globe_us = 48;
        summary.pass3_nodes_us = 52;
        summary.pass4_arcs_hud_us = 150;
        summary.active_lod_level = 2;
        summary.defcon_level = 1;
        summary.resolution_scale_q12 = 3_072;
        summary.latency_bins[4] = 50;
        summary.latency_bins[10] = 45;
        summary.latency_bins[51] = 5;

        assert!(!summary.exceeds_gpu_budget());
        assert_eq!(summary.total_latency_samples(), 100);
        assert_eq!(summary.percentile_bin(500), Some(4));
        assert_eq!(summary.percentile_bin(950), Some(10));
        assert_eq!(summary.percentile_bin(990), Some(51));
        assert_eq!(summary.percentile_bin(1_001), None);

        let bytes = summary.to_le_bytes();
        assert_eq!(HistogramSummary256::from_le_bytes(&bytes), summary);
    }
}

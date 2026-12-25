use alloc::vec;
use alloc::vec::Vec;

pub const RLNC_WINDOW: usize = 32;
pub const RLNC_BAND_WIDTH: usize = 6;
pub const RLNC_PAYLOAD_BYTES: usize = 1072;
pub const RLNC_WIRE_HEADER_BYTES: usize = 32;
pub const RLNC_COEFF_BYTES: usize = 32;
pub const RLNC_HMMAC_BYTES: usize = 16;
pub const RLNC_TOTAL_FRAME_BYTES: usize =
    RLNC_WIRE_HEADER_BYTES + RLNC_COEFF_BYTES + RLNC_HMMAC_BYTES + RLNC_PAYLOAD_BYTES;

#[inline]
pub const fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    let mut i = 0u8;
    while i < 8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
        i += 1;
    }
    p
}

pub const fn gf256_inv(a: u8) -> u8 {
    if a == 0 {
        return 0;
    }
    let mut acc = 1u8;
    let mut base = a;
    let mut exp = 254u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = gf256_mul(acc, base);
        }
        base = gf256_mul(base, base);
        exp >>= 1;
    }
    acc
}

pub fn gf256_mul_acc_slice(dst: &mut [u8], src: &[u8], factor: u8) {
    if factor == 0 {
        return;
    }
    let n = if dst.len() < src.len() {
        dst.len()
    } else {
        src.len()
    };
    if factor == 1 {
        for i in 0..n {
            dst[i] ^= src[i];
        }
        return;
    }
    for i in 0..n {
        dst[i] ^= gf256_mul(src[i], factor);
    }
}

pub fn gf256_scale_slice(buf: &mut [u8], factor: u8) {
    if factor == 1 {
        return;
    }
    for byte in buf.iter_mut() {
        *byte = gf256_mul(*byte, factor);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandedRlncPacket {
    pub coeffs: [u8; RLNC_WINDOW],
    pub hm_mac_16: [u8; RLNC_HMMAC_BYTES],
    pub payload: Vec<u8>,
}

pub fn make_banded_repair_coeffs(repair_index: usize) -> [u8; RLNC_WINDOW] {
    let mut row = [0u8; RLNC_WINDOW];
    if (repair_index % 8) == 7 {
        let x = (repair_index.wrapping_add(1) & 0xFF) as u8;
        let mut cur = 1u8;
        for c in 0..RLNC_WINDOW {
            row[c] = cur;
            let mult = (x ^ ((c as u8) + 2)) | 1;
            cur = gf256_mul(cur, mult);
            if cur == 0 {
                cur = 1;
            }
        }
    } else {
        let start = ((repair_index % RLNC_WINDOW) * 3) % RLNC_WINDOW;
        let ri_mod = repair_index % 255;
        for off in 0..RLNC_BAND_WIDTH {
            let col = (start + off) % RLNC_WINDOW;
            let val = (((ri_mod * 17 + off * 31 + 1) % 255) + 1) as u8;
            row[col] = val;
        }
    }
    row
}

pub fn encode_systematic_packet(sym_idx: usize, payload: &[u8]) -> Option<BandedRlncPacket> {
    if sym_idx >= RLNC_WINDOW {
        return None;
    }
    let mut coeffs = [0u8; RLNC_WINDOW];
    coeffs[sym_idx] = 1;
    Some(BandedRlncPacket {
        coeffs,
        hm_mac_16: [0u8; RLNC_HMMAC_BYTES],
        payload: payload.to_vec(),
    })
}

pub fn encode_banded_repair_packet(
    sources: &[Vec<u8>],
    repair_index: usize,
) -> Option<BandedRlncPacket> {
    if sources.len() != RLNC_WINDOW || sources[0].is_empty() {
        return None;
    }
    let pay_len = sources[0].len();
    let coeffs = make_banded_repair_coeffs(repair_index);
    let mut payload = vec![0u8; pay_len];
    for col in 0..RLNC_WINDOW {
        if sources[col].len() != pay_len {
            return None;
        }
        let cf = coeffs[col];
        if cf != 0 {
            gf256_mul_acc_slice(&mut payload, &sources[col], cf);
        }
    }
    Some(BandedRlncPacket {
        coeffs,
        hm_mac_16: [0u8; RLNC_HMMAC_BYTES],
        payload,
    })
}

pub fn recode_relay_packets(
    p0: &BandedRlncPacket,
    p1: &BandedRlncPacket,
    w0: u8,
    w1: u8,
) -> Option<BandedRlncPacket> {
    if p0.payload.len() != p1.payload.len() {
        return None;
    }
    let mut coeffs = [0u8; RLNC_WINDOW];
    for i in 0..RLNC_WINDOW {
        coeffs[i] = gf256_mul(p0.coeffs[i], w0) ^ gf256_mul(p1.coeffs[i], w1);
    }
    let mut hm_mac_16 = [0u8; RLNC_HMMAC_BYTES];
    for i in 0..RLNC_HMMAC_BYTES {
        hm_mac_16[i] = gf256_mul(p0.hm_mac_16[i], w0) ^ gf256_mul(p1.hm_mac_16[i], w1);
    }
    let mut payload = vec![0u8; p0.payload.len()];
    gf256_mul_acc_slice(&mut payload, &p0.payload, w0);
    gf256_mul_acc_slice(&mut payload, &p1.payload, w1);
    Some(BandedRlncPacket {
        coeffs,
        hm_mac_16,
        payload,
    })
}

#[derive(Clone, Debug)]
pub struct SystematicBandedDecoder {
    payload_len: usize,
    known_sys: Vec<Option<Vec<u8>>>,
    coded_queue: Vec<BandedRlncPacket>,
    pub row_ops_executed: usize,
}

impl SystematicBandedDecoder {
    pub fn new(payload_len: usize) -> Option<Self> {
        if payload_len == 0 {
            return None;
        }
        Some(Self {
            payload_len,
            known_sys: vec![None; RLNC_WINDOW],
            coded_queue: Vec::new(),
            row_ops_executed: 0,
        })
    }

    pub fn ingest_packet(&mut self, pkt: BandedRlncPacket) -> bool {
        if pkt.payload.len() != self.payload_len {
            return false;
        }
        let mut nonzero_count = 0usize;
        let mut single_idx = 0usize;
        for (idx, &c) in pkt.coeffs.iter().enumerate() {
            if c != 0 {
                nonzero_count += 1;
                single_idx = idx;
            }
        }
        if nonzero_count == 0 {
            return false;
        }
        if nonzero_count == 1 {
            let mut pay = pkt.payload;
            let cf = pkt.coeffs[single_idx];
            if cf != 1 {
                gf256_scale_slice(&mut pay, gf256_inv(cf));
            }
            if self.known_sys[single_idx].is_none() {
                self.known_sys[single_idx] = Some(pay);
            }
            return true;
        }
        self.coded_queue.push(pkt);
        true
    }

    pub fn try_decode(&mut self) -> Option<Vec<Vec<u8>>> {
        let mut missing = Vec::new();
        for i in 0..RLNC_WINDOW {
            if self.known_sys[i].is_none() {
                missing.push(i);
            }
        }
        let m = missing.len();
        if m == 0 {
            let mut out = Vec::with_capacity(RLNC_WINDOW);
            for slot in self.known_sys.iter() {
                out.push(slot.clone()?);
            }
            return Some(out);
        }

        let mut eqs_c: Vec<Vec<u8>> = Vec::with_capacity(m);
        let mut eqs_p: Vec<Vec<u8>> = Vec::with_capacity(m);
        let mut piv_cols: Vec<usize> = Vec::with_capacity(m);

        for pkt in self.coded_queue.iter() {
            if eqs_c.len() == m {
                break;
            }
            let mut pay = pkt.payload.clone();
            for col in 0..RLNC_WINDOW {
                let cf = pkt.coeffs[col];
                if cf != 0
                    && let Some(ref sym) = self.known_sys[col]
                {
                    gf256_mul_acc_slice(&mut pay, sym, cf);
                    self.row_ops_executed += 1;
                }
            }
            let mut cand_c = Vec::with_capacity(m);
            let mut any_nz = false;
            for &m_col in missing.iter() {
                let v = pkt.coeffs[m_col];
                if v != 0 {
                    any_nz = true;
                }
                cand_c.push(v);
            }
            if !any_nz {
                continue;
            }

            for r_idx in 0..eqs_c.len() {
                let p_col = piv_cols[r_idx];
                let fac = cand_c[p_col];
                if fac != 0 {
                    for c in 0..m {
                        cand_c[c] ^= gf256_mul(fac, eqs_c[r_idx][c]);
                    }
                    gf256_mul_acc_slice(&mut pay, &eqs_p[r_idx], fac);
                    self.row_ops_executed += 1;
                }
            }

            let mut found_piv: Option<usize> = None;
            for c in 0..m {
                if cand_c[c] != 0 {
                    found_piv = Some(c);
                    break;
                }
            }
            let Some(p_col) = found_piv else {
                continue;
            };
            let inv_p = gf256_inv(cand_c[p_col]);
            if inv_p != 1 {
                for c in 0..m {
                    cand_c[c] = gf256_mul(cand_c[c], inv_p);
                }
                gf256_scale_slice(&mut pay, inv_p);
            }

            for r_idx in 0..eqs_c.len() {
                let fac = eqs_c[r_idx][p_col];
                if fac != 0 {
                    for c in 0..m {
                        eqs_c[r_idx][c] ^= gf256_mul(fac, cand_c[c]);
                    }
                    gf256_mul_acc_slice(&mut eqs_p[r_idx], &pay, fac);
                    self.row_ops_executed += 1;
                }
            }
            eqs_c.push(cand_c);
            eqs_p.push(pay);
            piv_cols.push(p_col);
        }

        if eqs_c.len() != m {
            return None;
        }
        for r_idx in 0..m {
            let orig_sym = missing[piv_cols[r_idx]];
            self.known_sys[orig_sym] = Some(eqs_p[r_idx].clone());
        }
        let mut out = Vec::with_capacity(RLNC_WINDOW);
        for slot in self.known_sys.iter() {
            out.push(slot.clone()?);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systematic_banded_rlnc_decodes_1072b_payloads_with_low_row_ops() {
        assert_eq!(RLNC_TOTAL_FRAME_BYTES, 1152);
        assert_eq!(RLNC_PAYLOAD_BYTES % 16, 0);

        let mut sources = Vec::with_capacity(RLNC_WINDOW);
        for i in 0..RLNC_WINDOW {
            let mut pay = vec![0u8; RLNC_PAYLOAD_BYTES];
            for b in 0..RLNC_PAYLOAD_BYTES {
                pay[b] = ((i * 19 + b * 7 + 3) & 0xFF) as u8;
            }
            sources.push(pay);
        }

        let dropped = [2usize, 9, 17, 28];
        let Some(mut dec) = SystematicBandedDecoder::new(RLNC_PAYLOAD_BYTES) else {
            assert!(core::hint::black_box(false));
            return;
        };
        for i in 0..RLNC_WINDOW {
            if !dropped.contains(&i) {
                let Some(pkt) = encode_systematic_packet(i, &sources[i]) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                assert!(dec.ingest_packet(pkt));
            }
        }
        for r in 0..12 {
            let Some(rp) = encode_banded_repair_packet(&sources, r) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert!(dec.ingest_packet(rp));
        }

        let Some(recovered) = dec.try_decode() else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(recovered, sources);
        assert!(dec.row_ops_executed < 100);
    }

    #[test]
    fn banded_repair_coeffs_handles_usize_max_index() {
        let r_max = make_banded_repair_coeffs(usize::MAX);
        let r_prev = make_banded_repair_coeffs(usize::MAX - 1);
        assert!(r_max.iter().any(|&c| c != 0));
        assert!(r_prev.iter().any(|&c| c != 0));
    }

    #[test]
    fn prop_rlnc_worst_case_burst_and_random_erasure_recovery() {
        let mut sources = Vec::with_capacity(RLNC_WINDOW);
        for i in 0..RLNC_WINDOW {
            let mut pay = vec![0u8; 64];
            for b in 0..64 {
                pay[b] = ((i * 37 + b * 11 + 5) & 0xFF) as u8;
            }
            sources.push(pay);
        }

        for &burst_len in &[4usize, 6, 8] {
            let Some(mut dec) = SystematicBandedDecoder::new(64) else {
                assert!(core::hint::black_box(false));
                return;
            };
            for i in burst_len..RLNC_WINDOW {
                let Some(pkt) = encode_systematic_packet(i, &sources[i]) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                assert!(dec.ingest_packet(pkt));
            }
            for r in 0..24 {
                let Some(rp) = encode_banded_repair_packet(&sources, r) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                assert!(dec.ingest_packet(rp));
            }
            let Some(rec) = dec.try_decode() else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(rec, sources);
        }

        let mut rng = 0x214C_0032_5566_7788u64;
        for trial in 0..8 {
            let mut dropped = [false; RLNC_WINDOW];
            let mut drops = 0usize;
            while drops < 6 {
                rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let idx = ((rng >> 33) as usize) % RLNC_WINDOW;
                if !dropped[idx] {
                    dropped[idx] = true;
                    drops += 1;
                }
            }
            let Some(mut dec) = SystematicBandedDecoder::new(64) else {
                assert!(core::hint::black_box(false));
                return;
            };
            for i in 0..RLNC_WINDOW {
                if !dropped[i] {
                    let Some(pkt) = encode_systematic_packet(i, &sources[i]) else {
                        assert!(core::hint::black_box(false));
                        return;
                    };
                    assert!(dec.ingest_packet(pkt));
                }
            }
            for r in 0..24 {
                let Some(rp) = encode_banded_repair_packet(&sources, trial * 32 + r) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                assert!(dec.ingest_packet(rp));
            }
            let Some(rec) = dec.try_decode() else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(rec, sources);
        }
    }

    #[test]
    fn prop_rlnc_relay_recoding_and_hm_mac_fuzz() {
        use crate::rlnc_homomorphic_mac_verifier::{
            HM_MAC_KEY_LEN, RLNC_CIPHERTEXT_BYTES, compute_hm_mac_128, verify_hm_mac_128,
        };
        use crate::rlnc_relay_recoder::{RecodePacketView, derive_recoding_weights, recode_rlnc_packets};

        let key = [0x7Au8; HM_MAC_KEY_LEN];
        let mut c0 = [0u8; RLNC_WINDOW];
        let mut c1 = [0u8; RLNC_WINDOW];
        c0[0] = 1;
        c1[5] = 1;
        let ct0 = [0x33u8; RLNC_CIPHERTEXT_BYTES];
        let ct1 = [0xCCu8; RLNC_CIPHERTEXT_BYTES];
        let t0 = compute_hm_mac_128(&key, 77, 3, &c0, &ct0);
        let t1 = compute_hm_mac_128(&key, 77, 3, &c1, &ct1);
        let views = [
            RecodePacketView { coeffs: &c0, hm_mac: &t0, ciphertext: &ct0 },
            RecodePacketView { coeffs: &c1, hm_mac: &t1, ciphertext: &ct1 },
        ];
        for seed in 0..16u64 {
            let mut weights = [0u8; 2];
            derive_recoding_weights(seed, 3, &mut weights);
            let mut rc = [0u8; RLNC_WINDOW];
            let mut rt = [0u8; RLNC_HMMAC_BYTES];
            let mut rct = [0u8; RLNC_CIPHERTEXT_BYTES];
            assert_eq!(recode_rlnc_packets(&views, &weights, &mut rc, &mut rt, &mut rct), Ok(()));
            assert_eq!(verify_hm_mac_128(&key, 77, 3, &rc, &rt, &rct), Ok(()));
            rt[seed as usize % RLNC_HMMAC_BYTES] ^= 1;
            assert!(verify_hm_mac_128(&key, 77, 3, &rc, &rt, &rct).is_err());
        }
    }
}
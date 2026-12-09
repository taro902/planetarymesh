use pm_abi::RLNC_COEFFS_BYTES;

use crate::raptorq_rfc6330_gf256::{gf256_inv, gf256_mul, gf256_mul_acc_slice, gf256_mul_slice};

pub const RLNC_WINDOW_SIZE: usize = RLNC_COEFFS_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RlncWindowError {
    SymbolLengthMismatch { expected: usize, actual: usize },
    InvalidSlotIndex(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RlncInsertOutcome {
    Innovative { pivot_slot: usize, rank: usize },
    LinearlyDependent { rank: usize },
}

pub struct RlncSlidingWindow32<const SYMBOL_LEN: usize> {
    window_base_seq: u32,
    pivot_present: [bool; RLNC_WINDOW_SIZE],
    coeffs: [[u8; RLNC_WINDOW_SIZE]; RLNC_WINDOW_SIZE],
    payloads: [[u8; SYMBOL_LEN]; RLNC_WINDOW_SIZE],
    rank: usize,
}

impl<const SYMBOL_LEN: usize> RlncSlidingWindow32<SYMBOL_LEN> {
    #[must_use]
    pub const fn new(initial_base_seq: u32) -> Self {
        Self {
            window_base_seq: initial_base_seq,
            pivot_present: [false; RLNC_WINDOW_SIZE],
            coeffs: [[0; RLNC_WINDOW_SIZE]; RLNC_WINDOW_SIZE],
            payloads: [[0; SYMBOL_LEN]; RLNC_WINDOW_SIZE],
            rank: 0,
        }
    }

    #[must_use]
    pub const fn window_base_seq(&self) -> u32 {
        self.window_base_seq
    }

    #[must_use]
    pub const fn current_rank(&self) -> usize {
        self.rank
    }

    #[must_use]
    pub const fn is_full_rank(&self) -> bool {
        self.rank == RLNC_WINDOW_SIZE
    }

    #[must_use]
    pub fn insert_coded_packet(
        &mut self,
        coeffs_in: &[u8; RLNC_WINDOW_SIZE],
        payload_in: &[u8],
    ) -> Result<RlncInsertOutcome, RlncWindowError> {
        if payload_in.len() != SYMBOL_LEN {
            return Err(RlncWindowError::SymbolLengthMismatch {
                expected: SYMBOL_LEN,
                actual: payload_in.len(),
            });
        }

        let mut c = *coeffs_in;
        let mut p = [0u8; SYMBOL_LEN];
        p.copy_from_slice(payload_in);

        let mut col = 0;
        while col < RLNC_WINDOW_SIZE {
            let factor = c[col];
            if factor != 0 {
                if self.pivot_present[col] {
                    let mut j = col;
                    while j < RLNC_WINDOW_SIZE {
                        c[j] ^= gf256_mul(factor, self.coeffs[col][j]);
                        j += 1;
                    }
                    gf256_mul_acc_slice(&mut p, &self.payloads[col], factor);
                } else {
                    let inv = gf256_inv(factor);
                    let mut j = col;
                    while j < RLNC_WINDOW_SIZE {
                        c[j] = gf256_mul(c[j], inv);
                        j += 1;
                    }
                    let mut scaled = [0u8; SYMBOL_LEN];
                    gf256_mul_slice(&mut scaled, &p, inv);
                    p = scaled;

                    let mut above = 0;
                    while above < col {
                        if self.pivot_present[above] {
                            let elim = self.coeffs[above][col];
                            if elim != 0 {
                                let mut jj = col;
                                while jj < RLNC_WINDOW_SIZE {
                                    self.coeffs[above][jj] ^= gf256_mul(elim, c[jj]);
                                    jj += 1;
                                }
                                gf256_mul_acc_slice(&mut self.payloads[above], &p, elim);
                            }
                        }
                        above += 1;
                    }

                    self.coeffs[col] = c;
                    self.payloads[col] = p;
                    self.pivot_present[col] = true;
                    self.rank += 1;

                    return Ok(RlncInsertOutcome::Innovative {
                        pivot_slot: col,
                        rank: self.rank,
                    });
                }
            }
            col += 1;
        }

        Ok(RlncInsertOutcome::LinearlyDependent { rank: self.rank })
    }

    #[must_use]
    pub fn is_slot_decoded(&self, slot: usize) -> bool {
        if slot >= RLNC_WINDOW_SIZE || !self.pivot_present[slot] {
            return false;
        }
        let mut j = 0;
        while j < RLNC_WINDOW_SIZE {
            let expected = if j == slot { 1u8 } else { 0u8 };
            if self.coeffs[slot][j] != expected {
                return false;
            }
            j += 1;
        }
        true
    }

    #[must_use]
    pub fn decoded_symbol(&self, slot: usize) -> Option<&[u8; SYMBOL_LEN]> {
        if !self.is_slot_decoded(slot) {
            return None;
        }
        Some(&self.payloads[slot])
    }

    pub fn advance_leading_decoded(&mut self) -> usize {
        let mut count = 0usize;
        while count < RLNC_WINDOW_SIZE && self.is_slot_decoded(count) {
            count += 1;
        }
        if count == 0 {
            return 0;
        }
        let remain = RLNC_WINDOW_SIZE - count;
        let mut dst = 0;
        while dst < remain {
            let src = dst + count;
            self.pivot_present[dst] = self.pivot_present[src];
            self.payloads[dst] = self.payloads[src];
            let mut shifted_c = [0u8; RLNC_WINDOW_SIZE];
            let mut j = 0;
            while j < remain {
                shifted_c[j] = self.coeffs[src][j + count];
                j += 1;
            }
            self.coeffs[dst] = shifted_c;
            dst += 1;
        }
        let mut clear = remain;
        while clear < RLNC_WINDOW_SIZE {
            self.pivot_present[clear] = false;
            self.coeffs[clear] = [0; RLNC_WINDOW_SIZE];
            self.payloads[clear] = [0; SYMBOL_LEN];
            clear += 1;
        }
        self.rank = self.rank.saturating_sub(count);
        self.window_base_seq = self.window_base_seq.wrapping_add(count as u32);
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rlnc_window_decodes_32_coded_packets_and_slides() {
        const SYM: usize = 16;
        let mut win = RlncSlidingWindow32::<SYM>::new(100);
        let mut orig = [[0u8; SYM]; 4];
        for i in 0..4 {
            for j in 0..SYM {
                orig[i][j] = ((i * 31 + j * 5 + 3) & 0xFF) as u8;
            }
        }

        let comb: [[u8; 4]; 4] = [
            [1, 2, 3, 4],
            [5, 7, 11, 13],
            [17, 19, 23, 29],
            [31, 37, 41, 43],
        ];
        for row in &comb {
            let mut c = [0u8; RLNC_WINDOW_SIZE];
            let mut p = [0u8; SYM];
            for j in 0..4 {
                c[j] = row[j];
                gf256_mul_acc_slice(&mut p, &orig[j], row[j]);
            }
            assert!(win.insert_coded_packet(&c, &p).is_ok());
        }

        for i in 0..4 {
            assert_eq!(win.decoded_symbol(i), Some(&orig[i]));
        }
        assert_eq!(win.advance_leading_decoded(), 4);
        assert_eq!(win.window_base_seq(), 104);
        assert_eq!(win.current_rank(), 0);
    }
}
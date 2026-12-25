use crate::raptorq_rfc6330_gf256::{
    gf256_inv, gf256_mul, gf256_mul_acc_slice, gf256_mul_slice, raptorq_lt_degree_and_indices,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InactivationDecoderError {
    InvalidSourceCount,
    RowCapacityExceeded,
    SymbolLengthMismatch,
    InsufficientRank { rank: usize, required: usize },
    AlreadySolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecodePhaseStats {
    pub peeled_pivots: usize,
    pub inactivated_pivots: usize,
    pub total_rows_absorbed: usize,
    pub solved: bool,
}

pub struct RaptorQInactivationDecoder<const MAX_K: usize, const MAX_ROWS: usize, const SYMBOL_LEN: usize> {
    k: usize,
    row_count: usize,
    coeffs: [[u8; MAX_K]; MAX_ROWS],
    rhs: [[u8; SYMBOL_LEN]; MAX_ROWS],
    solved: bool,
    solution: [[u8; SYMBOL_LEN]; MAX_K],
    last_stats: DecodePhaseStats,
}

impl<const MAX_K: usize, const MAX_ROWS: usize, const SYMBOL_LEN: usize>
    RaptorQInactivationDecoder<MAX_K, MAX_ROWS, SYMBOL_LEN>
{
    #[must_use]
    pub fn try_new(k: usize) -> Result<Self, InactivationDecoderError> {
        if k == 0 || k > MAX_K || MAX_ROWS < k {
            return Err(InactivationDecoderError::InvalidSourceCount);
        }
        Ok(Self {
            k,
            row_count: 0,
            coeffs: [[0; MAX_K]; MAX_ROWS],
            rhs: [[0; SYMBOL_LEN]; MAX_ROWS],
            solved: false,
            solution: [[0; SYMBOL_LEN]; MAX_K],
            last_stats: DecodePhaseStats {
                peeled_pivots: 0,
                inactivated_pivots: 0,
                total_rows_absorbed: 0,
                solved: false,
            },
        })
    }

    #[must_use]
    pub const fn is_solved(&self) -> bool {
        self.solved
    }

    #[must_use]
    pub const fn stats(&self) -> DecodePhaseStats {
        self.last_stats
    }

    #[must_use]
    pub fn push_symbol_by_esi(
        &mut self,
        esi: u32,
        symbol: &[u8],
    ) -> Result<(), InactivationDecoderError> {
        if self.solved {
            return Err(InactivationDecoderError::AlreadySolved);
        }
        if symbol.len() != SYMBOL_LEN {
            return Err(InactivationDecoderError::SymbolLengthMismatch);
        }
        if self.row_count >= MAX_ROWS {
            return Err(InactivationDecoderError::RowCapacityExceeded);
        }
        let mut row_coeffs = [0u8; MAX_K];
        if raptorq_lt_degree_and_indices(self.k, esi, &mut row_coeffs[..self.k]).is_err() {
            return Err(InactivationDecoderError::InvalidSourceCount);
        }
        self.push_equation(&row_coeffs[..self.k], symbol)
    }

    #[must_use]
    pub fn push_equation(
        &mut self,
        row_coeffs: &[u8],
        symbol: &[u8],
    ) -> Result<(), InactivationDecoderError> {
        if self.solved {
            return Err(InactivationDecoderError::AlreadySolved);
        }
        if row_coeffs.len() != self.k || symbol.len() != SYMBOL_LEN {
            return Err(InactivationDecoderError::SymbolLengthMismatch);
        }
        if self.row_count >= MAX_ROWS {
            return Err(InactivationDecoderError::RowCapacityExceeded);
        }
        let r = self.row_count;
        self.coeffs[r][..self.k].copy_from_slice(row_coeffs);
        self.rhs[r].copy_from_slice(symbol);
        self.row_count += 1;
        self.last_stats.total_rows_absorbed = self.row_count;
        Ok(())
    }

    #[must_use]
    pub fn try_decode(&mut self) -> Result<DecodePhaseStats, InactivationDecoderError> {
        if self.solved {
            return Ok(self.last_stats);
        }
        if self.row_count < self.k {
            return Err(InactivationDecoderError::InsufficientRank {
                rank: self.row_count,
                required: self.k,
            });
        }

        let mut work_c = self.coeffs;
        let mut work_rhs = self.rhs;
        let mut row_used = [false; MAX_ROWS];
        let mut col_solved = [false; MAX_K];
        let mut pivot_row_for_col = [usize::MAX; MAX_K];
        let mut pivot_order = [0usize; MAX_K];
        let mut pivot_count = 0usize;
        let mut peeled = 0usize;
        let mut inactivated = 0usize;

        while pivot_count < self.k {
            let mut best_row: Option<usize> = None;
            let mut best_col: Option<usize> = None;
            let mut best_deg = usize::MAX;

            let mut r = 0;
            while r < self.row_count {
                if !row_used[r] {
                    let mut deg = 0usize;
                    let mut first_nz = 0usize;
                    let mut c = 0;
                    while c < self.k {
                        if !col_solved[c] && work_c[r][c] != 0 {
                            if deg == 0 {
                                first_nz = c;
                            }
                            deg += 1;
                        }
                        c += 1;
                    }
                    if deg > 0 && deg < best_deg {
                        best_deg = deg;
                        best_row = Some(r);
                        best_col = Some(first_nz);
                        if deg == 1 {
                            break;
                        }
                    }
                }
                r += 1;
            }

            let (Some(pr), Some(pc)) = (best_row, best_col) else {
                return Err(InactivationDecoderError::InsufficientRank {
                    rank: pivot_count,
                    required: self.k,
                });
            };

            if best_deg == 1 {
                peeled += 1;
            } else {
                inactivated += 1;
            }

            let inv_p = gf256_inv(work_c[pr][pc]);
            let mut c = 0;
            while c < self.k {
                work_c[pr][c] = gf256_mul(work_c[pr][c], inv_p);
                c += 1;
            }
            let mut rhs_scaled = [0u8; SYMBOL_LEN];
            gf256_mul_slice(&mut rhs_scaled, &work_rhs[pr], inv_p);
            work_rhs[pr] = rhs_scaled;

            let mut other = 0;
            while other < self.row_count {
                if other != pr && !row_used[other] {
                    let factor = work_c[other][pc];
                    if factor != 0 {
                        let mut cc = 0;
                        while cc < self.k {
                            work_c[other][cc] ^= gf256_mul(factor, work_c[pr][cc]);
                            cc += 1;
                        }
                        gf256_mul_acc_slice(&mut work_rhs[other], &rhs_scaled, factor);
                    }
                }
                other += 1;
            }

            row_used[pr] = true;
            col_solved[pc] = true;
            pivot_row_for_col[pc] = pr;
            pivot_order[pivot_count] = pc;
            pivot_count += 1;
        }

        let mut step = pivot_count;
        while step > 0 {
            step -= 1;
            let col = pivot_order[step];
            let pr = pivot_row_for_col[col];
            let mut acc = work_rhs[pr];
            let mut c = 0;
            while c < self.k {
                if c != col {
                    let factor = work_c[pr][c];
                    if factor != 0 {
                        gf256_mul_acc_slice(&mut acc, &self.solution[c], factor);
                    }
                }
                c += 1;
            }
            self.solution[col] = acc;
        }

        self.solved = true;
        self.last_stats = DecodePhaseStats {
            peeled_pivots: peeled,
            inactivated_pivots: inactivated,
            total_rows_absorbed: self.row_count,
            solved: true,
        };
        Ok(self.last_stats)
    }

    #[must_use]
    pub fn source_symbol(&self, index: usize) -> Option<&[u8; SYMBOL_LEN]> {
        if !self.solved || index >= self.k {
            return None;
        }
        Some(&self.solution[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raptorq_rfc6330_gf256::raptorq_encode_repair_symbol;

    #[test]
    fn inactivation_decoder_recovers_missing_source_symbols_via_repairs() {
        const K: usize = 8;
        const SYM: usize = 32;
        let mut src = [[0u8; SYM]; K];
        for i in 0..K {
            for j in 0..SYM {
                src[i][j] = ((i * 29 + j * 7 + 11) & 0xFF) as u8;
            }
        }
        let refs: [&[u8]; K] = [
            &src[0], &src[1], &src[2], &src[3], &src[4], &src[5], &src[6], &src[7],
        ];

        let Ok(mut dec) = RaptorQInactivationDecoder::<K, 20, SYM>::try_new(K) else {
            assert_eq!(0, 1);
            return;
        };

        for esi in 0..5u32 {
            assert_eq!(dec.push_symbol_by_esi(esi, refs[esi as usize]), Ok(()));
        }

        let mut scratch = [0u8; K];
        let mut repair = [0u8; SYM];
        for esi in (K as u32)..(K as u32 + 8) {
            assert_eq!(
                raptorq_encode_repair_symbol(&refs, esi, &mut scratch, &mut repair),
                Ok(())
            );
            assert_eq!(dec.push_symbol_by_esi(esi, &repair), Ok(()));
        }

        let Ok(stats) = dec.try_decode() else {
            assert_eq!(0, 1);
            return;
        };
        assert!(stats.solved);
        for i in 0..K {
            assert_eq!(dec.source_symbol(i), Some(&src[i]));
        }
    }

    #[test]
    fn prop_raptorq_worst_case_burst_and_random_erasures() {
        const K: usize = 8;
        const MAX_ROWS: usize = 32;
        const SYM: usize = 32;
        let mut src = [[0u8; SYM]; K];
        for i in 0..K {
            for j in 0..SYM {
                src[i][j] = ((i * 53 + j * 13 + 7) & 0xFF) as u8;
            }
        }
        let refs: [&[u8]; K] = [
            &src[0], &src[1], &src[2], &src[3], &src[4], &src[5], &src[6], &src[7],
        ];
        let mut scratch = [0u8; K];
        let mut repair = [0u8; SYM];

        for burst_len in 1..=4usize {
            let Ok(mut dec) = RaptorQInactivationDecoder::<K, MAX_ROWS, SYM>::try_new(K) else {
                assert!(core::hint::black_box(false));
                return;
            };
            for esi in burst_len..K {
                assert_eq!(dec.push_symbol_by_esi(esi as u32, refs[esi]), Ok(()));
            }
            let mut esi = K as u32;
            let mut solved = false;
            while esi < (K + 20) as u32 {
                assert_eq!(raptorq_encode_repair_symbol(&refs, esi, &mut scratch, &mut repair), Ok(()));
                assert_eq!(dec.push_symbol_by_esi(esi, &repair), Ok(()));
                if let Ok(st) = dec.try_decode()
                    && st.solved
                {
                    solved = true;
                    break;
                }
                esi += 1;
            }
            assert!(solved);
            for i in 0..K {
                assert_eq!(dec.source_symbol(i), Some(&src[i]));
            }
        }

        let mut rng = 0xE2A5_0008_CAFE_1234u64;
        for _ in 0..16 {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let mask = ((z ^ (z >> 31)) & 0xFF) as u8;
            let Ok(mut dec) = RaptorQInactivationDecoder::<K, MAX_ROWS, SYM>::try_new(K) else {
                assert!(core::hint::black_box(false));
                return;
            };
            for i in 0..K {
                if ((mask >> i) & 1) == 0 {
                    assert_eq!(dec.push_symbol_by_esi(i as u32, refs[i]), Ok(()));
                }
            }
            let mut esi = (K + 1) as u32;
            let mut solved = false;
            while esi < (K + 25) as u32 {
                assert_eq!(raptorq_encode_repair_symbol(&refs, esi, &mut scratch, &mut repair), Ok(()));
                assert_eq!(dec.push_symbol_by_esi(esi, &repair), Ok(()));
                if let Ok(st) = dec.try_decode()
                    && st.solved
                {
                    solved = true;
                    break;
                }
                esi += 1;
            }
            assert!(solved);
            for i in 0..K {
                assert_eq!(dec.source_symbol(i), Some(&src[i]));
            }
        }
    }

    #[test]
    fn prop_raptorq_insufficient_rank_and_already_solved() {
        const K: usize = 4;
        const SYM: usize = 8;
        assert_eq!(
            RaptorQInactivationDecoder::<K, 8, SYM>::try_new(0).err(),
            Some(InactivationDecoderError::InvalidSourceCount)
        );
        let Ok(mut dec) = RaptorQInactivationDecoder::<K, 8, SYM>::try_new(K) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let row = [1u8, 0, 0, 0];
        let sym = [0x42u8; SYM];
        for _ in 0..3 {
            assert_eq!(dec.push_equation(&row, &sym), Ok(()));
        }
        assert_eq!(
            dec.try_decode(),
            Err(InactivationDecoderError::InsufficientRank { rank: 3, required: 4 })
        );
        assert_eq!(dec.push_equation(&row, &sym), Ok(()));
        assert_eq!(
            dec.try_decode(),
            Err(InactivationDecoderError::InsufficientRank { rank: 1, required: 4 })
        );
        assert_eq!(dec.source_symbol(0), None);
    }
}
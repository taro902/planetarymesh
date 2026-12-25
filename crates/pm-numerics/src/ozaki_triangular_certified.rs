use alloc::vec::Vec;

pub const OZAKI_SLICES: usize = 4;
pub const OZAKI_TILE_K: usize = 256;
pub const OZAKI_BITS_PER_SLICE: i32 = 6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TriangularCut {
    SixProductsCut2 = 2,
    TenProductsCut3 = 3,
    FullSixteen = 6,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DyadicErrorCertificate {
    pub mantissa_bound: u128,
    pub scale_exp2: i32,
    pub products_executed: usize,
    pub products_pruned: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CertifiedPruneVerdict {
    Accepted {
        dot_mantissa: i128,
        dot_exp2: i32,
        cert: DyadicErrorCertificate,
    },
    FallbackRns8 {
        cert: DyadicErrorCertificate,
    },
}

#[derive(Clone, Debug)]
pub struct Ozaki4Vector {
    pub anchor_exp: i32,
    pub slices: [Vec<i8>; OZAKI_SLICES],
    pub slice_l_inf: [u8; OZAKI_SLICES],
}

fn decompose_f32_normal(bits: u32) -> Option<(i32, i32)> {
    let sign = (bits >> 31) & 1;
    let raw_exp = ((bits >> 23) & 0xFF) as i32;
    let frac = bits & 0x007F_FFFF;
    if raw_exp == 0xFF {
        return None;
    }
    if raw_exp == 0 {
        return Some((0, -150));
    }
    let mant = (1i32 << 23) | (frac as i32);
    let signed_mant = if sign != 0 { -mant } else { mant };
    Some((signed_mant, raw_exp - 127 - 23))
}

pub fn slice_f32_vector_ozaki4(values: &[f32]) -> Option<Ozaki4Vector> {
    if values.is_empty() || values.len() > OZAKI_TILE_K {
        return None;
    }
    let mut parsed = Vec::with_capacity(values.len());
    let mut max_exp = i32::MIN;
    for &v in values.iter() {
        let (m, e) = decompose_f32_normal(v.to_bits())?;
        if m != 0 {
            let msb_exp = e + 23;
            if msb_exp > max_exp {
                max_exp = msb_exp;
            }
        }
        parsed.push((m, e));
    }
    if max_exp == i32::MIN {
        return Some(Ozaki4Vector {
            anchor_exp: 0,
            slices: [
                alloc::vec![0i8; values.len()],
                alloc::vec![0i8; values.len()],
                alloc::vec![0i8; values.len()],
                alloc::vec![0i8; values.len()],
            ],
            slice_l_inf: [0; OZAKI_SLICES],
        });
    }

    let base_exp = max_exp - 24;
    let mut slices = [
        Vec::with_capacity(values.len()),
        Vec::with_capacity(values.len()),
        Vec::with_capacity(values.len()),
        Vec::with_capacity(values.len()),
    ];
    let mut slice_l_inf = [0u8; OZAKI_SLICES];

    for &(m, e) in parsed.iter() {
        let aligned: i64 = if m == 0 {
            0
        } else {
            let shift = e - base_exp;
            if shift >= 0 {
                if shift >= 38 {
                    return None;
                }
                (m as i64) << shift
            } else {
                let rsh = (-shift) as u32;
                if rsh >= 63 {
                    0
                } else {
                    (m as i64) >> rsh
                }
            }
        };
        let mut rem = aligned;
        for s_idx in 0..OZAKI_SLICES {
            let shift_bits = ((OZAKI_SLICES - 1 - s_idx) as i32) * OZAKI_BITS_PER_SLICE;
            let q_raw = if shift_bits == 0 {
                rem
            } else {
                let half = 1i64 << (shift_bits - 1);
                if rem >= 0 {
                    (rem + half) >> shift_bits
                } else {
                    -(((-rem) + half) >> shift_bits)
                }
            };
            let clamped = if q_raw > 127 {
                127i8
            } else if q_raw < -127 {
                -127i8
            } else {
                q_raw as i8
            };
            rem -= (clamped as i64) << shift_bits;
            let mag = clamped.unsigned_abs();
            if mag > slice_l_inf[s_idx] {
                slice_l_inf[s_idx] = mag;
            }
            slices[s_idx].push(clamped);
        }
    }

    Some(Ozaki4Vector {
        anchor_exp: max_exp,
        slices,
        slice_l_inf,
    })
}

pub fn certified_triangular_dot(
    a: &Ozaki4Vector,
    b: &Ozaki4Vector,
    cut: TriangularCut,
    max_allowed_error_units: u128,
) -> Option<CertifiedPruneVerdict> {
    let k = a.slices[0].len();
    if k == 0 || k > OZAKI_TILE_K {
        return None;
    }
    for s in 0..OZAKI_SLICES {
        if a.slices[s].len() != k || b.slices[s].len() != k {
            return None;
        }
    }
    let cut_limit = cut as usize;
    let mut dot_mantissa = 0i128;
    let mut err_mantissa = 0u128;
    let mut products_executed = 0usize;
    let mut products_pruned = 0usize;

    let min_exp = a.anchor_exp.checked_sub(24)?.checked_add(b.anchor_exp.checked_sub(24)?)?;

    for i in 0..OZAKI_SLICES {
        let shift_i = ((OZAKI_SLICES - 1 - i) as i32) * OZAKI_BITS_PER_SLICE;
        for j in 0..OZAKI_SLICES {
            let shift_j = ((OZAKI_SLICES - 1 - j) as i32) * OZAKI_BITS_PER_SLICE;
            let total_shift = (shift_i + shift_j) as u32;
            if i + j <= cut_limit {
                let mut tile_acc = 0i64;
                for idx in 0..k {
                    tile_acc += (a.slices[i][idx] as i64) * (b.slices[j][idx] as i64);
                }
                dot_mantissa += (tile_acc as i128) << total_shift;
                products_executed += 1;
            } else {
                let mut l1_bound = 0u128;
                for idx in 0..k {
                    l1_bound += (a.slices[i][idx].unsigned_abs() as u128)
                        * (b.slices[j][idx].unsigned_abs() as u128);
                }
                err_mantissa = err_mantissa.saturating_add(l1_bound << total_shift);
                products_pruned += 1;
            }
        }
    }

    let cert = DyadicErrorCertificate {
        mantissa_bound: err_mantissa,
        scale_exp2: min_exp,
        products_executed,
        products_pruned,
    };

    if err_mantissa <= max_allowed_error_units {
        Some(CertifiedPruneVerdict::Accepted {
            dot_mantissa,
            dot_exp2: min_exp,
            cert,
        })
    } else {
        Some(CertifiedPruneVerdict::FallbackRns8 { cert })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangular_pruning_certificate_strictly_bounds_actual_error() {
        let mut a_vals = Vec::with_capacity(64);
        let mut b_vals = Vec::with_capacity(64);
        for idx in 0..64 {
            let x = ((idx as f32) - 31.5) * 0.0625 + (1.0 / 8192.0);
            let y = ((idx as f32) * 0.03125 - 1.0) + (1.0 / 16384.0);
            a_vals.push(x);
            b_vals.push(y);
        }
        let Some(oa) = slice_f32_vector_ozaki4(&a_vals) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(ob) = slice_f32_vector_ozaki4(&b_vals) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(CertifiedPruneVerdict::Accepted {
            dot_mantissa: full_m,
            cert: full_c,
            ..
        }) = certified_triangular_dot(&oa, &ob, TriangularCut::FullSixteen, 0)
        else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(full_c.products_executed, 16);
        assert_eq!(full_c.products_pruned, 0);
        assert_eq!(full_c.mantissa_bound, 0);

        let Some(CertifiedPruneVerdict::Accepted {
            dot_mantissa: cut3_m,
            cert: cut3_c,
            ..
        }) = certified_triangular_dot(&oa, &ob, TriangularCut::TenProductsCut3, u128::MAX)
        else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(cut3_c.products_executed, 10);
        assert_eq!(cut3_c.products_pruned, 6);
        let actual_err = full_m.abs_diff(cut3_m);
        assert!(actual_err <= cut3_c.mantissa_bound);

        let Some(CertifiedPruneVerdict::FallbackRns8 { cert: strict_c }) =
            certified_triangular_dot(&oa, &ob, TriangularCut::SixProductsCut2, 0)
        else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(strict_c.products_executed, 6);
        assert_eq!(strict_c.products_pruned, 10);
    }
}
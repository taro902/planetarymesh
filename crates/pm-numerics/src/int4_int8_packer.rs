use pm_abi::{f16_bits_to_f32, f32_to_f16_bits};

use crate::subnormal_ftz_nan::{f32_abs_bits, ftz_canonical_f32};

pub const GROUP_SIZE_32: usize = 32;
pub const GROUP_SIZE_64: usize = 64;
pub const GROUP_SIZE_128: usize = 128;
pub const GROUP_SIZE_256: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackError {
    InvalidGroupSize(usize),
    OutputBufferTooSmall { required: usize, actual: usize },
    NonFiniteInput { index: usize },
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Int4GroupHeader {
    pub scale_f16: u16,
    pub zero_point_f16: u16,
}

impl Int4GroupHeader {
    #[must_use]
    pub const fn to_u32(self) -> u32 {
        (self.scale_f16 as u32) | ((self.zero_point_f16 as u32) << 16)
    }

    #[must_use]
    pub const fn from_u32(word: u32) -> Self {
        Self {
            scale_f16: word as u16,
            zero_point_f16: (word >> 16) as u16,
        }
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Int8GroupHeader {
    pub scale_f16: u16,
    pub reserved: u16,
}

impl Int8GroupHeader {
    #[must_use]
    pub const fn to_u32(self) -> u32 {
        (self.scale_f16 as u32) | ((self.reserved as u32) << 16)
    }

    #[must_use]
    pub const fn from_u32(word: u32) -> Self {
        Self {
            scale_f16: word as u16,
            reserved: (word >> 16) as u16,
        }
    }
}

#[must_use]
const fn round_clamp_i32(x: f32, lo: i32, hi: i32) -> i32 {
    let v = if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    };
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[must_use]
pub fn pack_int4_symmetric_u32(
    input: &[f32],
    out_words: &mut [u32],
) -> Result<Int4GroupHeader, PackError> {
    if input.is_empty() || (input.len() & 7) != 0 {
        return Err(PackError::InvalidGroupSize(input.len()));
    }
    let words_needed = input.len() / 8;
    if out_words.len() < words_needed {
        return Err(PackError::OutputBufferTooSmall {
            required: words_needed,
            actual: out_words.len(),
        });
    }

    let mut max_abs = 0.0f32;
    let mut i = 0;
    while i < input.len() {
        let v = ftz_canonical_f32(input[i]);
        if !v.is_finite() {
            return Err(PackError::NonFiniteInput { index: i });
        }
        let a = f32::from_bits(f32_abs_bits(v));
        if a > max_abs {
            max_abs = a;
        }
        i += 1;
    }

    let scale_f16 = f32_to_f16_bits(max_abs / 7.0);
    let scale = f16_bits_to_f32(scale_f16);
    if !scale.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let inv_scale = if scale > 0.0 { 1.0 / scale } else { 0.0 };

    let mut w = 0;
    while w < words_needed {
        let mut word = 0u32;
        let base = w * 8;
        let mut lane = 0;
        while lane < 8 {
            let v = ftz_canonical_f32(input[base + lane]);
            let q = round_clamp_i32(v * inv_scale, -7, 7);
            let nibble = ((q + 8) as u32) & 0x0F;
            word |= nibble << (lane * 4);
            lane += 1;
        }
        out_words[w] = word;
        w += 1;
    }

    Ok(Int4GroupHeader {
        scale_f16,
        zero_point_f16: f32_to_f16_bits(0.0),
    })
}

#[must_use]
pub fn unpack_int4_symmetric_u32(
    header: Int4GroupHeader,
    packed_words: &[u32],
    out_values: &mut [f32],
) -> Result<(), PackError> {
    let count = packed_words.len() * 8;
    if out_values.len() < count {
        return Err(PackError::OutputBufferTooSmall {
            required: count,
            actual: out_values.len(),
        });
    }
    let scale = f16_bits_to_f32(header.scale_f16);
    let mut w = 0;
    while w < packed_words.len() {
        let word = packed_words[w];
        let base = w * 8;
        let mut lane = 0;
        while lane < 8 {
            let nibble = ((word >> (lane * 4)) & 0x0F) as i32;
            let q = nibble - 8;
            out_values[base + lane] = ftz_canonical_f32((q as f32) * scale);
            lane += 1;
        }
        w += 1;
    }
    Ok(())
}

#[must_use]
pub fn pack_int4_asymmetric_u32(
    input: &[f32],
    out_words: &mut [u32],
) -> Result<Int4GroupHeader, PackError> {
    if input.is_empty() || (input.len() & 7) != 0 {
        return Err(PackError::InvalidGroupSize(input.len()));
    }
    let words_needed = input.len() / 8;
    if out_words.len() < words_needed {
        return Err(PackError::OutputBufferTooSmall {
            required: words_needed,
            actual: out_words.len(),
        });
    }

    let first = ftz_canonical_f32(input[0]);
    if !first.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let mut min_v = first;
    let mut max_v = first;
    let mut i = 1;
    while i < input.len() {
        let v = ftz_canonical_f32(input[i]);
        if !v.is_finite() {
            return Err(PackError::NonFiniteInput { index: i });
        }
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
        i += 1;
    }

    let zero_point_f16 = f32_to_f16_bits(min_v);
    let zero_point = f16_bits_to_f32(zero_point_f16);
    if !zero_point.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let span = max_v - zero_point;
    if !span.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let scale_f16 = f32_to_f16_bits(if span > 0.0 { span / 15.0 } else { 0.0 });
    let scale = f16_bits_to_f32(scale_f16);
    if !scale.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let inv_scale = if scale > 0.0 { 1.0 / scale } else { 0.0 };

    let mut w = 0;
    while w < words_needed {
        let mut word = 0u32;
        let base = w * 8;
        let mut lane = 0;
        while lane < 8 {
            let v = ftz_canonical_f32(input[base + lane]);
            let q = round_clamp_i32((v - zero_point) * inv_scale, 0, 15) as u32;
            word |= (q & 0x0F) << (lane * 4);
            lane += 1;
        }
        out_words[w] = word;
        w += 1;
    }

    Ok(Int4GroupHeader {
        scale_f16,
        zero_point_f16,
    })
}

#[must_use]
pub fn unpack_int4_asymmetric_u32(
    header: Int4GroupHeader,
    packed_words: &[u32],
    out_values: &mut [f32],
) -> Result<(), PackError> {
    let count = packed_words.len() * 8;
    if out_values.len() < count {
        return Err(PackError::OutputBufferTooSmall {
            required: count,
            actual: out_values.len(),
        });
    }
    let scale = f16_bits_to_f32(header.scale_f16);
    let zero_point = f16_bits_to_f32(header.zero_point_f16);
    let mut w = 0;
    while w < packed_words.len() {
        let word = packed_words[w];
        let base = w * 8;
        let mut lane = 0;
        while lane < 8 {
            let q = ((word >> (lane * 4)) & 0x0F) as f32;
            out_values[base + lane] = ftz_canonical_f32(zero_point + q * scale);
            lane += 1;
        }
        w += 1;
    }
    Ok(())
}

#[must_use]
pub fn pack_int8_symmetric_u32(
    input: &[f32],
    out_words: &mut [u32],
) -> Result<Int8GroupHeader, PackError> {
    if input.is_empty() || (input.len() & 3) != 0 {
        return Err(PackError::InvalidGroupSize(input.len()));
    }
    let words_needed = input.len() / 4;
    if out_words.len() < words_needed {
        return Err(PackError::OutputBufferTooSmall {
            required: words_needed,
            actual: out_words.len(),
        });
    }

    let mut max_abs = 0.0f32;
    let mut i = 0;
    while i < input.len() {
        let v = ftz_canonical_f32(input[i]);
        if !v.is_finite() {
            return Err(PackError::NonFiniteInput { index: i });
        }
        let a = f32::from_bits(f32_abs_bits(v));
        if a > max_abs {
            max_abs = a;
        }
        i += 1;
    }

    let scale_f16 = f32_to_f16_bits(max_abs / 127.0);
    let scale = f16_bits_to_f32(scale_f16);
    if !scale.is_finite() {
        return Err(PackError::NonFiniteInput { index: 0 });
    }
    let inv_scale = if scale > 0.0 { 1.0 / scale } else { 0.0 };

    let mut w = 0;
    while w < words_needed {
        let base = w * 4;
        let q0 = (round_clamp_i32(ftz_canonical_f32(input[base]) * inv_scale, -127, 127) as i8) as u8;
        let q1 = (round_clamp_i32(ftz_canonical_f32(input[base + 1]) * inv_scale, -127, 127) as i8) as u8;
        let q2 = (round_clamp_i32(ftz_canonical_f32(input[base + 2]) * inv_scale, -127, 127) as i8) as u8;
        let q3 = (round_clamp_i32(ftz_canonical_f32(input[base + 3]) * inv_scale, -127, 127) as i8) as u8;
        out_words[w] = u32::from_le_bytes([q0, q1, q2, q3]);
        w += 1;
    }

    Ok(Int8GroupHeader {
        scale_f16,
        reserved: 0,
    })
}

#[must_use]
pub fn unpack_int8_symmetric_u32(
    header: Int8GroupHeader,
    packed_words: &[u32],
    out_values: &mut [f32],
) -> Result<(), PackError> {
    let count = packed_words.len() * 4;
    if out_values.len() < count {
        return Err(PackError::OutputBufferTooSmall {
            required: count,
            actual: out_values.len(),
        });
    }
    let scale = f16_bits_to_f32(header.scale_f16);
    let mut w = 0;
    while w < packed_words.len() {
        let bytes = packed_words[w].to_le_bytes();
        let base = w * 4;
        out_values[base] = ftz_canonical_f32(((bytes[0] as i8) as f32) * scale);
        out_values[base + 1] = ftz_canonical_f32(((bytes[1] as i8) as f32) * scale);
        out_values[base + 2] = ftz_canonical_f32(((bytes[2] as i8) as f32) * scale);
        out_values[base + 3] = ftz_canonical_f32(((bytes[3] as i8) as f32) * scale);
        w += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int4_and_int8_group_quantization_roundtrip() {
        let weights = [
            -7.0f32, -5.0, -3.0, -1.0, 0.0, 2.0, 4.0, 7.0,
            -6.0, -4.0, -2.0, 1.0, 3.0, 5.0, 6.0, 0.0,
        ];
        let mut packed4 = [0u32; 2];
        let Ok(h4) = pack_int4_symmetric_u32(&weights, &mut packed4) else {
            assert_eq!(0, 1);
            return;
        };
        let mut unpacked4 = [0.0f32; 16];
        assert_eq!(unpack_int4_symmetric_u32(h4, &packed4, &mut unpacked4), Ok(()));
        for i in 0..16 {
            assert!((unpacked4[i] - weights[i]).abs() < 0.05);
        }

        let kv = [
            0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0,
            8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0,
        ];
        let Ok(h4a) = pack_int4_asymmetric_u32(&kv, &mut packed4) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(unpack_int4_asymmetric_u32(h4a, &packed4, &mut unpacked4), Ok(()));
        for i in 0..16 {
            assert!((unpacked4[i] - kv[i]).abs() < 0.05);
        }

        let mut packed8 = [0u32; 4];
        let Ok(h8) = pack_int8_symmetric_u32(&weights, &mut packed8) else {
            assert_eq!(0, 1);
            return;
        };
        let mut unpacked8 = [0.0f32; 16];
        assert_eq!(unpack_int8_symmetric_u32(h8, &packed8, &mut unpacked8), Ok(()));
        for i in 0..16 {
            assert!((unpacked8[i] - weights[i]).abs() < 0.06);
        }
    }
}

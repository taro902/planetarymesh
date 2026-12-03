pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_TOTAL_WORDS: usize = SAB_TOTAL_BYTES / 4;
pub const CACHE_LINE_BYTES: usize = 128;
pub const CACHE_LINE_WORDS: usize = 32;

pub const CL13_BYTE_START: usize = 1_664;
pub const CL13_BYTE_END: usize = 1_791;
pub const CL13_WORD_START: usize = 416;
pub const CL13_WORD_END: usize = 447;
pub const SAB_CL13_MAGIC: u32 = 0x504D_4534;

pub const CL14_BYTE_START: usize = 1_792;
pub const CL14_BYTE_END: usize = 1_919;
pub const CL14_WORD_START: usize = 448;
pub const CL14_WORD_END: usize = 479;
pub const SAB_CL14_MAGIC: u32 = 0x504D_484E;

pub const CL15_BYTE_START: usize = 1_920;
pub const CL15_BYTE_END: usize = 2_047;
pub const CL15_WORD_START: usize = 480;
pub const CL15_WORD_END: usize = 511;
pub const SAB_CL15_MAGIC: u32 = 0x504D_544B;

pub const CL16_BYTE_START: usize = 2_048;
pub const CL16_BYTE_END: usize = 2_175;
pub const CL16_WORD_START: usize = 512;
pub const CL16_WORD_END: usize = 543;
pub const SAB_CL16_MAGIC: u32 = 0x504D_5051;

pub const CL17_CL31_FREE_START: usize = 2_176;
pub const CL17_CL31_FREE_END: usize = 4_095;
pub const CL17_CL31_FREE_BYTES: usize = 1_920;
pub const CL17_CL31_FREE_LINES: usize = 15;

pub const SPSC_BYTE_START: usize = 4_096;
pub const SPSC_BYTE_END: usize = 135_167;
pub const FLIGHT_RECORDER_BYTE_START: usize = 135_168;
pub const FLIGHT_RECORDER_BYTE_END: usize = 1_183_743;
pub const FLIGHT_RECORDER_BYTES: usize = 1_048_576;
pub const PLANE0_BYTE_START: usize = 1_183_744;
pub const PLANE1_BYTE_START: usize = 2_494_464;
pub const PLANE2_BYTE_START: usize = 3_805_184;

pub const SAB_EXT_VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SabExtError {
    InvalidCacheLineId,
    FieldIndexOutOfBounds,
    BufferTooSmall,
    InvalidMagicOrVersion,
    VerificationFailed,
}

#[repr(C, align(128))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCacheLineWords {
    pub words: [i32; CACHE_LINE_WORDS],
}

impl SabCacheLineWords {
    pub const fn zeroed(magic: u32, version: u32) -> Self {
        let mut words = [0i32; CACHE_LINE_WORDS];
        words[0] = magic as i32;
        words[1] = version as i32;
        Self { words }
    }
}

#[inline]
pub const fn cl_word_offset(cl_id: u32) -> Result<usize, SabExtError> {
    match cl_id {
        13 => Ok(CL13_WORD_START),
        14 => Ok(CL14_WORD_START),
        15 => Ok(CL15_WORD_START),
        16 => Ok(CL16_WORD_START),
        _ => Err(SabExtError::InvalidCacheLineId),
    }
}

#[inline]
pub const fn cl_expected_magic(cl_id: u32) -> Result<u32, SabExtError> {
    match cl_id {
        13 => Ok(SAB_CL13_MAGIC),
        14 => Ok(SAB_CL14_MAGIC),
        15 => Ok(SAB_CL15_MAGIC),
        16 => Ok(SAB_CL16_MAGIC),
        _ => Err(SabExtError::InvalidCacheLineId),
    }
}

#[inline]
pub const fn cl_word_index(cl_id: u32, field_idx: usize) -> Result<usize, SabExtError> {
    if field_idx >= CACHE_LINE_WORDS {
        return Err(SabExtError::FieldIndexOutOfBounds);
    }
    let base = match cl_word_offset(cl_id) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    Ok(base + field_idx)
}

pub fn write_cl_line(
    sab_words: &mut [i32],
    cl_id: u32,
    line: &SabCacheLineWords,
) -> Result<(), SabExtError> {
    let base = cl_word_offset(cl_id)?;
    let expected_magic = cl_expected_magic(cl_id)?;
    if sab_words.len() < base + CACHE_LINE_WORDS {
        return Err(SabExtError::BufferTooSmall);
    }
    if (line.words[0] as u32) != expected_magic || (line.words[1] as u32) != SAB_EXT_VERSION {
        return Err(SabExtError::InvalidMagicOrVersion);
    }
    let mut i = 0usize;
    while i < CACHE_LINE_WORDS {
        sab_words[base + i] = line.words[i];
        i += 1;
    }
    Ok(())
}

pub fn read_cl_line(sab_words: &[i32], cl_id: u32) -> Result<SabCacheLineWords, SabExtError> {
    let base = cl_word_offset(cl_id)?;
    let expected_magic = cl_expected_magic(cl_id)?;
    if sab_words.len() < base + CACHE_LINE_WORDS {
        return Err(SabExtError::BufferTooSmall);
    }
    let magic = sab_words[base] as u32;
    let version = sab_words[base + 1] as u32;
    if magic != expected_magic || version != SAB_EXT_VERSION {
        return Err(SabExtError::InvalidMagicOrVersion);
    }
    let mut words = [0i32; CACHE_LINE_WORDS];
    let mut i = 0usize;
    while i < CACHE_LINE_WORDS {
        words[i] = sab_words[base + i];
        i += 1;
    }
    Ok(SabCacheLineWords { words })
}

pub const fn verify_cl13_cl16_geometry() -> bool {
    CL13_BYTE_START == 1_664
        && CL13_BYTE_END == 1_791
        && CL14_BYTE_START == 1_792
        && CL14_BYTE_END == 1_919
        && CL15_BYTE_START == 1_920
        && CL15_BYTE_END == 2_047
        && CL16_BYTE_START == 2_048
        && CL16_BYTE_END == 2_175
        && CL13_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL14_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL15_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL16_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL17_CL31_FREE_START == 2_176
        && CL17_CL31_FREE_END == 4_095
        && (SPSC_BYTE_START - CL17_CL31_FREE_START) == CL17_CL31_FREE_BYTES
        && CL17_CL31_FREE_BYTES == 1_920
        && (FLIGHT_RECORDER_BYTE_END - FLIGHT_RECORDER_BYTE_START + 1) == FLIGHT_RECORDER_BYTES
        && (PLANE0_BYTE_START == FLIGHT_RECORDER_BYTE_END + 1)
        && (PLANE1_BYTE_START - PLANE0_BYTE_START) == (PLANE2_BYTE_START - PLANE1_BYTE_START)
        && (SAB_TOTAL_BYTES - PLANE2_BYTE_START) == (PLANE1_BYTE_START - PLANE0_BYTE_START)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), SabExtError> {
        if cond {
            Ok(())
        } else {
            Err(SabExtError::VerificationFailed)
        }
    }

    #[test]
    fn test_sab_cl13_cl16_isolation_and_alignment() -> Result<(), SabExtError> {
        ensure(verify_cl13_cl16_geometry())?;
        ensure(core::mem::size_of::<SabCacheLineWords>() == CACHE_LINE_BYTES)?;
        ensure(core::mem::align_of::<SabCacheLineWords>() == CACHE_LINE_BYTES)?;

        let mut sab = [0i32; 544];
        let mut c13 = SabCacheLineWords::zeroed(SAB_CL13_MAGIC, SAB_EXT_VERSION);
        c13.words[2] = 8;
        let mut c14 = SabCacheLineWords::zeroed(SAB_CL14_MAGIC, SAB_EXT_VERSION);
        c14.words[2] = 10;
        let mut c15 = SabCacheLineWords::zeroed(SAB_CL15_MAGIC, SAB_EXT_VERSION);
        c15.words[2] = 5;
        let mut c16 = SabCacheLineWords::zeroed(SAB_CL16_MAGIC, SAB_EXT_VERSION);
        c16.words[2] = 1;

        write_cl_line(&mut sab, 13, &c13)?;
        write_cl_line(&mut sab, 14, &c14)?;
        write_cl_line(&mut sab, 15, &c15)?;
        write_cl_line(&mut sab, 16, &c16)?;

        ensure(read_cl_line(&sab, 13)? == c13)?;
        ensure(read_cl_line(&sab, 14)? == c14)?;
        ensure(read_cl_line(&sab, 15)? == c15)?;
        ensure(read_cl_line(&sab, 16)? == c16)?;
        ensure(cl_word_index(13, 31)? == 447)?;
        ensure(cl_word_index(16, 31)? == 543)?;
        ensure(cl_word_index(17, 0) == Err(SabExtError::InvalidCacheLineId))
    }
}
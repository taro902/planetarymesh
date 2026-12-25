pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_TOTAL_WORDS: usize = SAB_TOTAL_BYTES / 4;
pub const CACHE_LINE_BYTES: usize = 128;
pub const CACHE_LINE_WORDS: usize = 32;
pub const SAB_CL17_CL24_VERSION: u32 = 1;

pub const CL0_CL16_BYTE_START: usize = 0;
pub const CL0_CL16_BYTE_END: usize = 2_175;
pub const CL17_CL24_LINE_COUNT: usize = 8;
pub const CL17_CL24_TOTAL_BYTES: usize = CL17_CL24_LINE_COUNT * CACHE_LINE_BYTES;
pub const CL17_24_PAYLOAD_WORDS: usize = 20;
pub const CL17_24_CHECKSUM_WORD_IDX: usize = 22;

pub const FNV1A_OFFSET_BASIS: u32 = 0x811C_9DC5;
pub const FNV1A_PRIME: u32 = 0x0100_0193;

pub const CL17_BYTE_START: usize = 2_176;
pub const CL17_BYTE_END: usize = 2_303;
pub const CL17_WORD_START: usize = 544;
pub const CL17_WORD_END: usize = 575;
pub const SAB_CL17_MAGIC: u32 = 0x504D_4D4C;

pub const CL18_BYTE_START: usize = 2_304;
pub const CL18_BYTE_END: usize = 2_431;
pub const CL18_WORD_START: usize = 576;
pub const CL18_WORD_END: usize = 607;
pub const SAB_CL18_MAGIC: u32 = 0x504D_4750;

pub const CL19_BYTE_START: usize = 2_432;
pub const CL19_BYTE_END: usize = 2_559;
pub const CL19_WORD_START: usize = 608;
pub const CL19_WORD_END: usize = 639;
pub const SAB_CL19_MAGIC: u32 = 0x504D_4547;

pub const CL20_BYTE_START: usize = 2_560;
pub const CL20_BYTE_END: usize = 2_687;
pub const CL20_WORD_START: usize = 640;
pub const CL20_WORD_END: usize = 671;
pub const SAB_CL20_MAGIC: u32 = 0x504D_4653;

pub const CL21_BYTE_START: usize = 2_688;
pub const CL21_BYTE_END: usize = 2_815;
pub const CL21_WORD_START: usize = 672;
pub const CL21_WORD_END: usize = 703;
pub const SAB_CL21_MAGIC: u32 = 0x504D_4453;

pub const CL22_BYTE_START: usize = 2_816;
pub const CL22_BYTE_END: usize = 2_943;
pub const CL22_WORD_START: usize = 704;
pub const CL22_WORD_END: usize = 735;
pub const SAB_CL22_MAGIC: u32 = 0x504D_524C;

pub const CL23_BYTE_START: usize = 2_944;
pub const CL23_BYTE_END: usize = 3_071;
pub const CL23_WORD_START: usize = 736;
pub const CL23_WORD_END: usize = 767;
pub const SAB_CL23_MAGIC: u32 = 0x504D_4C46;

pub const CL24_BYTE_START: usize = 3_072;
pub const CL24_BYTE_END: usize = 3_199;
pub const CL24_WORD_START: usize = 768;
pub const CL24_WORD_END: usize = 799;
pub const SAB_CL24_MAGIC: u32 = 0x504D_4C50;

pub const CL25_CL31_FREE_START: usize = 3_200;
pub const CL25_CL31_FREE_END: usize = 4_095;
pub const CL25_CL31_FREE_BYTES: usize = 896;
pub const CL25_CL31_FREE_LINES: usize = 7;

pub const SPSC_BYTE_START: usize = 4_096;
pub const SPSC_BYTE_END: usize = 135_167;
pub const FLIGHT_RECORDER_BYTE_START: usize = 135_168;
pub const FLIGHT_RECORDER_BYTE_END: usize = 1_183_743;
pub const PLANE0_BYTE_START: usize = 1_183_744;
pub const PLANE1_BYTE_START: usize = 2_494_464;
pub const PLANE2_BYTE_START: usize = 3_805_184;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SabExt17Error {
    InvalidCacheLineId,
    FieldIndexOutOfBounds,
    BufferTooSmall,
    InvalidMagicOrVersion,
    ChecksumMismatch,
    VerificationFailed,
}

#[repr(C, align(128))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl17To24Line {
    pub words: [i32; 32],
}

#[repr(C, align(128))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl17To24Block {
    pub lines: [SabCl17To24Line; 8],
}

const _: () = {
    assert!(core::mem::size_of::<SabCl17To24Line>() == CACHE_LINE_BYTES);
    assert!(core::mem::align_of::<SabCl17To24Line>() == CACHE_LINE_BYTES);
    assert!(core::mem::size_of::<SabCl17To24Block>() == 1_024);
    assert!(core::mem::align_of::<SabCl17To24Block>() == CACHE_LINE_BYTES);
    assert!(CL17_BYTE_START == 2_176);
    assert!(CL17_BYTE_END == 2_303);
    assert!(CL18_BYTE_START == 2_304);
    assert!(CL18_BYTE_END == 2_431);
    assert!(CL19_BYTE_START == 2_432);
    assert!(CL19_BYTE_END == 2_559);
    assert!(CL20_BYTE_START == 2_560);
    assert!(CL20_BYTE_END == 2_687);
    assert!(CL21_BYTE_START == 2_688);
    assert!(CL21_BYTE_END == 2_815);
    assert!(CL22_BYTE_START == 2_816);
    assert!(CL22_BYTE_END == 2_943);
    assert!(CL23_BYTE_START == 2_944);
    assert!(CL23_BYTE_END == 3_071);
    assert!(CL24_BYTE_START == 3_072);
    assert!(CL24_BYTE_END == 3_199);
    assert!(CL24_BYTE_END + 1 == 3_200);
    assert!(CL25_CL31_FREE_START == 3_200);
    assert!(CL25_CL31_FREE_END == 4_095);
    assert!(CL25_CL31_FREE_END - CL25_CL31_FREE_START + 1 == CL25_CL31_FREE_BYTES);
    assert!(CL25_CL31_FREE_BYTES == 896);
    assert!(CL25_CL31_FREE_LINES * CACHE_LINE_BYTES == CL25_CL31_FREE_BYTES);
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(CL0_CL16_BYTE_END < CL17_BYTE_START);
    assert!(CL24_BYTE_END < CL25_CL31_FREE_START);
    assert!(CL25_CL31_FREE_END < SPSC_BYTE_START);
    assert!(SPSC_BYTE_END < FLIGHT_RECORDER_BYTE_START);
    assert!(FLIGHT_RECORDER_BYTE_END < PLANE0_BYTE_START);
    assert!(PLANE0_BYTE_START < PLANE1_BYTE_START);
    assert!(PLANE1_BYTE_START < PLANE2_BYTE_START);
    assert!(PLANE2_BYTE_START < SAB_TOTAL_BYTES);
};

#[inline]
pub fn fnv1a_words(words: &[i32]) -> u32 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let mut i = 0usize;
    while i < words.len() {
        let bytes = words[i].to_le_bytes();
        let mut b = 0usize;
        while b < bytes.len() {
            hash ^= bytes[b] as u32;
            hash = hash.wrapping_mul(FNV1A_PRIME);
            b += 1;
        }
        i += 1;
    }
    hash
}

#[inline]
pub const fn cl17_24_word_offset(cl_id: u32) -> Result<usize, SabExt17Error> {
    match cl_id {
        17 => Ok(CL17_WORD_START),
        18 => Ok(CL18_WORD_START),
        19 => Ok(CL19_WORD_START),
        20 => Ok(CL20_WORD_START),
        21 => Ok(CL21_WORD_START),
        22 => Ok(CL22_WORD_START),
        23 => Ok(CL23_WORD_START),
        24 => Ok(CL24_WORD_START),
        _ => Err(SabExt17Error::InvalidCacheLineId),
    }
}

#[inline]
pub const fn cl17_24_expected_magic(cl_id: u32) -> Result<u32, SabExt17Error> {
    match cl_id {
        17 => Ok(SAB_CL17_MAGIC),
        18 => Ok(SAB_CL18_MAGIC),
        19 => Ok(SAB_CL19_MAGIC),
        20 => Ok(SAB_CL20_MAGIC),
        21 => Ok(SAB_CL21_MAGIC),
        22 => Ok(SAB_CL22_MAGIC),
        23 => Ok(SAB_CL23_MAGIC),
        24 => Ok(SAB_CL24_MAGIC),
        _ => Err(SabExt17Error::InvalidCacheLineId),
    }
}

#[inline]
pub const fn cl17_24_word_index(cl_id: u32, field_idx: usize) -> Result<usize, SabExt17Error> {
    if field_idx >= CACHE_LINE_WORDS {
        return Err(SabExt17Error::FieldIndexOutOfBounds);
    }
    let base = match cl17_24_word_offset(cl_id) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    Ok(base + field_idx)
}

impl SabCl17To24Line {
    pub const fn new_with_checksum(magic: u32, version: u32, payload: [i32; 20]) -> Self {
        let mut words = [0i32; 32];
        words[0] = magic as i32;
        words[1] = version as i32;
        let mut i = 0usize;
        while i < CL17_24_PAYLOAD_WORDS {
            words[2 + i] = payload[i];
            i += 1;
        }
        let mut hash = FNV1A_OFFSET_BASIS;
        let mut w = 0usize;
        while w < CL17_24_CHECKSUM_WORD_IDX {
            let bytes = words[w].to_le_bytes();
            let mut b = 0usize;
            while b < 4 {
                hash ^= bytes[b] as u32;
                hash = hash.wrapping_mul(FNV1A_PRIME);
                b += 1;
            }
            w += 1;
        }
        words[CL17_24_CHECKSUM_WORD_IDX] = hash as i32;
        Self { words }
    }
}

pub fn write_cl17_24_line(
    sab_words: &mut [i32],
    cl_id: u32,
    line: &SabCl17To24Line,
) -> Result<(), SabExt17Error> {
    let base = cl17_24_word_offset(cl_id)?;
    let expected_magic = cl17_24_expected_magic(cl_id)?;
    if sab_words.len() < base + CACHE_LINE_WORDS {
        return Err(SabExt17Error::BufferTooSmall);
    }
    if (line.words[0] as u32) != expected_magic || (line.words[1] as u32) != SAB_CL17_CL24_VERSION {
        return Err(SabExt17Error::InvalidMagicOrVersion);
    }
    let mut i = 0usize;
    while i < CACHE_LINE_WORDS {
        sab_words[base + i] = line.words[i];
        i += 1;
    }
    Ok(())
}

pub fn read_cl17_24_line(sab_words: &[i32], cl_id: u32) -> Result<SabCl17To24Line, SabExt17Error> {
    let base = cl17_24_word_offset(cl_id)?;
    let expected_magic = cl17_24_expected_magic(cl_id)?;
    if sab_words.len() < base + CACHE_LINE_WORDS {
        return Err(SabExt17Error::BufferTooSmall);
    }
    let magic = sab_words[base] as u32;
    let version = sab_words[base + 1] as u32;
    if magic != expected_magic || version != SAB_CL17_CL24_VERSION {
        return Err(SabExt17Error::InvalidMagicOrVersion);
    }
    let mut words = [0i32; 32];
    let mut i = 0usize;
    while i < CACHE_LINE_WORDS {
        words[i] = sab_words[base + i];
        i += 1;
    }
    let expected_checksum = fnv1a_words(&words[0..CL17_24_CHECKSUM_WORD_IDX]);
    let actual_checksum = words[CL17_24_CHECKSUM_WORD_IDX] as u32;
    if actual_checksum != expected_checksum {
        return Err(SabExt17Error::ChecksumMismatch);
    }
    Ok(SabCl17To24Line { words })
}

pub const fn verify_cl17_cl24_geometry() -> bool {
    const {
        assert!(core::mem::size_of::<SabCl17To24Line>() == 128);
        assert!(core::mem::align_of::<SabCl17To24Line>() == 128);
        assert!(core::mem::size_of::<SabCl17To24Block>() == 1_024);
        assert!(CL17_BYTE_START == 2_176);
        assert!(CL24_BYTE_END == 3_199);
        assert!(CL24_BYTE_END + 1 == 3_200);
        assert!(CL25_CL31_FREE_BYTES == 896);
        assert!(SAB_TOTAL_BYTES == 5_115_904);
    }
    CL17_BYTE_START == 2_176
        && CL17_BYTE_END == 2_303
        && CL18_BYTE_START == 2_304
        && CL18_BYTE_END == 2_431
        && CL19_BYTE_START == 2_432
        && CL19_BYTE_END == 2_559
        && CL20_BYTE_START == 2_560
        && CL20_BYTE_END == 2_687
        && CL21_BYTE_START == 2_688
        && CL21_BYTE_END == 2_815
        && CL22_BYTE_START == 2_816
        && CL22_BYTE_END == 2_943
        && CL23_BYTE_START == 2_944
        && CL23_BYTE_END == 3_071
        && CL24_BYTE_START == 3_072
        && CL24_BYTE_END == 3_199
        && CL17_BYTE_START == CL0_CL16_BYTE_END + 1
        && CL17_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL18_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL19_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL20_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL21_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL22_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL23_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL24_BYTE_START.is_multiple_of(CACHE_LINE_BYTES)
        && CL17_WORD_START * 4 == CL17_BYTE_START
        && CL17_WORD_END * 4 + 3 == CL17_BYTE_END
        && CL18_WORD_START * 4 == CL18_BYTE_START
        && CL18_WORD_END * 4 + 3 == CL18_BYTE_END
        && CL19_WORD_START * 4 == CL19_BYTE_START
        && CL19_WORD_END * 4 + 3 == CL19_BYTE_END
        && CL20_WORD_START * 4 == CL20_BYTE_START
        && CL20_WORD_END * 4 + 3 == CL20_BYTE_END
        && CL21_WORD_START * 4 == CL21_BYTE_START
        && CL21_WORD_END * 4 + 3 == CL21_BYTE_END
        && CL22_WORD_START * 4 == CL22_BYTE_START
        && CL22_WORD_END * 4 + 3 == CL22_BYTE_END
        && CL23_WORD_START * 4 == CL23_BYTE_START
        && CL23_WORD_END * 4 + 3 == CL23_BYTE_END
        && CL24_WORD_START * 4 == CL24_BYTE_START
        && CL24_WORD_END * 4 + 3 == CL24_BYTE_END
        && CL17_CL24_TOTAL_BYTES == CL24_BYTE_END - CL17_BYTE_START + 1
        && CL25_CL31_FREE_START == CL24_BYTE_END + 1
        && CL25_CL31_FREE_END == 4_095
        && (SPSC_BYTE_START - CL25_CL31_FREE_START) == CL25_CL31_FREE_BYTES
        && CL25_CL31_FREE_BYTES == 896
        && CL25_CL31_FREE_LINES == 7
        && CL25_CL31_FREE_END < SPSC_BYTE_START
        && SPSC_BYTE_START == 4_096
        && SPSC_BYTE_END == 135_167
        && FLIGHT_RECORDER_BYTE_START == SPSC_BYTE_END + 1
        && FLIGHT_RECORDER_BYTE_END == 1_183_743
        && PLANE0_BYTE_START == FLIGHT_RECORDER_BYTE_END + 1
        && (PLANE1_BYTE_START - PLANE0_BYTE_START) == (PLANE2_BYTE_START - PLANE1_BYTE_START)
        && (SAB_TOTAL_BYTES - PLANE2_BYTE_START) == (PLANE1_BYTE_START - PLANE0_BYTE_START)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), SabExt17Error> {
        if cond {
            Ok(())
        } else {
            Err(SabExt17Error::VerificationFailed)
        }
    }

    #[test]
    fn test_sab_cl17_cl24_geometry() -> Result<(), SabExt17Error> {
        ensure(verify_cl17_cl24_geometry())?;
        ensure(core::mem::size_of::<SabCl17To24Line>() == CACHE_LINE_BYTES)?;
        ensure(core::mem::align_of::<SabCl17To24Line>() == CACHE_LINE_BYTES)?;
        ensure(core::mem::size_of::<SabCl17To24Block>() == 1_024)?;
        ensure(cl17_24_word_index(17, 0)? == 544)?;
        ensure(cl17_24_word_index(17, 31)? == 575)?;
        ensure(cl17_24_word_index(24, 0)? == 768)?;
        ensure(cl17_24_word_index(24, 31)? == 799)?;
        ensure(cl17_24_word_index(17, 32) == Err(SabExt17Error::FieldIndexOutOfBounds))
    }

    #[test]
    fn test_sab_cl17_cl24_roundtrip() -> Result<(), SabExt17Error> {
        let mut sab = [0i32; 800];
        let mut block = SabCl17To24Block {
            lines: [SabCl17To24Line { words: [0i32; 32] }; 8],
        };
        let mut idx = 0u32;
        while idx < 8 {
            let cl_id = 17 + idx;
            let magic = cl17_24_expected_magic(cl_id)?;
            let mut payload = [0i32; 20];
            let mut p = 0usize;
            while p < 20 {
                payload[p] = ((cl_id as i32) * 100) + (p as i32);
                p += 1;
            }
            let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, payload);
            ensure(
                (line.words[CL17_24_CHECKSUM_WORD_IDX] as u32)
                    == fnv1a_words(&line.words[0..CL17_24_CHECKSUM_WORD_IDX]),
            )?;
            let mut z = 23usize;
            while z < CACHE_LINE_WORDS {
                ensure(line.words[z] == 0)?;
                z += 1;
            }
            block.lines[idx as usize] = line;
            write_cl17_24_line(&mut sab, cl_id, &line)?;
            idx += 1;
        }
        let mut r = 0u32;
        while r < 8 {
            let cl_id = 17 + r;
            let read_back = read_cl17_24_line(&sab, cl_id)?;
            ensure(read_back == block.lines[r as usize])?;
            r += 1;
        }
        Ok(())
    }

    #[test]
    fn test_sab_cl17_cl24_checksum_corruption_rejected() -> Result<(), SabExt17Error> {
        let mut sab = [0i32; 800];
        let payload = [42i32; 20];
        let line =
            SabCl17To24Line::new_with_checksum(SAB_CL19_MAGIC, SAB_CL17_CL24_VERSION, payload);
        write_cl17_24_line(&mut sab, 19, &line)?;
        let corrupt_idx = cl17_24_word_index(19, 5)?;
        sab[corrupt_idx] ^= 1;
        ensure(read_cl17_24_line(&sab, 19) == Err(SabExt17Error::ChecksumMismatch))?;
        sab[corrupt_idx] ^= 1;
        ensure(read_cl17_24_line(&sab, 19)? == line)?;
        let csum_idx = cl17_24_word_index(19, CL17_24_CHECKSUM_WORD_IDX)?;
        sab[csum_idx] ^= 0x00FF;
        ensure(read_cl17_24_line(&sab, 19) == Err(SabExt17Error::ChecksumMismatch))
    }

    #[test]
    fn test_sab_cl17_cl24_magic_and_version_mismatch_rejected() -> Result<(), SabExt17Error> {
        let mut sab = [0i32; 800];
        let payload = [7i32; 20];
        let wrong_magic_line =
            SabCl17To24Line::new_with_checksum(SAB_CL18_MAGIC, SAB_CL17_CL24_VERSION, payload);
        ensure(
            write_cl17_24_line(&mut sab, 17, &wrong_magic_line)
                == Err(SabExt17Error::InvalidMagicOrVersion),
        )?;
        let valid_line =
            SabCl17To24Line::new_with_checksum(SAB_CL20_MAGIC, SAB_CL17_CL24_VERSION, payload);
        write_cl17_24_line(&mut sab, 20, &valid_line)?;
        let ver_idx = cl17_24_word_index(20, 1)?;
        sab[ver_idx] = 2;
        ensure(read_cl17_24_line(&sab, 20) == Err(SabExt17Error::InvalidMagicOrVersion))?;
        sab[ver_idx] = SAB_CL17_CL24_VERSION as i32;
        let magic_idx = cl17_24_word_index(20, 0)?;
        sab[magic_idx] = SAB_CL21_MAGIC as i32;
        ensure(read_cl17_24_line(&sab, 20) == Err(SabExt17Error::InvalidMagicOrVersion))
    }

    #[test]
    fn test_sab_cl17_cl24_out_of_range_and_short_buffer() -> Result<(), SabExt17Error> {
        let mut sab = [0i32; 800];
        let line =
            SabCl17To24Line::new_with_checksum(SAB_CL17_MAGIC, SAB_CL17_CL24_VERSION, [0i32; 20]);
        ensure(cl17_24_word_offset(16) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(cl17_24_word_offset(25) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(cl17_24_expected_magic(16) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(cl17_24_expected_magic(25) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(write_cl17_24_line(&mut sab, 16, &line) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(write_cl17_24_line(&mut sab, 25, &line) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(read_cl17_24_line(&sab, 16) == Err(SabExt17Error::InvalidCacheLineId))?;
        ensure(read_cl17_24_line(&sab, 25) == Err(SabExt17Error::InvalidCacheLineId))?;
        let mut short = [0i32; 575];
        ensure(write_cl17_24_line(&mut short, 17, &line) == Err(SabExt17Error::BufferTooSmall))?;
        ensure(read_cl17_24_line(&short, 17) == Err(SabExt17Error::BufferTooSmall))
    }

    #[test]
    fn prop_cl17_cl24_exhaustive_every_single_bit_flip_detected() -> Result<(), SabExt17Error> {
        let mut rng = 0xC117_2400_9876_5432u64;
        let mut next_i32 = || {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as i32
        };
        let mut sab = [0i32; 800];
        let mut flips_checked = 0usize;
        for cl_id in 17u32..=24u32 {
            let magic = cl17_24_expected_magic(cl_id)?;
            let mut payload = [0i32; CL17_24_PAYLOAD_WORDS];
            for slot in &mut payload {
                *slot = next_i32();
            }
            let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, payload);
            write_cl17_24_line(&mut sab, cl_id, &line)?;
            ensure(read_cl17_24_line(&sab, cl_id)? == line)?;

            for word_off in 0..=CL17_24_CHECKSUM_WORD_IDX {
                let idx = cl17_24_word_index(cl_id, word_off)?;
                for bit in 0..32u32 {
                    let mask = 1i32 << bit;
                    sab[idx] ^= mask;
                    let res = read_cl17_24_line(&sab, cl_id);
                    if word_off < 2 {
                        ensure(res == Err(SabExt17Error::InvalidMagicOrVersion))?;
                    } else {
                        ensure(res == Err(SabExt17Error::ChecksumMismatch))?;
                    }
                    sab[idx] ^= mask;
                    flips_checked += 1;
                }
            }
            ensure(read_cl17_24_line(&sab, cl_id)? == line)?;
        }
        ensure(flips_checked == 8 * 23 * 32)
    }

    #[test]
    fn prop_cl17_cl24_padding_isolation_and_line_cross_talk() -> Result<(), SabExt17Error> {
        let mut sab = [0i32; 800];
        let mut expected = [SabCl17To24Line { words: [0i32; 32] }; 8];
        for cl_id in 17u32..=24u32 {
            let magic = cl17_24_expected_magic(cl_id)?;
            let line = SabCl17To24Line::new_with_checksum(
                magic,
                SAB_CL17_CL24_VERSION,
                [cl_id as i32 * 17; 20],
            );
            expected[(cl_id - 17) as usize] = line;
            write_cl17_24_line(&mut sab, cl_id, &line)?;
        }
        for cl_id in 17u32..=24u32 {
            ensure(read_cl17_24_line(&sab, cl_id)? == expected[(cl_id - 17) as usize])?;
        }
        let pad_idx = cl17_24_word_index(21, 31)?;
        sab[pad_idx] = i32::MIN;
        let read_back = read_cl17_24_line(&sab, 21)?;
        ensure(read_back.words[31] == i32::MIN)?;
        ensure(read_cl17_24_line(&sab, 20)? == expected[3])?;
        ensure(read_cl17_24_line(&sab, 22)? == expected[5])
    }
}

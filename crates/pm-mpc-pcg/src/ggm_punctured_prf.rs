use crate::{
    Fp61, Fp61Ext2, PCG_BLOCK_SIZE, PCG_GGM_DEPTH, PCG_PUNCTURED_KEY_BYTES, PcgMpcError,
};

const BLAKE3_IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const MSG_PERMUTATION: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

const FLAG_CHUNK_START: u32 = 1;
const FLAG_CHUNK_END: u32 = 2;
const FLAG_ROOT: u32 = 8;

#[inline]
fn g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

#[inline]
fn blake3_round(state: &mut [u32; 16], m: &[u32; 16]) {
    g(state, 0, 4, 8, 12, m[0], m[1]);
    g(state, 1, 5, 9, 13, m[2], m[3]);
    g(state, 2, 6, 10, 14, m[4], m[5]);
    g(state, 3, 7, 11, 15, m[6], m[7]);
    g(state, 0, 5, 10, 15, m[8], m[9]);
    g(state, 1, 6, 11, 12, m[10], m[11]);
    g(state, 2, 7, 8, 13, m[12], m[13]);
    g(state, 3, 4, 9, 14, m[14], m[15]);
}

#[inline]
fn permute_msg(m: &[u32; 16]) -> [u32; 16] {
    let mut out = [0u32; 16];
    let mut i = 0usize;
    while i < 16 {
        out[i] = m[MSG_PERMUTATION[i]];
        i += 1;
    }
    out
}

pub fn blake3_compress(
    cv: &[u32; 8],
    block_words: &[u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
) -> [u32; 16] {
    let mut state = [
        cv[0],
        cv[1],
        cv[2],
        cv[3],
        cv[4],
        cv[5],
        cv[6],
        cv[7],
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut m = *block_words;
    let mut r = 0usize;
    while r < 7 {
        blake3_round(&mut state, &m);
        if r < 6 {
            m = permute_msg(&m);
        }
        r += 1;
    }
    let mut i = 0usize;
    while i < 8 {
        state[i] ^= state[i + 8];
        state[i + 8] ^= cv[i];
        i += 1;
    }
    state
}

#[inline]
fn words_from_block_bytes(block: &[u8; 64]) -> [u32; 16] {
    let mut words = [0u32; 16];
    let mut i = 0usize;
    while i < 16 {
        let o = i * 4;
        words[i] = u32::from_le_bytes([block[o], block[o + 1], block[o + 2], block[o + 3]]);
        i += 1;
    }
    words
}

#[inline]
fn bytes32_from_words(words: &[u32; 16]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut i = 0usize;
    while i < 8 {
        let b = words[i].to_le_bytes();
        let o = i * 4;
        out[o] = b[0];
        out[o + 1] = b[1];
        out[o + 2] = b[2];
        out[o + 3] = b[3];
        i += 1;
    }
    out
}

pub fn blake3_hash_32(input: &[u8]) -> [u8; 32] {
    if input.is_empty() {
        let st = blake3_compress(
            &BLAKE3_IV,
            &[0u32; 16],
            0,
            0,
            FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
        );
        return bytes32_from_words(&st);
    }
    let mut cv = BLAKE3_IV;
    let mut offset = 0usize;
    let mut block_idx = 0u64;
    let total = input.len();
    loop {
        let rem = total - offset;
        let take = if rem > 64 { 64 } else { rem };
        let is_first = offset == 0;
        let is_last = offset + take == total;
        let mut block = [0u8; 64];
        let mut j = 0usize;
        while j < take {
            block[j] = input[offset + j];
            j += 1;
        }
        let words = words_from_block_bytes(&block);
        let mut flags = 0u32;
        if is_first {
            flags |= FLAG_CHUNK_START;
        }
        if is_last {
            flags |= FLAG_CHUNK_END | FLAG_ROOT;
        }
        let st = blake3_compress(&cv, &words, block_idx >> 4, take as u32, flags);
        if is_last {
            return bytes32_from_words(&st);
        }
        let mut k = 0usize;
        while k < 8 {
            cv[k] = st[k];
            k += 1;
        }
        offset += take;
        block_idx += 1;
    }
}

pub fn blake3_128_prg_split(seed: &[u8; 16], block_id: u16, level: u8) -> ([u8; 16], [u8; 16]) {
    let mut block = [0u8; 64];
    let mut i = 0usize;
    while i < 16 {
        block[i] = seed[i];
        i += 1;
    }
    block[16] = b'G';
    block[17] = b'G';
    block[18] = b'M';
    block[19] = b'2';
    let bid = block_id.to_le_bytes();
    block[20] = bid[0];
    block[21] = bid[1];
    block[22] = level;
    block[23] = PCG_GGM_DEPTH as u8;
    let words = words_from_block_bytes(&block);
    let st = blake3_compress(
        &BLAKE3_IV,
        &words,
        0,
        24,
        FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
    );
    let raw = bytes32_from_words(&st);
    let mut left = [0u8; 16];
    let mut right = [0u8; 16];
    let mut j = 0usize;
    while j < 16 {
        left[j] = raw[j];
        right[j] = raw[16 + j];
        j += 1;
    }
    (left, right)
}

#[inline]
pub const fn ggm_path_bit(leaf_index: u16, level: usize) -> Result<u8, PcgMpcError> {
    if (leaf_index as usize) >= PCG_BLOCK_SIZE || level >= PCG_GGM_DEPTH {
        return Err(PcgMpcError::IndexOutOfBounds);
    }
    let shift = (PCG_GGM_DEPTH - 1) - level;
    Ok(((leaf_index >> shift) & 1) as u8)
}

#[inline]
pub const fn ggm_first_diff_level(a: u16, b: u16) -> Result<Option<usize>, PcgMpcError> {
    if (a as usize) >= PCG_BLOCK_SIZE || (b as usize) >= PCG_BLOCK_SIZE {
        return Err(PcgMpcError::IndexOutOfBounds);
    }
    if a == b {
        return Ok(None);
    }
    let mut level = 0usize;
    while level < PCG_GGM_DEPTH {
        let shift = (PCG_GGM_DEPTH - 1) - level;
        if ((a >> shift) & 1) != ((b >> shift) & 1) {
            return Ok(Some(level));
        }
        level += 1;
    }
    Ok(None)
}

#[inline]
pub const fn leaf_seed_to_fp61(leaf: &[u8; 16]) -> Fp61 {
    let w = u64::from_le_bytes([
        leaf[0], leaf[1], leaf[2], leaf[3], leaf[4], leaf[5], leaf[6], leaf[7],
    ]);
    Fp61::from_u64_reduced(w)
}

#[inline]
pub const fn leaf_seed_to_ext2(leaf: &[u8; 16]) -> Fp61Ext2 {
    let w0 = u64::from_le_bytes([
        leaf[0], leaf[1], leaf[2], leaf[3], leaf[4], leaf[5], leaf[6], leaf[7],
    ]);
    let w1 = u64::from_le_bytes([
        leaf[8], leaf[9], leaf[10], leaf[11], leaf[12], leaf[13], leaf[14], leaf[15],
    ]);
    Fp61Ext2::new(Fp61::from_u64_reduced(w0), Fp61::from_u64_reduced(w1))
}

#[inline]
fn ct_select_seed16(bit: u8, when_zero: [u8; 16], when_one: [u8; 16]) -> [u8; 16] {
    let mask = core::hint::black_box(0u8.wrapping_sub(bit & 1));
    let nmask = !mask;
    let mut out = [0u8; 16];
    let mut i = 0usize;
    while i < 16 {
        out[i] = (when_zero[i] & nmask) | (when_one[i] & mask);
        i += 1;
    }
    out
}

#[inline]
fn ct_select_usize(bit: u8, when_zero: usize, when_one: usize) -> usize {
    let mask = core::hint::black_box(0usize.wrapping_sub(usize::from(bit & 1)));
    (when_zero & !mask) | (when_one & mask)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GgmPuncturedKey {
    pub puncture_index: u16,
    pub correction_word: Fp61,
    pub sibling_seeds: [[u8; 16]; PCG_GGM_DEPTH],
}

impl GgmPuncturedKey {
    pub fn generate(
        root_seed: &[u8; 16],
        puncture_index: u16,
        block_id: u16,
        correction_word: Fp61,
    ) -> Result<(Self, [u8; 16]), PcgMpcError> {
        if (puncture_index as usize) >= PCG_BLOCK_SIZE {
            return Err(PcgMpcError::IndexOutOfBounds);
        }
        let mut sibling_seeds = [[0u8; 16]; PCG_GGM_DEPTH];
        let mut curr = *root_seed;
        let mut level = 0usize;
        while level < PCG_GGM_DEPTH {
            let (left, right) = blake3_128_prg_split(&curr, block_id, level as u8);
            let bit = ggm_path_bit(puncture_index, level)?;
            sibling_seeds[level] = ct_select_seed16(bit, right, left);
            curr = ct_select_seed16(bit, left, right);
            level += 1;
        }
        Ok((
            Self {
                puncture_index,
                correction_word,
                sibling_seeds,
            },
            curr,
        ))
    }

    pub fn eval_leaf(
        &self,
        block_id: u16,
        leaf_index: u16,
    ) -> Result<Option<[u8; 16]>, PcgMpcError> {
        if (self.puncture_index as usize) >= PCG_BLOCK_SIZE
            || (leaf_index as usize) >= PCG_BLOCK_SIZE
        {
            return Err(PcgMpcError::IndexOutOfBounds);
        }
        let diff_level = match ggm_first_diff_level(leaf_index, self.puncture_index)? {
            Some(lvl) => lvl,
            None => return Ok(None),
        };
        let mut curr = self.sibling_seeds[diff_level];
        let mut level = diff_level + 1;
        while level < PCG_GGM_DEPTH {
            let (left, right) = blake3_128_prg_split(&curr, block_id, level as u8);
            let bit = ggm_path_bit(leaf_index, level)?;
            curr = ct_select_seed16(bit, left, right);
            level += 1;
        }
        Ok(Some(curr))
    }

    pub fn expand_punctured_leaves(
        &self,
        block_id: u16,
        out: &mut [[u8; 16]],
    ) -> Result<(), PcgMpcError> {
        if (self.puncture_index as usize) >= PCG_BLOCK_SIZE || out.len() != PCG_BLOCK_SIZE {
            return Err(PcgMpcError::IndexOutOfBounds);
        }
        let mut prefix = 0usize;
        let mut level = 0usize;
        while level < PCG_GGM_DEPTH {
            let bit = ggm_path_bit(self.puncture_index, level)?;
            let span = 1usize << ((PCG_GGM_DEPTH - 1) - level);
            let start_idx = ct_select_usize(bit, prefix + span, prefix);
            expand_subtree_leaves(
                &self.sibling_seeds[level],
                level + 1,
                start_idx,
                block_id,
                out,
            )?;
            prefix += ct_select_usize(bit, 0, span);
            level += 1;
        }
        out[self.puncture_index as usize] = [0u8; 16];
        Ok(())
    }

    pub fn to_bytes(&self) -> [u8; PCG_PUNCTURED_KEY_BYTES] {
        let mut out = [0u8; PCG_PUNCTURED_KEY_BYTES];
        let idx_b = self.puncture_index.to_le_bytes();
        out[0] = idx_b[0];
        out[1] = idx_b[1];
        let cw_b = self.correction_word.to_le_bytes();
        let mut j = 0usize;
        while j < 8 {
            out[2 + j] = cw_b[j];
            j += 1;
        }
        let mut lvl = 0usize;
        while lvl < PCG_GGM_DEPTH {
            let base = 10 + lvl * 16;
            let mut k = 0usize;
            while k < 16 {
                out[base + k] = self.sibling_seeds[lvl][k];
                k += 1;
            }
            lvl += 1;
        }
        out
    }

    pub fn from_bytes(bytes: &[u8; PCG_PUNCTURED_KEY_BYTES]) -> Result<Self, PcgMpcError> {
        let puncture_index = u16::from_le_bytes([bytes[0], bytes[1]]);
        if (puncture_index as usize) >= PCG_BLOCK_SIZE {
            return Err(PcgMpcError::IndexOutOfBounds);
        }
        let cw_bytes = [
            bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
        ];
        let correction_word = Fp61::from_le_bytes(&cw_bytes)?;
        let mut sibling_seeds = [[0u8; 16]; PCG_GGM_DEPTH];
        let mut lvl = 0usize;
        while lvl < PCG_GGM_DEPTH {
            let base = 10 + lvl * 16;
            let mut k = 0usize;
            while k < 16 {
                sibling_seeds[lvl][k] = bytes[base + k];
                k += 1;
            }
            lvl += 1;
        }
        Ok(Self {
            puncture_index,
            correction_word,
            sibling_seeds,
        })
    }
}

pub fn eval_full_ggm_leaf(
    root_seed: &[u8; 16],
    block_id: u16,
    leaf_index: u16,
) -> Result<[u8; 16], PcgMpcError> {
    if (leaf_index as usize) >= PCG_BLOCK_SIZE {
        return Err(PcgMpcError::IndexOutOfBounds);
    }
    let mut curr = *root_seed;
    let mut level = 0usize;
    while level < PCG_GGM_DEPTH {
        let (left, right) = blake3_128_prg_split(&curr, block_id, level as u8);
        let bit = ggm_path_bit(leaf_index, level)?;
        curr = ct_select_seed16(bit, left, right);
        level += 1;
    }
    Ok(curr)
}

fn expand_subtree_leaves(
    start_seed: &[u8; 16],
    start_level: usize,
    start_index: usize,
    block_id: u16,
    out: &mut [[u8; 16]],
) -> Result<(), PcgMpcError> {
    if start_level > PCG_GGM_DEPTH || out.len() != PCG_BLOCK_SIZE {
        return Err(PcgMpcError::IndexOutOfBounds);
    }
    let mut stack: [([u8; 16], usize, usize); 16] = [([0u8; 16], 0, 0); 16];
    let mut sp = 0usize;
    stack[sp] = (*start_seed, start_level, start_index);
    sp += 1;
    while sp > 0 {
        sp -= 1;
        let (curr, lvl, idx) = stack[sp];
        if lvl == PCG_GGM_DEPTH {
            if idx >= PCG_BLOCK_SIZE {
                return Err(PcgMpcError::IndexOutOfBounds);
            }
            out[idx] = curr;
        } else {
            let (left, right) = blake3_128_prg_split(&curr, block_id, lvl as u8);
            let span = 1usize << ((PCG_GGM_DEPTH - 1) - lvl);
            if sp + 2 > stack.len() {
                return Err(PcgMpcError::IndexOutOfBounds);
            }
            stack[sp] = (right, lvl + 1, idx + span);
            sp += 1;
            stack[sp] = (left, lvl + 1, idx);
            sp += 1;
        }
    }
    Ok(())
}

pub fn expand_full_ggm_block(
    root_seed: &[u8; 16],
    block_id: u16,
    out: &mut [[u8; 16]],
) -> Result<(), PcgMpcError> {
    expand_subtree_leaves(root_seed, 0, 0, block_id, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn ensure(cond: bool) -> Result<(), PcgMpcError> {
        if cond {
            Ok(())
        } else {
            Err(PcgMpcError::VerificationFailed)
        }
    }

    #[test]
    fn test_blake3_empty_reference_vector() -> Result<(), PcgMpcError> {
        let digest = blake3_hash_32(&[]);
        let expected: [u8; 32] = [
            0xAF, 0x13, 0x49, 0xB9, 0xF5, 0xF9, 0xA1, 0xA6, 0xA0, 0x40, 0x4D, 0xEA, 0x36, 0xDC,
            0xC9, 0x49, 0x9B, 0xCB, 0x25, 0xC9, 0xAD, 0xC1, 0x12, 0xB7, 0xCC, 0x9A, 0x93, 0xCA,
            0xE4, 0x1F, 0x32, 0x62,
        ];
        ensure(digest == expected)
    }

    #[test]
    fn test_ggm_depth14_punctured_zero_bit_diff_all_leaves() -> Result<(), PcgMpcError> {
        let root_seed: [u8; 16] = [
            0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87, 0x98, 0xA9, 0xBA, 0xCB, 0xDC, 0xED,
            0xFE, 0x0F,
        ];
        let puncture_index: u16 = 11379;
        let block_id: u16 = 7;
        let cw = Fp61::from_raw_u64(0x0123_4567_89AB_CDEF)?;
        let (key, punctured_leaf) =
            GgmPuncturedKey::generate(&root_seed, puncture_index, block_id, cw)?;

        let serialized = key.to_bytes();
        ensure(serialized.len() == 234)?;
        let restored = GgmPuncturedKey::from_bytes(&serialized)?;
        ensure(restored == key)?;

        let mut full_leaves = vec![[0u8; 16]; PCG_BLOCK_SIZE];
        let mut punc_leaves = vec![[0u8; 16]; PCG_BLOCK_SIZE];
        expand_full_ggm_block(&root_seed, block_id, &mut full_leaves)?;
        key.expand_punctured_leaves(block_id, &mut punc_leaves)?;

        ensure(full_leaves[puncture_index as usize] == punctured_leaf)?;
        ensure(key.eval_leaf(block_id, puncture_index)?.is_none())?;

        let mut i = 0usize;
        while i < PCG_BLOCK_SIZE {
            if i != puncture_index as usize {
                let mut byte_idx = 0usize;
                while byte_idx < 16 {
                    ensure((full_leaves[i][byte_idx] ^ punc_leaves[i][byte_idx]) == 0)?;
                    byte_idx += 1;
                }
            }
            i += 1;
        }

        let probes: [u16; 6] = [0, 1, puncture_index - 1, puncture_index + 1, 8192, 16383];
        let mut p = 0usize;
        while p < probes.len() {
            let idx = probes[p];
            let full_single = eval_full_ggm_leaf(&root_seed, block_id, idx)?;
            let punc_single = match key.eval_leaf(block_id, idx)? {
                Some(v) => v,
                None => return Err(PcgMpcError::VerificationFailed),
            };
            ensure(full_single == full_leaves[idx as usize])?;
            ensure(punc_single == full_single)?;
            p += 1;
        }
        Ok(())
    }
}

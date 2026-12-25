use alloc::vec::Vec;

use crate::field_ntt::{Fp61, Fp61Ext2};
use crate::{IvcError, MERKLE_CAP_LEN};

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

const BLAKE3_MSG_PERM: [usize; 16] = [
    2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];

const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const PARENT: u32 = 1 << 2;
const ROOT: u32 = 1 << 3;
const CHUNK_LEN: usize = 1024;
const BLOCK_LEN: usize = 64;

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

fn permute_words(m: &[u32; 16]) -> [u32; 16] {
    let mut out = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = m[BLAKE3_MSG_PERM[i]];
        i += 1;
    }
    out
}

fn blake3_compress(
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
    let mut r = 0;
    while r < 7 {
        blake3_round(&mut state, &m);
        if r < 6 {
            m = permute_words(&m);
        }
        r += 1;
    }
    let mut i = 0;
    while i < 8 {
        state[i] ^= state[i + 8];
        state[i + 8] ^= cv[i];
        i += 1;
    }
    state
}

fn first_8_words(state: [u32; 16]) -> [u32; 8] {
    [
        state[0], state[1], state[2], state[3],
        state[4], state[5], state[6], state[7],
    ]
}

fn block_bytes_to_words(block: &[u8]) -> [u32; 16] {
    let mut padded = [0u8; BLOCK_LEN];
    let n = block.len().min(BLOCK_LEN);
    padded[..n].copy_from_slice(&block[..n]);
    let mut words = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let b = i * 4;
        words[i] = u32::from_le_bytes([padded[b], padded[b + 1], padded[b + 2], padded[b + 3]]);
        i += 1;
    }
    words
}

#[derive(Copy, Clone)]
struct Blake3Output {
    input_cv: [u32; 8],
    block_words: [u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
}

impl Blake3Output {
    fn chaining_value(&self) -> [u32; 8] {
        first_8_words(blake3_compress(
            &self.input_cv,
            &self.block_words,
            self.counter,
            self.block_len,
            self.flags,
        ))
    }

    fn root_block_bytes(&self, out_ctr: u64) -> [u8; 64] {
        let words = blake3_compress(
            &self.input_cv,
            &self.block_words,
            out_ctr,
            self.block_len,
            self.flags | ROOT,
        );
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 {
            let le = words[i].to_le_bytes();
            let b = i * 4;
            out[b] = le[0];
            out[b + 1] = le[1];
            out[b + 2] = le[2];
            out[b + 3] = le[3];
            i += 1;
        }
        out
    }
}

fn chunk_output(chunk: &[u8], chunk_counter: u64) -> Blake3Output {
    let mut cv = BLAKE3_IV;
    if chunk.is_empty() {
        return Blake3Output {
            input_cv: cv,
            block_words: [0u32; 16],
            counter: chunk_counter,
            block_len: 0,
            flags: CHUNK_START | CHUNK_END,
        };
    }
    let mut pos = 0usize;
    let mut blocks = 0u32;
    while chunk.len().saturating_sub(pos) > BLOCK_LEN {
        let words = block_bytes_to_words(&chunk[pos..pos + BLOCK_LEN]);
        let fl = if blocks == 0 { CHUNK_START } else { 0 };
        cv = first_8_words(blake3_compress(&cv, &words, chunk_counter, BLOCK_LEN as u32, fl));
        pos += BLOCK_LEN;
        blocks += 1;
    }
    let rem = &chunk[pos..];
    let words = block_bytes_to_words(rem);
    let fl = CHUNK_END | if blocks == 0 { CHUNK_START } else { 0 };
    Blake3Output {
        input_cv: cv,
        block_words: words,
        counter: chunk_counter,
        block_len: rem.len() as u32,
        flags: fl,
    }
}

fn parent_output(left_cv: [u32; 8], right_cv: [u32; 8]) -> Blake3Output {
    let mut block_words = [0u32; 16];
    let mut i = 0;
    while i < 8 {
        block_words[i] = left_cv[i];
        block_words[i + 8] = right_cv[i];
        i += 1;
    }
    Blake3Output {
        input_cv: BLAKE3_IV,
        block_words,
        counter: 0,
        block_len: BLOCK_LEN as u32,
        flags: PARENT,
    }
}

fn blake3_root_output(data: &[u8]) -> Blake3Output {
    if data.is_empty() {
        return chunk_output(data, 0);
    }
    let mut cv_stack = [[0u32; 8]; 54];
    let mut stack_len = 0usize;
    let mut chunk_counter = 0u64;
    let mut pos = 0usize;
    while data.len().saturating_sub(pos) > CHUNK_LEN {
        let out = chunk_output(&data[pos..pos + CHUNK_LEN], chunk_counter);
        let mut new_cv = out.chaining_value();
        chunk_counter += 1;
        let mut total = chunk_counter;
        while (total & 1) == 0 && stack_len > 0 {
            stack_len -= 1;
            new_cv = parent_output(cv_stack[stack_len], new_cv).chaining_value();
            total >>= 1;
        }
        if stack_len < cv_stack.len() {
            cv_stack[stack_len] = new_cv;
            stack_len += 1;
        }
        pos += CHUNK_LEN;
    }
    let mut out = chunk_output(&data[pos..], chunk_counter);
    while stack_len > 0 {
        stack_len -= 1;
        out = parent_output(cv_stack[stack_len], out.chaining_value());
    }
    out
}

pub fn blake3_hash_256(data: &[u8]) -> [u8; 32] {
    let block = blake3_root_output(data).root_block_bytes(0);
    let mut out = [0u8; 32];
    out.copy_from_slice(&block[..32]);
    out
}

pub fn blake3_hash_512(data: &[u8]) -> [u8; 64] {
    blake3_root_output(data).root_block_bytes(0)
}

pub fn fold_64bytes_to_ext2(buf: &[u8; 64]) -> Fp61Ext2 {
    let w0 = u64::from_le_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]]);
    let w1 = u64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]);
    let w2 = u64::from_le_bytes([buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23]]);
    let w3 = u64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]);
    let w4 = u64::from_le_bytes([buf[32], buf[33], buf[34], buf[35], buf[36], buf[37], buf[38], buf[39]]);
    let w5 = u64::from_le_bytes([buf[40], buf[41], buf[42], buf[43], buf[44], buf[45], buf[46], buf[47]]);
    let w6 = u64::from_le_bytes([buf[48], buf[49], buf[50], buf[51], buf[52], buf[53], buf[54], buf[55]]);
    let w7 = u64::from_le_bytes([buf[56], buf[57], buf[58], buf[59], buf[60], buf[61], buf[62], buf[63]]);
    Fp61Ext2::new(
        Fp61::from_u256_limbs_reduced(w0, w1, w2, w3),
        Fp61::from_u256_limbs_reduced(w4, w5, w6, w7),
    )
}

fn pow_digest_word0(challenge: &[u8; 32], nonce: u64) -> u32 {
    let mut block = [0u8; 64];
    block[0..12].copy_from_slice(b"PMIVC-POW-V1");
    block[12..44].copy_from_slice(challenge);
    block[44..52].copy_from_slice(&nonce.to_le_bytes());
    let words = block_bytes_to_words(&block);
    let out = blake3_compress(&BLAKE3_IV, &words, 0, 52, CHUNK_START | CHUNK_END | ROOT);
    out[0]
}

pub fn verify_pow_nonce_16bit(challenge: &[u8; 32], nonce: u64) -> bool {
    (pow_digest_word0(challenge, nonce) & 0xFFFF) == 0
}

pub fn grind_pow_nonce_16bit(challenge: &[u8; 32]) -> Result<u64, IvcError> {
    let mut nonce = 0u64;
    while nonce < 16_777_216 {
        if verify_pow_nonce_16bit(challenge, nonce) {
            return Ok(nonce);
        }
        nonce += 1;
    }
    Err(IvcError::PowSearchExhausted)
}

#[derive(Clone, Debug)]
pub struct IvcTranscript {
    state: [u8; 32],
    squeeze_ctr: u64,
}

impl IvcTranscript {
    pub fn new(domain: &[u8]) -> Self {
        Self {
            state: blake3_hash_256(domain),
            squeeze_ctr: 0,
        }
    }

    pub fn absorb_bytes(&mut self, data: &[u8]) {
        let mut buf = Vec::with_capacity(33 + data.len());
        buf.push(0xA1);
        buf.extend_from_slice(&self.state);
        buf.extend_from_slice(data);
        self.state = blake3_hash_256(&buf);
        self.squeeze_ctr = 0;
    }

    pub fn absorb_u64(&mut self, v: u64) {
        self.absorb_bytes(&v.to_le_bytes());
    }

    pub fn absorb_u16(&mut self, v: u16) {
        self.absorb_bytes(&v.to_le_bytes());
    }

    pub fn absorb_ext2(&mut self, v: Fp61Ext2) {
        self.absorb_bytes(&v.to_le_bytes());
    }

    pub fn absorb_cap(&mut self, cap: &[[u8; 32]]) {
        let mut buf = Vec::with_capacity(cap.len() * 32);
        for node in cap {
            buf.extend_from_slice(node);
        }
        self.absorb_bytes(&buf);
    }

    pub fn challenge_digest(&self) -> [u8; 32] {
        self.state
    }

    pub fn squeeze_64(&mut self) -> [u8; 64] {
        let mut input = [0u8; 41];
        input[0] = 0x5B;
        input[1..33].copy_from_slice(&self.state);
        input[33..41].copy_from_slice(&self.squeeze_ctr.to_le_bytes());
        self.squeeze_ctr = self.squeeze_ctr.wrapping_add(1);
        blake3_hash_512(&input)
    }

    pub fn squeeze_ext2(&mut self) -> Fp61Ext2 {
        let block = self.squeeze_64();
        fold_64bytes_to_ext2(&block)
    }

    pub fn squeeze_u64(&mut self) -> u64 {
        let block = self.squeeze_64();
        u64::from_le_bytes([
            block[0], block[1], block[2], block[3], block[4], block[5], block[6], block[7],
        ])
    }
}

pub fn hash_coset_leaf(coset: &[Fp61Ext2; 4]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x00;
    buf[1..17].copy_from_slice(&coset[0].to_le_bytes());
    buf[17..33].copy_from_slice(&coset[1].to_le_bytes());
    buf[33..49].copy_from_slice(&coset[2].to_le_bytes());
    buf[49..65].copy_from_slice(&coset[3].to_le_bytes());
    blake3_hash_256(&buf)
}

pub fn hash_merkle_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x01;
    buf[1..33].copy_from_slice(left);
    buf[33..65].copy_from_slice(right);
    blake3_hash_256(&buf)
}

pub fn compute_cap_root(cap: &[[u8; 32]]) -> Result<[u8; 32], IvcError> {
    if cap.len() != MERKLE_CAP_LEN {
        return Err(IvcError::InvalidCapLength);
    }
    let mut buf = Vec::with_capacity(20 + MERKLE_CAP_LEN * 32);
    buf.extend_from_slice(b"pm:ivc:merkle-cap:v1");
    for node in cap {
        buf.extend_from_slice(node);
    }
    Ok(blake3_hash_256(&buf))
}

#[derive(Clone, Debug)]
pub struct MerkleCapTree {
    levels: Vec<Vec<[u8; 32]>>,
    auth_len: usize,
}

impl MerkleCapTree {
    pub fn build(cosets: &[[Fp61Ext2; 4]], auth_len: usize) -> Result<Self, IvcError> {
        if auth_len >= usize::BITS as usize {
            return Err(IvcError::InvalidCapLength);
        }
        let expected_leaves = MERKLE_CAP_LEN
            .checked_shl(auth_len as u32)
            .ok_or(IvcError::InvalidCapLength)?;
        if cosets.len() != expected_leaves {
            return Err(IvcError::InvalidCapLength);
        }
        let mut levels = Vec::with_capacity(auth_len + 1);
        let mut cur = Vec::with_capacity(expected_leaves);
        for c in cosets {
            cur.push(hash_coset_leaf(c));
        }
        levels.push(cur);
        for _ in 0..auth_len {
            let prev = &levels[levels.len() - 1];
            let next_len = prev.len() / 2;
            let mut next = Vec::with_capacity(next_len);
            for i in 0..next_len {
                next.push(hash_merkle_node(&prev[2 * i], &prev[2 * i + 1]));
            }
            levels.push(next);
        }
        Ok(Self { levels, auth_len })
    }

    pub fn cap(&self) -> &[[u8; 32]] {
        &self.levels[self.auth_len]
    }

    pub fn open_path(&self, leaf_idx: usize) -> Vec<[u8; 32]> {
        if leaf_idx >= self.levels[0].len() {
            return Vec::new();
        }
        let mut path = Vec::with_capacity(self.auth_len);
        let mut idx = leaf_idx;
        for level in 0..self.auth_len {
            path.push(self.levels[level][idx ^ 1]);
            idx >>= 1;
        }
        path
    }
}

pub fn verify_coset_against_cap(
    coset: &[Fp61Ext2; 4],
    leaf_idx: usize,
    auth_path: &[[u8; 32]],
    cap: &[[u8; 32]],
) -> Result<(), IvcError> {
    if cap.len() != MERKLE_CAP_LEN {
        return Err(IvcError::InvalidCapLength);
    }
    let mut hash = hash_coset_leaf(coset);
    let mut idx = leaf_idx;
    for sibling in auth_path {
        if (idx & 1) == 0 {
            hash = hash_merkle_node(&hash, sibling);
        } else {
            hash = hash_merkle_node(sibling, &hash);
        }
        idx >>= 1;
    }
    let expected = cap.get(idx).ok_or(IvcError::MerkleCapVerificationFailed)?;
    if &hash != expected {
        return Err(IvcError::MerkleCapVerificationFailed);
    }
    Ok(())
}
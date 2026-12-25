#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod hybrid_kem_ratchet;
pub mod multipath_joint_fec;
pub mod sphinx_3hop_onion;

pub const MLKEM768_EK_BYTES: usize = 1184;
pub const MLKEM768_DK_BYTES: usize = 2400;
pub const MLKEM768_CT_BYTES: usize = 1088;
pub const MLKEM768_SS_BYTES: usize = 32;

pub const WIRE_HEADER_LEN: usize = 32;
pub const MAX_WIRE_PAYLOAD: usize = 1120;
pub const MAX_WIRE_FRAME: usize = WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD;
pub const IPV6_MIN_MTU: usize = 1280;

pub const WIRE_KIND_MPC_PQ: u8 = 14;
pub const WIRE_SUBKIND_PQ_ONION: u8 = 0x06;

pub const SAB_CL16_WORD_OFFSET: usize = 512;
pub const SAB_CL16_WORD_COUNT: usize = 32;
pub const SAB_CL16_MAGIC: u32 = 0x504D_5051;
pub const SAB_CL16_VERSION: u32 = 1;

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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PqOnionError {
    InvalidWireFrame,
    InvalidCiphertextLength,
    InvalidHopCount,
    MacVerificationFailed,
    PayloadTooLarge,
    InvalidFecParameters,
    InsufficientFecShards,
    DuplicateShardIndex,
    SingularFecMatrix,
    InvalidTelemetryBuffer,
    InvalidTelemetryHeader,
    VerificationFailed,
}

#[inline]
fn blake3_g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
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
    blake3_g(state, 0, 4, 8, 12, m[0], m[1]);
    blake3_g(state, 1, 5, 9, 13, m[2], m[3]);
    blake3_g(state, 2, 6, 10, 14, m[4], m[5]);
    blake3_g(state, 3, 7, 11, 15, m[6], m[7]);
    blake3_g(state, 0, 5, 10, 15, m[8], m[9]);
    blake3_g(state, 1, 6, 11, 12, m[10], m[11]);
    blake3_g(state, 2, 7, 8, 13, m[12], m[13]);
    blake3_g(state, 3, 4, 9, 14, m[14], m[15]);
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
fn words_from_64(block: &[u8; 64]) -> [u32; 16] {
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
fn bytes32_from_state(st: &[u32; 16]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut i = 0usize;
    while i < 8 {
        let b = st[i].to_le_bytes();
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
        return bytes32_from_state(&st);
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
        let words = words_from_64(&block);
        let mut flags = 0u32;
        if is_first {
            flags |= FLAG_CHUNK_START;
        }
        if is_last {
            flags |= FLAG_CHUNK_END | FLAG_ROOT;
        }
        let st = blake3_compress(&cv, &words, block_idx >> 4, take as u32, flags);
        if is_last {
            return bytes32_from_state(&st);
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

pub fn blake3_keyed_stream_xor(key: &[u8; 32], nonce: &[u8; 16], buf: &mut [u8]) {
    let mut ctr = 0u32;
    let mut off = 0usize;
    while off < buf.len() {
        let mut seed = [0u8; 56];
        let mut i = 0usize;
        while i < 32 {
            seed[i] = key[i];
            i += 1;
        }
        let mut j = 0usize;
        while j < 16 {
            seed[32 + j] = nonce[j];
            j += 1;
        }
        let cb = ctr.to_be_bytes();
        seed[48] = cb[0];
        seed[49] = cb[1];
        seed[50] = cb[2];
        seed[51] = cb[3];
        seed[52] = b'X';
        seed[53] = b'O';
        seed[54] = b'R';
        seed[55] = 0x36;
        let ks = blake3_hash_32(&seed);
        let rem = buf.len() - off;
        let take = if rem > 32 { 32 } else { rem };
        let mut k = 0usize;
        while k < take {
            buf[off + k] ^= ks[k];
            k += 1;
        }
        off += take;
        ctr = ctr.wrapping_add(1);
    }
}

#[inline]
pub fn ct_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < a.len() {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}
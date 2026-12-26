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
    EpochMonotonicityViolation,
    EpochReplayDetected,
    EpochOverflow,
    InvalidRatchetState,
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
        let take_u32 = u32::try_from(take).unwrap_or(64);
        let st = blake3_compress(&cv, &words, block_idx >> 4, take_u32, flags);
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

pub const PQ_RATCHET_EPOCH_LEN: usize = 8;
pub const PQ_RATCHET_NONCE_LEN: usize = 16;
pub const PQ_RATCHET_TAG_LEN: usize = 8;
pub const PQ_RATCHET_KEY_LEN: usize = 32;
pub const PQ_RATCHET_PAYLOAD_LEN: usize =
    PQ_RATCHET_EPOCH_LEN + PQ_RATCHET_NONCE_LEN + MLKEM768_CT_BYTES + PQ_RATCHET_TAG_LEN;
pub const PQ_RATCHET_EPOCH_OFFSET: usize = 0;
pub const PQ_RATCHET_NONCE_OFFSET: usize = PQ_RATCHET_EPOCH_LEN;
pub const PQ_RATCHET_CT_OFFSET: usize = PQ_RATCHET_NONCE_OFFSET + PQ_RATCHET_NONCE_LEN;
pub const PQ_RATCHET_TAG_OFFSET: usize = PQ_RATCHET_CT_OFFSET + MLKEM768_CT_BYTES;

pub const PQ_RATCHET_DOMAIN_TR: &[u8] = b"PM-PQRATCHET-TR-v1.2";
pub const PQ_RATCHET_DOMAIN_KDF: &[u8] = b"PM-PQRATCHET-KDF-v1.2";
pub const PQ_RATCHET_DOMAIN_TAG: &[u8] = b"PM-PQRATCHET-TAG-v1.2";

const _: () = {
    assert!(PQ_RATCHET_PAYLOAD_LEN == 1120);
    assert!(PQ_RATCHET_PAYLOAD_LEN <= MAX_WIRE_PAYLOAD);
    assert!(WIRE_HEADER_LEN + PQ_RATCHET_PAYLOAD_LEN == MAX_WIRE_FRAME);
    assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU);
};

const KECCAK_RATE_WORDS: usize = 17;
const KECCAK_RATE_BYTES: usize = KECCAK_RATE_WORDS * 8;

const KECCAK_RC: [u64; 24] = [
    0x0000_0000_0000_0001,
    0x0000_0000_0000_8082,
    0x8000_0000_0000_808A,
    0x8000_0000_8000_8000,
    0x0000_0000_0000_808B,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8009,
    0x0000_0000_0000_008A,
    0x0000_0000_0000_0088,
    0x0000_0000_8000_8009,
    0x0000_0000_8000_000A,
    0x0000_0000_8000_808B,
    0x8000_0000_0000_008B,
    0x8000_0000_0000_8089,
    0x8000_0000_0000_8003,
    0x8000_0000_0000_8002,
    0x8000_0000_0000_0080,
    0x0000_0000_0000_800A,
    0x8000_0000_8000_000A,
    0x8000_0000_8000_8081,
    0x8000_0000_0000_8080,
    0x0000_0000_8000_0001,
    0x8000_0000_8000_8008,
];

const KECCAK_ROT: [u32; 24] = [
    1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
];

const KECCAK_PILN: [usize; 24] = [
    10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
];

const MOD5_P1: [usize; 5] = [1, 2, 3, 4, 0];
const MOD5_P2: [usize; 5] = [2, 3, 4, 0, 1];
const MOD5_P4: [usize; 5] = [4, 0, 1, 2, 3];

#[inline]
pub fn zeroize_bytes(buf: &mut [u8]) {
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = 0;
        i += 1;
    }
    let _ = core::hint::black_box(buf);
}

#[inline]
fn zeroize_u64s(buf: &mut [u64]) {
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = 0;
        i += 1;
    }
    let _ = core::hint::black_box(buf);
}

fn keccak_f1600(st: &mut [u64; 25]) {
    let mut bc = [0u64; 5];
    let mut round_idx = 0usize;
    while round_idx < 24 {
        let mut col = 0usize;
        while col < 5 {
            bc[col] = st[col] ^ st[col + 5] ^ st[col + 10] ^ st[col + 15] ^ st[col + 20];
            col += 1;
        }
        col = 0;
        while col < 5 {
            let t_val = bc[MOD5_P4[col]] ^ bc[MOD5_P1[col]].rotate_left(1);
            let mut row_off = 0usize;
            while row_off < 25 {
                st[row_off + col] ^= t_val;
                row_off += 5;
            }
            col += 1;
        }
        let mut cur = st[1];
        let mut step = 0usize;
        while step < 24 {
            let dst_lane = KECCAK_PILN[step];
            let saved = st[dst_lane];
            st[dst_lane] = cur.rotate_left(KECCAK_ROT[step]);
            cur = saved;
            step += 1;
        }
        cur = 0;
        let _ = core::hint::black_box(cur);
        let mut chi_row = 0usize;
        while chi_row < 25 {
            let mut lane = 0usize;
            while lane < 5 {
                bc[lane] = st[chi_row + lane];
                lane += 1;
            }
            lane = 0;
            while lane < 5 {
                st[chi_row + lane] ^= (!bc[MOD5_P1[lane]]) & bc[MOD5_P2[lane]];
                lane += 1;
            }
            chi_row += 5;
        }
        st[0] ^= KECCAK_RC[round_idx];
        round_idx += 1;
    }
    zeroize_u64s(&mut bc);
}

fn keccak_sponge(domain_pad: u8, input: &[u8], out: &mut [u8]) {
    let mut st = [0u64; 25];
    let mut off = 0usize;
    while off + KECCAK_RATE_BYTES <= input.len() {
        let mut w = 0usize;
        while w < KECCAK_RATE_WORDS {
            let b = off + w * 8;
            st[w] ^= u64::from_le_bytes([
                input[b],
                input[b + 1],
                input[b + 2],
                input[b + 3],
                input[b + 4],
                input[b + 5],
                input[b + 6],
                input[b + 7],
            ]);
            w += 1;
        }
        keccak_f1600(&mut st);
        off += KECCAK_RATE_BYTES;
    }

    let mut block = [0u8; KECCAK_RATE_BYTES];
    let rem = input.len() - off;
    let mut bi = 0usize;
    while bi < rem {
        block[bi] = input[off + bi];
        bi += 1;
    }
    block[rem] ^= domain_pad;
    block[KECCAK_RATE_BYTES - 1] ^= 0x80;

    let mut lw = 0usize;
    while lw < KECCAK_RATE_WORDS {
        let b = lw * 8;
        st[lw] ^= u64::from_le_bytes([
            block[b],
            block[b + 1],
            block[b + 2],
            block[b + 3],
            block[b + 4],
            block[b + 5],
            block[b + 6],
            block[b + 7],
        ]);
        lw += 1;
    }
    zeroize_bytes(&mut block);
    keccak_f1600(&mut st);

    let mut out_off = 0usize;
    let mut sq_buf = [0u8; KECCAK_RATE_BYTES];
    while out_off < out.len() {
        let mut sw = 0usize;
        while sw < KECCAK_RATE_WORDS {
            let b = sw * 8;
            let bytes = st[sw].to_le_bytes();
            sq_buf[b..b + 8].copy_from_slice(&bytes);
            sw += 1;
        }
        let need = out.len() - out_off;
        let take = if need < KECCAK_RATE_BYTES {
            need
        } else {
            KECCAK_RATE_BYTES
        };
        out[out_off..out_off + take].copy_from_slice(&sq_buf[..take]);
        out_off += take;
        if out_off < out.len() {
            keccak_f1600(&mut st);
        }
    }
    zeroize_bytes(&mut sq_buf);
    zeroize_u64s(&mut st);
}

pub fn sha3_256(input: &[u8]) -> [u8; PQ_RATCHET_KEY_LEN] {
    let mut out = [0u8; PQ_RATCHET_KEY_LEN];
    keccak_sponge(0x06, input, &mut out);
    out
}

pub fn shake256(input: &[u8], out: &mut [u8]) {
    keccak_sponge(0x1F, input, out);
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PqRatchetFrame {
    pub epoch_id: u64,
    pub nonce: [u8; PQ_RATCHET_NONCE_LEN],
    pub mlkem768_ct: [u8; MLKEM768_CT_BYTES],
    pub header_bind_tag: [u8; PQ_RATCHET_TAG_LEN],
}

impl PqRatchetFrame {
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, PqOnionError> {
        if out.len() < PQ_RATCHET_PAYLOAD_LEN {
            return Err(PqOnionError::InvalidWireFrame);
        }
        out[PQ_RATCHET_EPOCH_OFFSET..PQ_RATCHET_NONCE_OFFSET]
            .copy_from_slice(&self.epoch_id.to_be_bytes());
        out[PQ_RATCHET_NONCE_OFFSET..PQ_RATCHET_CT_OFFSET].copy_from_slice(&self.nonce);
        out[PQ_RATCHET_CT_OFFSET..PQ_RATCHET_TAG_OFFSET].copy_from_slice(&self.mlkem768_ct);
        out[PQ_RATCHET_TAG_OFFSET..PQ_RATCHET_PAYLOAD_LEN]
            .copy_from_slice(&self.header_bind_tag);
        Ok(PQ_RATCHET_PAYLOAD_LEN)
    }

    pub fn decode(inp: &[u8]) -> Result<Self, PqOnionError> {
        if inp.len() != PQ_RATCHET_PAYLOAD_LEN {
            return Err(PqOnionError::InvalidWireFrame);
        }
        let epoch_id = u64::from_be_bytes([
            inp[0], inp[1], inp[2], inp[3], inp[4], inp[5], inp[6], inp[7],
        ]);
        let mut nonce = [0u8; PQ_RATCHET_NONCE_LEN];
        nonce.copy_from_slice(&inp[PQ_RATCHET_NONCE_OFFSET..PQ_RATCHET_CT_OFFSET]);
        let mut mlkem768_ct = [0u8; MLKEM768_CT_BYTES];
        mlkem768_ct.copy_from_slice(&inp[PQ_RATCHET_CT_OFFSET..PQ_RATCHET_TAG_OFFSET]);
        let mut header_bind_tag = [0u8; PQ_RATCHET_TAG_LEN];
        header_bind_tag.copy_from_slice(&inp[PQ_RATCHET_TAG_OFFSET..PQ_RATCHET_PAYLOAD_LEN]);
        Ok(Self {
            epoch_id,
            nonce,
            mlkem768_ct,
            header_bind_tag,
        })
    }
}

pub fn pq_ratchet_next_transcript(
    prev_tr: &[u8; PQ_RATCHET_KEY_LEN],
    epoch_id: u64,
    nonce: &[u8; PQ_RATCHET_NONCE_LEN],
    mlkem768_ct: &[u8; MLKEM768_CT_BYTES],
) -> [u8; PQ_RATCHET_KEY_LEN] {
    let mut buf = [0u8; 20 + PQ_RATCHET_KEY_LEN + PQ_RATCHET_EPOCH_LEN + PQ_RATCHET_NONCE_LEN + MLKEM768_CT_BYTES];
    let mut off = 0usize;
    buf[off..off + PQ_RATCHET_DOMAIN_TR.len()].copy_from_slice(PQ_RATCHET_DOMAIN_TR);
    off += PQ_RATCHET_DOMAIN_TR.len();
    buf[off..off + PQ_RATCHET_KEY_LEN].copy_from_slice(prev_tr);
    off += PQ_RATCHET_KEY_LEN;
    buf[off..off + PQ_RATCHET_EPOCH_LEN].copy_from_slice(&epoch_id.to_be_bytes());
    off += PQ_RATCHET_EPOCH_LEN;
    buf[off..off + PQ_RATCHET_NONCE_LEN].copy_from_slice(nonce);
    off += PQ_RATCHET_NONCE_LEN;
    buf[off..off + MLKEM768_CT_BYTES].copy_from_slice(mlkem768_ct);
    let next_tr = sha3_256(&buf);
    zeroize_bytes(&mut buf);
    next_tr
}

pub fn pq_ratchet_kdf(
    chain_key: &[u8; PQ_RATCHET_KEY_LEN],
    mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
    next_tr: &[u8; PQ_RATCHET_KEY_LEN],
) -> ([u8; PQ_RATCHET_KEY_LEN], [u8; PQ_RATCHET_KEY_LEN]) {
    let mut buf = [0u8; 21 + PQ_RATCHET_KEY_LEN + MLKEM768_SS_BYTES + PQ_RATCHET_KEY_LEN];
    let mut off = 0usize;
    buf[off..off + PQ_RATCHET_DOMAIN_KDF.len()].copy_from_slice(PQ_RATCHET_DOMAIN_KDF);
    off += PQ_RATCHET_DOMAIN_KDF.len();
    buf[off..off + PQ_RATCHET_KEY_LEN].copy_from_slice(chain_key);
    off += PQ_RATCHET_KEY_LEN;
    buf[off..off + MLKEM768_SS_BYTES].copy_from_slice(mlkem768_ss);
    off += MLKEM768_SS_BYTES;
    buf[off..off + PQ_RATCHET_KEY_LEN].copy_from_slice(next_tr);
    let mut okm = [0u8; PQ_RATCHET_KEY_LEN * 2];
    shake256(&buf, &mut okm);
    let mut next_chain = [0u8; PQ_RATCHET_KEY_LEN];
    let mut aead_key = [0u8; PQ_RATCHET_KEY_LEN];
    next_chain.copy_from_slice(&okm[..PQ_RATCHET_KEY_LEN]);
    aead_key.copy_from_slice(&okm[PQ_RATCHET_KEY_LEN..]);
    zeroize_bytes(&mut buf);
    zeroize_bytes(&mut okm);
    (next_chain, aead_key)
}

pub fn pq_ratchet_header_bind_tag(
    epoch_aead_key: &[u8; PQ_RATCHET_KEY_LEN],
    next_tr: &[u8; PQ_RATCHET_KEY_LEN],
) -> [u8; PQ_RATCHET_TAG_LEN] {
    let mut buf = [0u8; 21 + PQ_RATCHET_KEY_LEN + PQ_RATCHET_KEY_LEN];
    let mut off = 0usize;
    buf[off..off + PQ_RATCHET_DOMAIN_TAG.len()].copy_from_slice(PQ_RATCHET_DOMAIN_TAG);
    off += PQ_RATCHET_DOMAIN_TAG.len();
    buf[off..off + PQ_RATCHET_KEY_LEN].copy_from_slice(epoch_aead_key);
    off += PQ_RATCHET_KEY_LEN;
    buf[off..off + PQ_RATCHET_KEY_LEN].copy_from_slice(next_tr);
    let mut digest = sha3_256(&buf);
    let mut tag = [0u8; PQ_RATCHET_TAG_LEN];
    tag.copy_from_slice(&digest[..PQ_RATCHET_TAG_LEN]);
    zeroize_bytes(&mut buf);
    zeroize_bytes(&mut digest);
    tag
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DelayedEpochWindow {
    epoch_id: u64,
    chain_key: [u8; PQ_RATCHET_KEY_LEN],
    transcript: [u8; PQ_RATCHET_KEY_LEN],
    consumed: bool,
}

impl DelayedEpochWindow {
    fn zeroize(&mut self) {
        zeroize_bytes(&mut self.chain_key);
        zeroize_bytes(&mut self.transcript);
        self.consumed = true;
    }
}

impl Drop for DelayedEpochWindow {
    fn drop(&mut self) {
        self.zeroize();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PqEpochRatchetChannel {
    chain_key: [u8; PQ_RATCHET_KEY_LEN],
    transcript: [u8; PQ_RATCHET_KEY_LEN],
    expected_epoch: u64,
    delayed_slot: Option<DelayedEpochWindow>,
    last_accepted_epoch: Option<u64>,
}

impl PqEpochRatchetChannel {
    pub fn new(
        root_key: [u8; PQ_RATCHET_KEY_LEN],
        init_tr: [u8; PQ_RATCHET_KEY_LEN],
        start_epoch: u64,
    ) -> Self {
        Self {
            chain_key: root_key,
            transcript: init_tr,
            expected_epoch: start_epoch,
            delayed_slot: None,
            last_accepted_epoch: None,
        }
    }

    pub fn expected_epoch(&self) -> u64 {
        self.expected_epoch
    }

    pub fn transcript(&self) -> &[u8; PQ_RATCHET_KEY_LEN] {
        &self.transcript
    }

    pub fn has_unconsumed_delayed_epoch(&self) -> bool {
        match &self.delayed_slot {
            Some(slot) => !slot.consumed,
            None => false,
        }
    }

    pub fn snapshot_chain_and_transcript(&self) -> ([u8; PQ_RATCHET_KEY_LEN], [u8; PQ_RATCHET_KEY_LEN], u64) {
        (self.chain_key, self.transcript, self.expected_epoch)
    }

    pub fn park_current_epoch_and_advance(
        &mut self,
        next_chain_key: [u8; PQ_RATCHET_KEY_LEN],
        next_transcript: [u8; PQ_RATCHET_KEY_LEN],
    ) -> Result<(), PqOnionError> {
        if self.expected_epoch == u64::MAX {
            return Err(PqOnionError::EpochOverflow);
        }
        let parked = DelayedEpochWindow {
            epoch_id: self.expected_epoch,
            chain_key: self.chain_key,
            transcript: self.transcript,
            consumed: false,
        };
        if let Some(mut old_slot) = self.delayed_slot.take() {
            old_slot.zeroize();
        }
        self.delayed_slot = Some(parked);
        zeroize_bytes(&mut self.chain_key);
        self.chain_key = next_chain_key;
        self.transcript = next_transcript;
        self.expected_epoch += 1;
        Ok(())
    }

    pub fn advance_send(
        &mut self,
        nonce: &[u8; PQ_RATCHET_NONCE_LEN],
        mlkem768_ct: &[u8; MLKEM768_CT_BYTES],
        mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
    ) -> Result<(PqRatchetFrame, [u8; PQ_RATCHET_KEY_LEN]), PqOnionError> {
        if self.expected_epoch == u64::MAX {
            return Err(PqOnionError::EpochOverflow);
        }
        let epoch_id = self.expected_epoch;
        let next_tr = pq_ratchet_next_transcript(&self.transcript, epoch_id, nonce, mlkem768_ct);
        let (next_chain, aead_key) = pq_ratchet_kdf(&self.chain_key, mlkem768_ss, &next_tr);
        let tag = pq_ratchet_header_bind_tag(&aead_key, &next_tr);

        zeroize_bytes(&mut self.chain_key);
        self.chain_key = next_chain;
        self.transcript = next_tr;
        self.last_accepted_epoch = Some(epoch_id);
        self.expected_epoch = epoch_id + 1;
        if let Some(mut old_slot) = self.delayed_slot.take() {
            old_slot.zeroize();
        }

        Ok((
            PqRatchetFrame {
                epoch_id,
                nonce: *nonce,
                mlkem768_ct: *mlkem768_ct,
                header_bind_tag: tag,
            },
            aead_key,
        ))
    }

    pub fn advance_recv(
        &mut self,
        frame: &PqRatchetFrame,
        mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
    ) -> Result<[u8; PQ_RATCHET_KEY_LEN], PqOnionError> {
        if self.expected_epoch == u64::MAX || frame.epoch_id == u64::MAX {
            return Err(PqOnionError::EpochOverflow);
        }
        if frame.epoch_id == self.expected_epoch {
            let mut next_tr = pq_ratchet_next_transcript(
                &self.transcript,
                frame.epoch_id,
                &frame.nonce,
                &frame.mlkem768_ct,
            );
            let (mut next_chain, mut aead_key) =
                pq_ratchet_kdf(&self.chain_key, mlkem768_ss, &next_tr);
            let mut expected_tag = pq_ratchet_header_bind_tag(&aead_key, &next_tr);
            let tag_valid = ct_eq_bytes(&frame.header_bind_tag, &expected_tag);
            zeroize_bytes(&mut expected_tag);
            if !tag_valid {
                zeroize_bytes(&mut next_tr);
                zeroize_bytes(&mut next_chain);
                zeroize_bytes(&mut aead_key);
                return Err(PqOnionError::MacVerificationFailed);
            }
            zeroize_bytes(&mut self.chain_key);
            self.chain_key = next_chain;
            self.transcript = next_tr;
            self.last_accepted_epoch = Some(frame.epoch_id);
            self.expected_epoch = frame.epoch_id + 1;
            if let Some(slot) = &self.delayed_slot
                && slot.epoch_id < self.expected_epoch - 1
                && let Some(mut evicted) = self.delayed_slot.take()
            {
                evicted.zeroize();
            }
            return Ok(aead_key);
        }

        if self.expected_epoch > 0 && frame.epoch_id == self.expected_epoch - 1 {
            if let Some(slot) = &mut self.delayed_slot
                && slot.epoch_id == frame.epoch_id
            {
                if slot.consumed {
                    return Err(PqOnionError::EpochReplayDetected);
                }
                let mut next_tr = pq_ratchet_next_transcript(
                    &slot.transcript,
                    frame.epoch_id,
                    &frame.nonce,
                    &frame.mlkem768_ct,
                );
                let (mut next_chain, mut aead_key) =
                    pq_ratchet_kdf(&slot.chain_key, mlkem768_ss, &next_tr);
                let mut expected_tag = pq_ratchet_header_bind_tag(&aead_key, &next_tr);
                let tag_valid = ct_eq_bytes(&frame.header_bind_tag, &expected_tag);
                zeroize_bytes(&mut next_tr);
                zeroize_bytes(&mut next_chain);
                zeroize_bytes(&mut expected_tag);
                if !tag_valid {
                    zeroize_bytes(&mut aead_key);
                    return Err(PqOnionError::MacVerificationFailed);
                }
                slot.zeroize();
                return Ok(aead_key);
            }
            if self.last_accepted_epoch == Some(frame.epoch_id) {
                return Err(PqOnionError::EpochReplayDetected);
            }
            return Err(PqOnionError::EpochMonotonicityViolation);
        }

        Err(PqOnionError::EpochMonotonicityViolation)
    }

    pub fn advance_recv_bytes(
        &mut self,
        payload: &[u8],
        mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
    ) -> Result<[u8; PQ_RATCHET_KEY_LEN], PqOnionError> {
        let frame = PqRatchetFrame::decode(payload)?;
        self.advance_recv(&frame, mlkem768_ss)
    }

    pub fn zeroize(&mut self) {
        zeroize_bytes(&mut self.chain_key);
        zeroize_bytes(&mut self.transcript);
        if let Some(mut slot) = self.delayed_slot.take() {
            slot.zeroize();
        }
        self.expected_epoch = 0;
        self.last_accepted_epoch = None;
    }
}

impl Drop for PqEpochRatchetChannel {
    fn drop(&mut self) {
        self.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), PqOnionError> {
        if cond {
            Ok(())
        } else {
            Err(PqOnionError::VerificationFailed)
        }
    }

    fn make_ct(seed: u8) -> [u8; MLKEM768_CT_BYTES] {
        let mut ct = [0u8; MLKEM768_CT_BYTES];
        let mut i = 0usize;
        while i < ct.len() {
            ct[i] = seed.wrapping_add((i.wrapping_mul(29).wrapping_add(7)) as u8);
            i += 1;
        }
        ct
    }

    #[test]
    fn test_sha3_256_empty_kat() -> Result<(), PqOnionError> {
        let got = sha3_256(b"");
        let exp: [u8; 32] = [
            0xa7, 0xff, 0xc6, 0xf8, 0xbf, 0x1e, 0xd7, 0x66,
            0x51, 0xc1, 0x47, 0x56, 0xa0, 0x61, 0xd6, 0x62,
            0xf5, 0x80, 0xff, 0x4d, 0xe4, 0x3b, 0x49, 0xfa,
            0x82, 0xd8, 0x0a, 0x4b, 0x80, 0xf8, 0x43, 0x4a,
        ];
        ensure(got == exp)?;
        let abc = sha3_256(b"abc");
        let exp_abc: [u8; 32] = [
            0x3a, 0x98, 0x5d, 0xa7, 0x4f, 0xe2, 0x25, 0xb2,
            0x04, 0x5c, 0x17, 0x2d, 0x6b, 0xd3, 0x90, 0xbd,
            0x85, 0x5f, 0x08, 0x6e, 0x3e, 0x9d, 0x52, 0x5b,
            0x46, 0xbf, 0xe2, 0x45, 0x11, 0x43, 0x15, 0x32,
        ];
        ensure(abc == exp_abc)
    }

    #[test]
    fn test_shake256_empty_kat() -> Result<(), PqOnionError> {
        let mut got = [0u8; 32];
        shake256(b"", &mut got);
        let exp: [u8; 32] = [
            0x46, 0xb9, 0xdd, 0x2b, 0x0b, 0xa8, 0x8d, 0x13,
            0x23, 0x3b, 0x3f, 0xeb, 0x74, 0x3e, 0xeb, 0x24,
            0x3f, 0xcd, 0x52, 0xea, 0x62, 0xb8, 0x1b, 0x82,
            0xb5, 0x0c, 0x27, 0x64, 0x6e, 0xd5, 0x76, 0x2f,
        ];
        ensure(got == exp)?;
        let mut wide = [0u8; 200];
        shake256(b"abc", &mut wide);
        ensure(wide[..32] != wide[136..168])
    }

    #[test]
    fn test_pq_ratchet_framing_and_ipv6_mtu() -> Result<(), PqOnionError> {
        const { assert!(PQ_RATCHET_PAYLOAD_LEN == 1120); }
        const { assert!(WIRE_HEADER_LEN + PQ_RATCHET_PAYLOAD_LEN == 1152); }
        const { assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU); }
        let frame = PqRatchetFrame {
            epoch_id: 0x0102_0304_0506_0708,
            nonce: [0x1A; PQ_RATCHET_NONCE_LEN],
            mlkem768_ct: make_ct(0x33),
            header_bind_tag: [0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE],
        };
        let mut buf = [0u8; PQ_RATCHET_PAYLOAD_LEN];
        let written = frame.encode(&mut buf)?;
        ensure(written == 1120)?;
        ensure(buf[0..8] == frame.epoch_id.to_be_bytes())?;
        ensure(buf[8..24] == frame.nonce)?;
        ensure(buf[24..1112] == frame.mlkem768_ct)?;
        ensure(buf[1112..1120] == frame.header_bind_tag)?;
        let decoded = PqRatchetFrame::decode(&buf)?;
        ensure(decoded == frame)
    }

    #[test]
    fn test_pq_ratchet_multi_epoch_round_trip() -> Result<(), PqOnionError> {
        let root = [0xA5; PQ_RATCHET_KEY_LEN];
        let tr0 = [0x5A; PQ_RATCHET_KEY_LEN];
        let mut tx = PqEpochRatchetChannel::new(root, tr0, 0);
        let mut rx = PqEpochRatchetChannel::new(root, tr0, 0);
        let mut prev_key = [0u8; PQ_RATCHET_KEY_LEN];
        let mut ep = 0u64;
        while ep < 8 {
            let nonce = [0x40u8.wrapping_add(ep as u8); PQ_RATCHET_NONCE_LEN];
            let ct = make_ct(ep as u8);
            let ss = [0x90u8.wrapping_add(ep as u8); MLKEM768_SS_BYTES];
            let (frame, k_tx) = tx.advance_send(&nonce, &ct, &ss)?;
            let mut wire = [0u8; PQ_RATCHET_PAYLOAD_LEN];
            let n = frame.encode(&mut wire)?;
            let k_rx = rx.advance_recv_bytes(&wire[..n], &ss)?;
            ensure(k_tx == k_rx)?;
            ensure(k_tx != prev_key)?;
            ensure(tx.transcript() == rx.transcript())?;
            ensure(tx.expected_epoch() == ep + 1)?;
            ensure(rx.expected_epoch() == ep + 1)?;
            prev_key = k_tx;
            ep += 1;
        }
        Ok(())
    }

    #[test]
    fn adv_pq_ratchet_replay_rejection() -> Result<(), PqOnionError> {
        let mut tx = PqEpochRatchetChannel::new([0x11; 32], [0x22; 32], 0);
        let mut rx = PqEpochRatchetChannel::new([0x11; 32], [0x22; 32], 0);
        let ss0 = [0x33; 32];
        let (f0, k0) = tx.advance_send(&[0x01; 16], &make_ct(1), &ss0)?;
        ensure(rx.advance_recv(&f0, &ss0)? == k0)?;
        ensure(rx.advance_recv(&f0, &ss0) == Err(PqOnionError::EpochReplayDetected))?;
        ensure(rx.expected_epoch() == 1)
    }

    #[test]
    fn adv_pq_ratchet_epoch_downgrade_rejection() -> Result<(), PqOnionError> {
        let mut tx = PqEpochRatchetChannel::new([0x12; 32], [0x34; 32], 0);
        let mut rx = PqEpochRatchetChannel::new([0x12; 32], [0x34; 32], 0);
        let (f0, _) = tx.advance_send(&[0x01; 16], &make_ct(1), &[0x10; 32])?;
        let (f1, _) = tx.advance_send(&[0x02; 16], &make_ct(2), &[0x20; 32])?;
        let (f2, _) = tx.advance_send(&[0x03; 16], &make_ct(3), &[0x30; 32])?;
        let _ = rx.advance_recv(&f0, &[0x10; 32])?;
        let _ = rx.advance_recv(&f1, &[0x20; 32])?;
        let _ = rx.advance_recv(&f2, &[0x30; 32])?;
        ensure(rx.advance_recv(&f0, &[0x10; 32]) == Err(PqOnionError::EpochMonotonicityViolation))?;
        let mut f_future = f2;
        f_future.epoch_id = 4;
        ensure(
            rx.advance_recv(&f_future, &[0x30; 32])
                == Err(PqOnionError::EpochMonotonicityViolation),
        )?;
        ensure(rx.expected_epoch() == 3)
    }

    #[test]
    fn test_pq_ratchet_bounded_1_epoch_reorder_once_then_reject() -> Result<(), PqOnionError> {
        let root = [0x44; 32];
        let tr0 = [0x55; 32];
        let mut tx = PqEpochRatchetChannel::new(root, tr0, 0);
        let mut rx = PqEpochRatchetChannel::new(root, tr0, 0);
        let ss0 = [0x61; 32];
        let ss1 = [0x62; 32];
        let (f0, k0) = tx.advance_send(&[0xA0; 16], &make_ct(10), &ss0)?;
        let (ck1, tr1, _) = tx.snapshot_chain_and_transcript();
        let (f1, k1) = tx.advance_send(&[0xA1; 16], &make_ct(11), &ss1)?;

        rx.park_current_epoch_and_advance(ck1, tr1)?;
        ensure(rx.expected_epoch() == 1)?;
        ensure(rx.has_unconsumed_delayed_epoch())?;

        let mut f0_bad_tag = f0;
        f0_bad_tag.header_bind_tag[0] ^= 0x01;
        ensure(rx.advance_recv(&f0_bad_tag, &ss0) == Err(PqOnionError::MacVerificationFailed))?;
        ensure(rx.has_unconsumed_delayed_epoch())?;

        ensure(rx.advance_recv(&f0, &ss0)? == k0)?;
        ensure(!rx.has_unconsumed_delayed_epoch())?;
        ensure(rx.advance_recv(&f0, &ss0) == Err(PqOnionError::EpochReplayDetected))?;

        ensure(rx.advance_recv(&f1, &ss1)? == k1)?;
        ensure(rx.expected_epoch() == 2)?;

        let mut tx2 = PqEpochRatchetChannel::new([0xA5; 32], [0x5A; 32], 0);
        let (f_kat, k_kat) = tx2.advance_send(&[0x80; 16], &make_ct(0), &[0x90; 32])?;
        ensure(tx2.transcript()[..8] == [0x31, 0x6b, 0x93, 0xae, 0x14, 0x0b, 0x34, 0x6c])?;
        ensure(k_kat[..8] == [0x5c, 0x49, 0x30, 0x89, 0xb1, 0xe7, 0xe9, 0x5a])?;
        ensure(f_kat.header_bind_tag == [0xd7, 0x09, 0xdb, 0x9b, 0xcc, 0x19, 0x5b, 0xd5])
    }

    #[test]
    fn adv_pq_ratchet_header_1bit_tamper_rejected() -> Result<(), PqOnionError> {
        let mut tx = PqEpochRatchetChannel::new([0x71; 32], [0x72; 32], 5);
        let mut rx = PqEpochRatchetChannel::new([0x71; 32], [0x72; 32], 5);
        let ss = [0x73; 32];
        let (f, k) = tx.advance_send(&[0x74; 16], &make_ct(7), &ss)?;

        let mut bad_epoch = f;
        bad_epoch.epoch_id ^= 1;
        ensure(rx.advance_recv(&bad_epoch, &ss) == Err(PqOnionError::EpochMonotonicityViolation))?;

        let mut bad_nonce = f;
        bad_nonce.nonce[3] ^= 0x01;
        ensure(rx.advance_recv(&bad_nonce, &ss) == Err(PqOnionError::MacVerificationFailed))?;

        let mut bad_tag = f;
        bad_tag.header_bind_tag[7] ^= 0x80;
        ensure(rx.advance_recv(&bad_tag, &ss) == Err(PqOnionError::MacVerificationFailed))?;

        ensure(rx.expected_epoch() == 5)?;
        ensure(rx.advance_recv(&f, &ss)? == k)
    }

    #[test]
    fn adv_pq_ratchet_ciphertext_1bit_tamper_rejected() -> Result<(), PqOnionError> {
        let mut tx = PqEpochRatchetChannel::new([0x81; 32], [0x82; 32], 0);
        let mut rx = PqEpochRatchetChannel::new([0x81; 32], [0x82; 32], 0);
        let ss = [0x83; 32];
        let (f, k) = tx.advance_send(&[0x84; 16], &make_ct(9), &ss)?;

        let mut bad_ct = f;
        bad_ct.mlkem768_ct[512] ^= 0x01;
        ensure(rx.advance_recv(&bad_ct, &ss) == Err(PqOnionError::MacVerificationFailed))?;
        let mut ss_bad = ss;
        ss_bad[0] ^= 0xFF;
        ensure(rx.advance_recv(&bad_ct, &ss_bad) == Err(PqOnionError::MacVerificationFailed))?;
        ensure(rx.expected_epoch() == 0)?;
        ensure(rx.advance_recv(&f, &ss)? == k)
    }

    #[test]
    fn adv_pq_ratchet_oversized_and_undersized_payload_rejected() -> Result<(), PqOnionError> {
        let mut rx = PqEpochRatchetChannel::new([0x21; 32], [0x22; 32], 0);
        let ss = [0x23; 32];
        ensure(PqRatchetFrame::decode(&[]).is_err())?;
        ensure(
            PqRatchetFrame::decode(&[0u8; PQ_RATCHET_PAYLOAD_LEN - 1])
                == Err(PqOnionError::InvalidWireFrame),
        )?;
        ensure(
            PqRatchetFrame::decode(&[0u8; PQ_RATCHET_PAYLOAD_LEN + 1])
                == Err(PqOnionError::InvalidWireFrame),
        )?;
        ensure(
            rx.advance_recv_bytes(&[0u8; IPV6_MIN_MTU], &ss) == Err(PqOnionError::InvalidWireFrame),
        )?;
        let mut short_out = [0u8; PQ_RATCHET_PAYLOAD_LEN - 1];
        let dummy = PqRatchetFrame {
            epoch_id: 0,
            nonce: [0; 16],
            mlkem768_ct: [0; MLKEM768_CT_BYTES],
            header_bind_tag: [0; 8],
        };
        ensure(dummy.encode(&mut short_out) == Err(PqOnionError::InvalidWireFrame))
    }

    #[test]
    fn adv_pq_ratchet_u64_max_overflow_guard() -> Result<(), PqOnionError> {
        let mut tx = PqEpochRatchetChannel::new([0x91; 32], [0x92; 32], u64::MAX - 1);
        let mut rx = PqEpochRatchetChannel::new([0x91; 32], [0x92; 32], u64::MAX - 1);
        let ss = [0x93; 32];
        let (f_last, k_last) = tx.advance_send(&[0x01; 16], &make_ct(1), &ss)?;
        ensure(rx.advance_recv(&f_last, &ss)? == k_last)?;
        ensure(tx.expected_epoch() == u64::MAX)?;
        ensure(rx.expected_epoch() == u64::MAX)?;
        ensure(
            tx.advance_send(&[0x02; 16], &make_ct(2), &ss) == Err(PqOnionError::EpochOverflow),
        )?;
        ensure(rx.advance_recv(&f_last, &ss) == Err(PqOnionError::EpochOverflow))?;
        ensure(
            rx.park_current_epoch_and_advance([0; 32], [0; 32]) == Err(PqOnionError::EpochOverflow),
        )
    }

    #[test]
    fn test_pq_ratchet_pcs_recovery_on_next_epoch() -> Result<(), PqOnionError> {
        let root = [0xC1; 32];
        let tr0 = [0xC2; 32];
        let mut tx = PqEpochRatchetChannel::new(root, tr0, 0);
        let mut rx = PqEpochRatchetChannel::new(root, tr0, 0);
        let ss0 = [0xD0; 32];
        let (f0, k0) = tx.advance_send(&[0x01; 16], &make_ct(1), &ss0)?;
        ensure(rx.advance_recv(&f0, &ss0)? == k0)?;

        let (stolen_ck, stolen_tr, stolen_ep) = rx.snapshot_chain_and_transcript();
        let mut attacker = PqEpochRatchetChannel::new(stolen_ck, stolen_tr, stolen_ep);

        let ss1_real = [0xE7; 32];
        let ss1_guess = [0x01; 32];
        let (f1, k1_tx) = tx.advance_send(&[0x02; 16], &make_ct(2), &ss1_real)?;
        let k1_rx = rx.advance_recv(&f1, &ss1_real)?;
        ensure(k1_tx == k1_rx)?;
        ensure(attacker.advance_recv(&f1, &ss1_guess) == Err(PqOnionError::MacVerificationFailed))?;
        let next_tr = pq_ratchet_next_transcript(&stolen_tr, f1.epoch_id, &f1.nonce, &f1.mlkem768_ct);
        let (_, k1_atk) = pq_ratchet_kdf(&stolen_ck, &ss1_guess, &next_tr);
        ensure(k1_atk != k1_tx)?;
        attacker.zeroize();
        ensure(attacker.expected_epoch() == 0)
    }
}
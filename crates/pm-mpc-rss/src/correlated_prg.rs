use crate::field_fp61_ext2::{Fp61, Fp61Ext2};
use crate::rss_shares::RssShareExt2;
use crate::PartyId;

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

pub const DOMAIN_ZERO_FP61: u8 = 0x01;
pub const DOMAIN_ZERO_EXT2: u8 = 0x02;
pub const DOMAIN_RAND_RSS_EXT2: u8 = 0x03;
pub const DOMAIN_MAC_CHECK_BLIND: u8 = 0x04;
pub const DOMAIN_DEALER_PRG: u8 = 0x05;
pub const DOMAIN_COINFLIP_CHI: u8 = 0x06;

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
    let n = if block.len() < BLOCK_LEN {
        block.len()
    } else {
        BLOCK_LEN
    };
    padded[..n].copy_from_slice(&block[..n]);
    let mut words = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let base = i * 4;
        words[i] = u32::from_le_bytes([
            padded[base],
            padded[base + 1],
            padded[base + 2],
            padded[base + 3],
        ]);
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

    fn root_block_bytes(&self, output_block_counter: u64) -> [u8; 64] {
        let words = blake3_compress(
            &self.input_cv,
            &self.block_words,
            output_block_counter,
            self.block_len,
            self.flags | ROOT,
        );
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 {
            let le = words[i].to_le_bytes();
            let base = i * 4;
            out[base] = le[0];
            out[base + 1] = le[1];
            out[base + 2] = le[2];
            out[base + 3] = le[3];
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
    let mut blocks_compressed = 0u32;
    while chunk.len().saturating_sub(pos) > BLOCK_LEN {
        let words = block_bytes_to_words(&chunk[pos..pos + BLOCK_LEN]);
        let fl = if blocks_compressed == 0 {
            CHUNK_START
        } else {
            0
        };
        cv = first_8_words(blake3_compress(&cv, &words, chunk_counter, BLOCK_LEN as u32, fl));
        pos += BLOCK_LEN;
        blocks_compressed += 1;
    }
    let rem = &chunk[pos..];
    let words = block_bytes_to_words(rem);
    let fl = CHUNK_END
        | if blocks_compressed == 0 {
            CHUNK_START
        } else {
            0
        };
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
        let mut total_chunks = chunk_counter;
        while (total_chunks & 1) == 0 && stack_len > 0 {
            stack_len -= 1;
            new_cv = parent_output(cv_stack[stack_len], new_cv).chaining_value();
            total_chunks >>= 1;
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

fn fold_32bytes_to_fp61(buf: &[u8; 32]) -> Fp61 {
    let w0 = u64::from_le_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ]);
    let w1 = u64::from_le_bytes([
        buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15],
    ]);
    let w2 = u64::from_le_bytes([
        buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23],
    ]);
    let w3 = u64::from_le_bytes([
        buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31],
    ]);
    Fp61::from_u256_limbs_reduced(w0, w1, w2, w3)
}

fn fold_64bytes_to_ext2(buf: &[u8; 64]) -> Fp61Ext2 {
    let mut lo = [0u8; 32];
    let mut hi = [0u8; 32];
    lo.copy_from_slice(&buf[..32]);
    hi.copy_from_slice(&buf[32..64]);
    Fp61Ext2::new(fold_32bytes_to_fp61(&lo), fold_32bytes_to_fp61(&hi))
}

fn derive_block_64(
    seed: &[u8; 32],
    session_id: u64,
    domain_tag: u8,
    round_nonce: u64,
    item_index: u64,
) -> [u8; 64] {
    let mut input = [0u8; 57];
    input[0..32].copy_from_slice(seed);
    input[32..40].copy_from_slice(&session_id.to_le_bytes());
    input[40] = domain_tag;
    input[41..49].copy_from_slice(&round_nonce.to_le_bytes());
    input[49..57].copy_from_slice(&item_index.to_le_bytes());
    blake3_hash_512(&input)
}

pub fn derive_fp61_from_seed(
    seed: &[u8; 32],
    session_id: u64,
    domain_tag: u8,
    round_nonce: u64,
    item_index: u64,
) -> Fp61 {
    let block = derive_block_64(seed, session_id, domain_tag, round_nonce, item_index);
    let mut half = [0u8; 32];
    half.copy_from_slice(&block[..32]);
    fold_32bytes_to_fp61(&half)
}

pub fn derive_ext2_from_seed(
    seed: &[u8; 32],
    session_id: u64,
    domain_tag: u8,
    round_nonce: u64,
    item_index: u64,
) -> Fp61Ext2 {
    let block = derive_block_64(seed, session_id, domain_tag, round_nonce, item_index);
    fold_64bytes_to_ext2(&block)
}

#[derive(Clone, Debug)]
pub struct Blake3Prg {
    seed: [u8; 32],
    session_id: u64,
    counter: u64,
}

impl Blake3Prg {
    pub const fn new(seed: [u8; 32], session_id: u64) -> Self {
        Self {
            seed,
            session_id,
            counter: 0,
        }
    }

    pub fn next_bytes_32(&mut self) -> [u8; 32] {
        let block = derive_block_64(&self.seed, self.session_id, DOMAIN_DEALER_PRG, 0, self.counter);
        self.counter = self.counter.wrapping_add(1);
        let mut out = [0u8; 32];
        out.copy_from_slice(&block[..32]);
        out
    }

    pub fn next_fp61(&mut self) -> Fp61 {
        let bytes = self.next_bytes_32();
        fold_32bytes_to_fp61(&bytes)
    }

    pub fn next_ext2(&mut self) -> Fp61Ext2 {
        let block = derive_block_64(&self.seed, self.session_id, DOMAIN_DEALER_PRG, 0, self.counter);
        self.counter = self.counter.wrapping_add(1);
        fold_64bytes_to_ext2(&block)
    }
}

#[derive(Clone, Debug)]
pub struct PairwiseZeroPrg {
    party: PartyId,
    session_id: u64,
    seed_prev: [u8; 32],
    seed_next: [u8; 32],
}

impl PairwiseZeroPrg {
    pub const fn new(
        party: PartyId,
        session_id: u64,
        seed_prev: [u8; 32],
        seed_next: [u8; 32],
    ) -> Self {
        Self {
            party,
            session_id,
            seed_prev,
            seed_next,
        }
    }

    pub const fn from_ring_seeds(
        session_id: u64,
        seed_01: [u8; 32],
        seed_12: [u8; 32],
        seed_20: [u8; 32],
    ) -> [Self; 3] {
        [
            Self::new(PartyId::P0, session_id, seed_20, seed_01),
            Self::new(PartyId::P1, session_id, seed_01, seed_12),
            Self::new(PartyId::P2, session_id, seed_12, seed_20),
        ]
    }

    pub const fn party(&self) -> PartyId {
        self.party
    }

    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn zero_share_fp61(&self, round_nonce: u64, item_index: u64) -> Fp61 {
        let r_next = derive_fp61_from_seed(
            &self.seed_next,
            self.session_id,
            DOMAIN_ZERO_FP61,
            round_nonce,
            item_index,
        );
        let r_prev = derive_fp61_from_seed(
            &self.seed_prev,
            self.session_id,
            DOMAIN_ZERO_FP61,
            round_nonce,
            item_index,
        );
        r_next.sub(r_prev)
    }

    pub fn zero_share_ext2(&self, domain_tag: u8, round_nonce: u64, item_index: u64) -> Fp61Ext2 {
        let r_next = derive_ext2_from_seed(
            &self.seed_next,
            self.session_id,
            domain_tag,
            round_nonce,
            item_index,
        );
        let r_prev = derive_ext2_from_seed(
            &self.seed_prev,
            self.session_id,
            domain_tag,
            round_nonce,
            item_index,
        );
        r_next.sub(r_prev)
    }

    pub fn sample_random_rss_ext2(&self, round_nonce: u64, item_index: u64) -> RssShareExt2 {
        let share_a = derive_ext2_from_seed(
            &self.seed_prev,
            self.session_id,
            DOMAIN_RAND_RSS_EXT2,
            round_nonce,
            item_index,
        );
        let share_b = derive_ext2_from_seed(
            &self.seed_next,
            self.session_id,
            DOMAIN_RAND_RSS_EXT2,
            round_nonce,
            item_index,
        );
        RssShareExt2 { share_a, share_b }
    }
}

pub fn commit_mac_discrepancy(
    session_id: u64,
    check_seq: u64,
    party: PartyId,
    sigma_hat: Fp61Ext2,
    blinding_nonce: &[u8; 32],
) -> [u8; 32] {
    let prefix = b"pm:mpc-rss:mac-commit:v1";
    let mut msg = [0u8; 24 + 8 + 8 + 1 + 16 + 32];
    msg[0..24].copy_from_slice(prefix);
    msg[24..32].copy_from_slice(&session_id.to_le_bytes());
    msg[32..40].copy_from_slice(&check_seq.to_le_bytes());
    msg[40] = party.as_u8();
    msg[41..57].copy_from_slice(&sigma_hat.to_le_bytes());
    msg[57..89].copy_from_slice(blinding_nonce);
    blake3_hash_256(&msg)
}

pub fn commit_coinflip_seed(
    session_id: u64,
    check_seq: u64,
    party: PartyId,
    seed: &[u8; 32],
) -> [u8; 32] {
    let prefix = b"pm:mpc-rss:coin-commit:1";
    let mut msg = [0u8; 24 + 8 + 8 + 1 + 32];
    msg[0..24].copy_from_slice(prefix);
    msg[24..32].copy_from_slice(&session_id.to_le_bytes());
    msg[32..40].copy_from_slice(&check_seq.to_le_bytes());
    msg[40] = party.as_u8();
    msg[41..73].copy_from_slice(seed);
    blake3_hash_256(&msg)
}

pub fn combine_coinflip_seeds(
    session_id: u64,
    check_seq: u64,
    seeds: &[[u8; 32]; 3],
) -> [u8; 32] {
    let prefix = b"pm:mpc-rss:coinflip:v1!!";
    let mut msg = [0u8; 24 + 8 + 8 + 96];
    msg[0..24].copy_from_slice(prefix);
    msg[24..32].copy_from_slice(&session_id.to_le_bytes());
    msg[32..40].copy_from_slice(&check_seq.to_le_bytes());
    msg[40..72].copy_from_slice(&seeds[0]);
    msg[72..104].copy_from_slice(&seeds[1]);
    msg[104..136].copy_from_slice(&seeds[2]);
    blake3_hash_256(&msg)
}

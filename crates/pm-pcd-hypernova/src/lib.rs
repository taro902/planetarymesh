#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod ccs_instance;
pub mod dedup_merkle;
pub mod hypernova_fold;
pub mod whir_rate_shrink;
pub mod wire_pcd;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_pcd_wire_and_ccs.rs"]
mod kani_proofs;

pub const P61: u64 = (1u64 << 61) - 1;
pub const INV4_FP61: u64 = 1u64 << 59;
pub const INV24_FP61: u64 = 1_633_305_464_859_699_882;
pub const NEG_INV6_FP61: u64 = 384_307_168_202_282_325;

pub const OMEGA_14_C0: u64 = 1_956_871_666_301_528_361;
pub const OMEGA_14_C1: u64 = 488_308_192_122_323_366;

pub const NU_PCD: usize = 10;
pub const N_PCD: usize = 1usize << NU_PCD;
pub const NU_COMPAT: usize = 8;
pub const N_COMPAT: usize = 1usize << NU_COMPAT;
pub const K_ARY: usize = 4;
pub const DEG_CCS: usize = 3;
pub const CCS_SOUNDNESS_NUMERATOR: u64 = 44;
pub const POW_GRINDING_BITS_PROD: u8 = 20;

pub const WHIR_R0_DOMAIN: usize = 16_384;
pub const WHIR_R0_COSETS: usize = 4_096;
pub const WHIR_R0_HEIGHT: u8 = 12;
pub const WHIR_R0_QUERIES: usize = 40;

pub const WHIR_R1_DOMAIN: usize = 8_192;
pub const WHIR_R1_COSETS: usize = 2_048;
pub const WHIR_R1_HEIGHT: u8 = 11;
pub const WHIR_R1_QUERIES: usize = 32;

pub const WHIR_R2_DOMAIN: usize = 4_096;
pub const WHIR_R2_COSETS: usize = 1_024;
pub const WHIR_R2_HEIGHT: u8 = 10;
pub const WHIR_R2_QUERIES: usize = 28;

pub const WHIR_FINAL_POLY_COEFFS: usize = 16;

pub const MAX_PROOF_BYTES_N1024: usize = 26_000;
pub const MAX_PROOF_BYTES_N256: usize = 19_500;

pub const SAB_CL14_WORD_OFFSET: usize = 448;
pub const SAB_CL14_WORD_COUNT: usize = 32;
pub const SAB_CL14_MAGIC: u32 = 0x504D_484E;
pub const SAB_CL14_VERSION: u32 = 1;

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
const COUNTER_LEAF_DOMAIN: u64 = 0x4C45_4146;
const COUNTER_NODE_DOMAIN: u64 = 0x4E4F_4445;
const COUNTER_POW_DOMAIN: u64 = 0x504F_5732;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PcdError {
    NonCanonicalFieldElement,
    ZeroInverse,
    InvalidNuParameter,
    InvalidDimension,
    InvalidCosetIndex,
    InvalidSlotIndex,
    InvalidDagInterval,
    CcsUnsatisfied,
    SumcheckVerificationFailed,
    MerkleProofInvalid,
    PowVerificationFailed,
    WhirFoldingMismatch,
    FinalPolyMismatch,
    ProofSizeBudgetExceeded,
    InvalidProofEncoding,
    InvalidWireFrame,
    DuplicateConflictingChunk,
    IncompleteProofStream,
    InvalidTelemetryBuffer,
    InvalidTelemetryHeader,
    VerificationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Fp61(u64);

impl Fp61 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const TWO: Self = Self(2);
    pub const THREE: Self = Self(3);

    #[inline]
    pub const fn raw(self) -> u64 {
        self.0
    }

    #[inline]
    pub const fn from_raw_u64(v: u64) -> Result<Self, PcdError> {
        if v >= P61 {
            Err(PcdError::NonCanonicalFieldElement)
        } else {
            Ok(Self(v))
        }
    }

    #[inline]
    pub const fn from_u64_reduced(v: u64) -> Self {
        let lo = v & P61;
        let hi = v >> 61;
        let s = lo + hi;
        if s >= P61 {
            Self(s - P61)
        } else {
            Self(s)
        }
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        let s = self.0 + rhs.0;
        if s >= P61 {
            Self(s - P61)
        } else {
            Self(s)
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        if self.0 >= rhs.0 {
            Self(self.0 - rhs.0)
        } else {
            Self(self.0 + (P61 - rhs.0))
        }
    }

    #[inline]
    pub const fn neg(self) -> Self {
        if self.0 == 0 {
            Self(0)
        } else {
            Self(P61 - self.0)
        }
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let p = (self.0 as u128) * (rhs.0 as u128);
        let p_lo = (p & (P61 as u128)) as u64;
        let p_hi = (p >> 61) as u64;
        let s0 = p_lo + p_hi;
        let s1 = (s0 & P61) + (s0 >> 61);
        if s1 == P61 {
            Self(0)
        } else {
            Self(s1)
        }
    }

    pub const fn pow(self, mut exp: u64) -> Self {
        let mut acc = Self::ONE;
        let mut base = self;
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = acc.mul(base);
            }
            base = base.mul(base);
            exp >>= 1;
        }
        acc
    }

    pub const fn inv(self) -> Result<Self, PcdError> {
        if self.0 == 0 {
            return Err(PcdError::ZeroInverse);
        }
        Ok(self.pow(P61 - 2))
    }

    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    #[inline]
    pub const fn from_le_bytes(bytes: &[u8; 8]) -> Result<Self, PcdError> {
        Self::from_raw_u64(u64::from_le_bytes(*bytes))
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Fp61Ext2 {
    pub c0: Fp61,
    pub c1: Fp61,
}

impl Fp61Ext2 {
    pub const ZERO: Self = Self {
        c0: Fp61::ZERO,
        c1: Fp61::ZERO,
    };

    pub const ONE: Self = Self {
        c0: Fp61::ONE,
        c1: Fp61::ZERO,
    };

    pub const OMEGA_14: Self = Self {
        c0: Fp61(OMEGA_14_C0),
        c1: Fp61(OMEGA_14_C1),
    };

    #[inline]
    pub const fn new(c0: Fp61, c1: Fp61) -> Self {
        Self { c0, c1 }
    }

    #[inline]
    pub const fn from_base(c0: Fp61) -> Self {
        Self {
            c0,
            c1: Fp61::ZERO,
        }
    }

    #[inline]
    pub const fn to_ext2_words(self) -> [u64; 2] {
        [self.c0.raw(), self.c1.raw()]
    }

    #[inline]
    pub const fn from_ext2_words(words: [u64; 2]) -> Result<Self, PcdError> {
        let c0 = match Fp61::from_raw_u64(words[0]) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let c1 = match Fp61::from_raw_u64(words[1]) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        Ok(Self { c0, c1 })
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.add(rhs.c0),
            c1: self.c1.add(rhs.c1),
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.sub(rhs.c0),
            c1: self.c1.sub(rhs.c1),
        }
    }

    #[inline]
    pub const fn neg(self) -> Self {
        Self {
            c0: self.c0.neg(),
            c1: self.c1.neg(),
        }
    }

    #[inline]
    pub const fn mul_i(self) -> Self {
        Self {
            c0: self.c1.neg(),
            c1: self.c0,
        }
    }

    #[inline]
    pub const fn mul_neg_i(self) -> Self {
        Self {
            c0: self.c1,
            c1: self.c0.neg(),
        }
    }

    #[inline]
    pub const fn mul_base(self, s: Fp61) -> Self {
        Self {
            c0: self.c0.mul(s),
            c1: self.c1.mul(s),
        }
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let t0 = self.c0.mul(rhs.c0);
        let t1 = self.c1.mul(rhs.c1);
        let sa = self.c0.add(self.c1);
        let sb = rhs.c0.add(rhs.c1);
        let t2 = sa.mul(sb);
        Self {
            c0: t0.sub(t1),
            c1: t2.sub(t0).sub(t1),
        }
    }

    pub const fn pow(self, mut exp: u64) -> Self {
        let mut acc = Self::ONE;
        let mut base = self;
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = acc.mul(base);
            }
            base = base.mul(base);
            exp >>= 1;
        }
        acc
    }

    pub const fn inv(self) -> Result<Self, PcdError> {
        let norm = self.c0.mul(self.c0).add(self.c1.mul(self.c1));
        let inv_norm = match norm.inv() {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        Ok(Self {
            c0: self.c0.mul(inv_norm),
            c1: self.c1.neg().mul(inv_norm),
        })
    }

    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 16] {
        let b0 = self.c0.to_le_bytes();
        let b1 = self.c1.to_le_bytes();
        [
            b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7], b1[0], b1[1], b1[2], b1[3],
            b1[4], b1[5], b1[6], b1[7],
        ]
    }

    #[inline]
    pub const fn from_le_bytes(bytes: &[u8; 16]) -> Result<Self, PcdError> {
        let w0 = [
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ];
        let w1 = [
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ];
        let c0 = match Fp61::from_le_bytes(&w0) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let c1 = match Fp61::from_le_bytes(&w1) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        Ok(Self { c0, c1 })
    }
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

pub fn blake3_hash_coset4(coset: &[Fp61Ext2; 4]) -> [u8; 32] {
    let mut block = [0u8; 64];
    let mut k = 0usize;
    while k < 4 {
        let b = coset[k].to_le_bytes();
        let mut j = 0usize;
        while j < 16 {
            block[k * 16 + j] = b[j];
            j += 1;
        }
        k += 1;
    }
    let words = words_from_64(&block);
    let st = blake3_compress(
        &BLAKE3_IV,
        &words,
        COUNTER_LEAF_DOMAIN,
        64,
        FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
    );
    bytes32_from_state(&st)
}

pub fn blake3_hash_two_nodes(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut block = [0u8; 64];
    let mut i = 0usize;
    while i < 32 {
        block[i] = left[i];
        block[32 + i] = right[i];
        i += 1;
    }
    let words = words_from_64(&block);
    let st = blake3_compress(
        &BLAKE3_IV,
        &words,
        COUNTER_NODE_DOMAIN,
        64,
        FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
    );
    bytes32_from_state(&st)
}

#[inline]
pub fn blake3_pow_word0_single_block(challenge: &[u8; 32], nonce: u64) -> u32 {
    let mut words = [0u32; 16];
    let mut i = 0usize;
    while i < 8 {
        let o = i * 4;
        words[i] = u32::from_le_bytes([
            challenge[o],
            challenge[o + 1],
            challenge[o + 2],
            challenge[o + 3],
        ]);
        i += 1;
    }
    words[8] = nonce as u32;
    words[9] = (nonce >> 32) as u32;
    let st = blake3_compress(
        &BLAKE3_IV,
        &words,
        COUNTER_POW_DOMAIN,
        40,
        FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
    );
    st[0]
}

#[inline]
pub fn verify_pow_nonce(challenge: &[u8; 32], nonce: u64, pow_bits: u8) -> bool {
    if pow_bits == 0 {
        return true;
    }
    if pow_bits > 32 {
        return false;
    }
    let mask = if pow_bits == 32 {
        u32::MAX
    } else {
        (1u32 << pow_bits) - 1
    };
    (blake3_pow_word0_single_block(challenge, nonce) & mask) == 0
}

pub fn grind_pow_nonce(challenge: &[u8; 32], pow_bits: u8) -> Result<u64, PcdError> {
    if pow_bits == 0 {
        return Ok(0);
    }
    if pow_bits > 24 {
        return Err(PcdError::PowVerificationFailed);
    }
    let mask = (1u32 << pow_bits) - 1;
    let mut words = [0u32; 16];
    let mut i = 0usize;
    while i < 8 {
        let o = i * 4;
        words[i] = u32::from_le_bytes([
            challenge[o],
            challenge[o + 1],
            challenge[o + 2],
            challenge[o + 3],
        ]);
        i += 1;
    }
    let mut nonce = 0u64;
    let limit = 1u64 << (pow_bits as u32 + 5);
    while nonce < limit {
        words[8] = nonce as u32;
        words[9] = (nonce >> 32) as u32;
        let st = blake3_compress(
            &BLAKE3_IV,
            &words,
            COUNTER_POW_DOMAIN,
            40,
            FLAG_CHUNK_START | FLAG_CHUNK_END | FLAG_ROOT,
        );
        if (st[0] & mask) == 0 {
            return Ok(nonce);
        }
        nonce += 1;
    }
    Err(PcdError::PowVerificationFailed)
}

#[inline]
pub fn digest_to_ext2(digest: &[u8; 32]) -> Fp61Ext2 {
    let w0 = u64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    let w1 = u64::from_le_bytes([
        digest[8], digest[9], digest[10], digest[11], digest[12], digest[13], digest[14],
        digest[15],
    ]);
    Fp61Ext2::new(Fp61::from_u64_reduced(w0), Fp61::from_u64_reduced(w1))
}

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod dual_lpn_expander;
pub mod ggm_punctured_prf;
pub mod spdz_nparty_mac;
pub mod wire_pcg;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_pcg_ggm_bounds.rs"]
mod kani_proofs;

pub const P61: u64 = (1u64 << 61) - 1;
pub const HALF_P61: u64 = P61 / 2;

pub const PCG_COMPRESSION_FACTOR_NUM: u32 = 2;
pub const PCG_NUM_BLOCKS: usize = 192;
pub const PCG_GGM_DEPTH: usize = 14;
pub const PCG_BLOCK_SIZE: usize = 1usize << PCG_GGM_DEPTH;
pub const PCG_NOISE_VECTOR_LEN: usize = PCG_NUM_BLOCKS * PCG_BLOCK_SIZE;
pub const PCG_OUTPUT_CORRELATIONS: usize = PCG_NOISE_VECTOR_LEN / 2;
pub const PCG_EA_ROW_WEIGHT: usize = 8;
pub const PCG_PRANGE_ISD_SECURITY_BITS: u32 = 192;
pub const PCG_PUNCTURED_KEY_BYTES: usize = PCG_GGM_DEPTH * 16 + 10;
pub const PCG_TOTAL_SEED_BYTES: usize = PCG_NUM_BLOCKS * PCG_PUNCTURED_KEY_BYTES;
pub const PCG_BYTES_PER_CORRELATION: usize = 24;
pub const PCG_EXPANDED_OUTPUT_BYTES: usize = PCG_OUTPUT_CORRELATIONS * PCG_BYTES_PER_CORRELATION;

pub const MIN_PARTIES: usize = 3;
pub const MAX_PARTIES: usize = 16;

pub const SAB_CL13_WORD_OFFSET: usize = 416;
pub const SAB_CL13_WORD_COUNT: usize = 32;
pub const SAB_CL13_MAGIC: u32 = 0x504D_4534;
pub const SAB_CL13_VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PcgMpcError {
    NonCanonicalFieldElement,
    IndexOutOfBounds,
    InvalidPartyCount,
    InvalidPartyId,
    InvalidDimension,
    InvalidSeedLength,
    InvalidWireFrame,
    DuplicateConflictingChunk,
    IncompleteSeedStream,
    CommitmentMismatch,
    MacForgeryDetected,
    SessionAborted,
    InvalidTelemetryBuffer,
    InvalidTelemetryHeader,
    VerificationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Fp61(u64);

impl Fp61 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);

    #[inline]
    pub const fn raw(self) -> u64 {
        self.0
    }

    #[inline]
    pub const fn to_raw_u64(self) -> u64 {
        self.0
    }

    #[inline]
    pub const fn from_raw_u64(v: u64) -> Result<Self, PcgMpcError> {
        if v >= P61 {
            Err(PcgMpcError::NonCanonicalFieldElement)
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

    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    #[inline]
    pub const fn from_le_bytes(bytes: &[u8; 8]) -> Result<Self, PcgMpcError> {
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
    pub const fn from_ext2_words(words: [u64; 2]) -> Result<Self, PcgMpcError> {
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
        let c0 = t0.sub(t1);
        let c1 = t2.sub(t0).sub(t1);
        Self { c0, c1 }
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
    pub const fn from_le_bytes(bytes: &[u8; 16]) -> Result<Self, PcgMpcError> {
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

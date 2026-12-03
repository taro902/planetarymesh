use crate::{PMIR_MAGIC, PMIR_VERSION, RNS_SPLIT_K_CEILING};
use alloc::vec::Vec;

pub const PMIR_HEADER_BYTES: usize = 32;
pub const MAX_EPILOGUE_OPS: usize = 8;
pub const MAX_CERT_RULES: usize = 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PrecisionMode {
    Rns4Vec4 = 0,
    Rns5Fast = 1,
    Rns8Full = 2,
    Ozaki4Int8 = 3,
    Q824Fixed = 4,
}

impl PrecisionMode {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Rns4Vec4),
            1 => Some(Self::Rns5Fast),
            2 => Some(Self::Rns8Full),
            3 => Some(Self::Ozaki4Int8),
            4 => Some(Self::Q824Fixed),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PrologueOp {
    None = 0,
    DeQuantInt4 = 1,
    DeQuantInt8 = 2,
}

impl PrologueOp {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::DeQuantInt4),
            2 => Some(Self::DeQuantInt8),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EpilogueOp {
    BiasAdd = 1,
    SiluQ824 = 2,
    GeluQ824 = 3,
    ReQuantInt8 = 4,
    ClampSubnormalFtz = 5,
}

impl EpilogueOp {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::BiasAdd),
            2 => Some(Self::SiluQ824),
            3 => Some(Self::GeluQ824),
            4 => Some(Self::ReQuantInt8),
            5 => Some(Self::ClampSubnormalFtz),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RewriteRuleId {
    FuseDeQuantRns = 1,
    FuseMatMulBias = 2,
    FuseEpilogueSilu = 3,
    FuseEpilogueGelu = 4,
    FuseEpilogueReQuant = 5,
    ElideIdentityRoundtrip = 6,
    PromoteRns4FastPath = 7,
}

impl RewriteRuleId {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::FuseDeQuantRns),
            2 => Some(Self::FuseMatMulBias),
            3 => Some(Self::FuseEpilogueSilu),
            4 => Some(Self::FuseEpilogueGelu),
            5 => Some(Self::FuseEpilogueReQuant),
            6 => Some(Self::ElideIdentityRoundtrip),
            7 => Some(Self::PromoteRns4FastPath),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicroIrProgram {
    pub flags: u16,
    pub precision: PrecisionMode,
    pub prologue: PrologueOp,
    pub m: u32,
    pub n: u32,
    pub k: u32,
    pub k_split: u32,
    pub graph_fingerprint: u64,
    pub epilogue: Vec<EpilogueOp>,
    pub cert_rules: Vec<RewriteRuleId>,
}

impl MicroIrProgram {
    pub fn validate(&self) -> bool {
        if self.m == 0 || self.n == 0 || self.k == 0 || self.k_split == 0 {
            return false;
        }
        if self.k_split > self.k {
            return false;
        }
        if matches!(self.precision, PrecisionMode::Rns8Full | PrecisionMode::Rns5Fast)
            && self.k_split > RNS_SPLIT_K_CEILING
        {
            return false;
        }
        if self.epilogue.len() > MAX_EPILOGUE_OPS || self.cert_rules.len() > MAX_CERT_RULES {
            return false;
        }
        true
    }

    pub fn encode(&self) -> Option<Vec<u8>> {
        if !self.validate() {
            return None;
        }
        let total = PMIR_HEADER_BYTES + self.epilogue.len() + self.cert_rules.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&PMIR_MAGIC.to_le_bytes());
        out.extend_from_slice(&PMIR_VERSION.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.push(self.precision as u8);
        out.push(self.prologue as u8);
        out.push(self.epilogue.len() as u8);
        out.push(self.cert_rules.len() as u8);
        out.extend_from_slice(&self.m.to_le_bytes());
        out.extend_from_slice(&self.n.to_le_bytes());
        out.extend_from_slice(&self.k.to_le_bytes());
        out.extend_from_slice(&self.k_split.to_le_bytes());
        out.extend_from_slice(&(self.graph_fingerprint as u32).to_le_bytes());
        for &op in self.epilogue.iter() {
            out.push(op as u8);
        }
        for &rule in self.cert_rules.iter() {
            out.push(rule as u8);
        }
        Some(out)
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < PMIR_HEADER_BYTES {
            return None;
        }
        let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if magic != PMIR_MAGIC {
            return None;
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != PMIR_VERSION {
            return None;
        }
        let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
        let precision = PrecisionMode::from_u8(bytes[8])?;
        let prologue = PrologueOp::from_u8(bytes[9])?;
        let epi_len = bytes[10] as usize;
        let cert_len = bytes[11] as usize;
        if epi_len > MAX_EPILOGUE_OPS || cert_len > MAX_CERT_RULES {
            return None;
        }
        if bytes.len() != PMIR_HEADER_BYTES + epi_len + cert_len {
            return None;
        }
        let m = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let n = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let k = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let k_split = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        let fp_lo = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]) as u64;

        let mut epilogue = Vec::with_capacity(epi_len);
        for i in 0..epi_len {
            epilogue.push(EpilogueOp::from_u8(bytes[PMIR_HEADER_BYTES + i])?);
        }
        let mut cert_rules = Vec::with_capacity(cert_len);
        for i in 0..cert_len {
            cert_rules.push(RewriteRuleId::from_u8(bytes[PMIR_HEADER_BYTES + epi_len + i])?);
        }

        let prog = Self {
            flags,
            precision,
            prologue,
            m,
            n,
            k,
            k_split,
            graph_fingerprint: fp_lo,
            epilogue,
            cert_rules,
        };
        if !prog.validate() {
            return None;
        }
        Some(prog)
    }

    pub fn pipeline_cache_key(&self, adapter_fingerprint: u64) -> u64 {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325 ^ adapter_fingerprint;
        let mix_u32 = |acc: &mut u64, v: u32| {
            *acc ^= v as u64;
            *acc = acc.wrapping_mul(0x0000_0100_0000_01B3);
        };
        mix_u32(&mut h, self.precision as u32);
        mix_u32(&mut h, self.prologue as u32);
        mix_u32(&mut h, self.m);
        mix_u32(&mut h, self.n);
        mix_u32(&mut h, self.k);
        mix_u32(&mut h, self.k_split);
        for &op in self.epilogue.iter() {
            mix_u32(&mut h, op as u32);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn micro_ir_roundtrip_and_split_k_enforcement() {
        let prog = MicroIrProgram {
            flags: 1,
            precision: PrecisionMode::Rns8Full,
            prologue: PrologueOp::DeQuantInt4,
            m: 1024,
            n: 1024,
            k: 16384,
            k_split: 8192,
            graph_fingerprint: 0x1234_5678,
            epilogue: vec![EpilogueOp::BiasAdd, EpilogueOp::SiluQ824, EpilogueOp::ReQuantInt8],
            cert_rules: vec![
                RewriteRuleId::FuseDeQuantRns,
                RewriteRuleId::FuseMatMulBias,
                RewriteRuleId::FuseEpilogueSilu,
                RewriteRuleId::FuseEpilogueReQuant,
            ],
        };
        let Some(enc) = prog.encode() else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(enc.len(), PMIR_HEADER_BYTES + 3 + 4);
        assert_eq!(MicroIrProgram::decode(&enc), Some(prog));

        let invalid = MicroIrProgram {
            flags: 0,
            precision: PrecisionMode::Rns8Full,
            prologue: PrologueOp::None,
            m: 64,
            n: 64,
            k: 16384,
            k_split: 8193,
            graph_fingerprint: 0,
            epilogue: Vec::new(),
            cert_rules: Vec::new(),
        };
        assert!(invalid.encode().is_none());
    }
}
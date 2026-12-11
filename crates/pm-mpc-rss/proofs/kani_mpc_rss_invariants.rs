mod mpc_rss_kani_model {
    pub const P61: u64 = (1u64 << 61) - 1;
    pub const HALF_P61: u64 = P61 / 2;
    pub const WIRE_HEADER_LEN: usize = 32;
    pub const MAX_WIRE_PAYLOAD: usize = 1120;
    pub const MAX_WIRE_FRAME: usize = WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD;
    pub const IPV6_MIN_MTU: usize = 1280;
    pub const WIRE_SUBTAG_RSS_MPC: u8 = 0x03;
    pub const WIRE_SUBHEADER_LEN: usize = 16;
    pub const MSG_SHARE_BATCH: u8 = 0x01;
    pub const MSG_RESHARE_OPEN: u8 = 0x02;
    pub const MSG_MAC_CHECK: u8 = 0x03;
    pub const MSG_AUDIT_CHALLENGE: u8 = 0x04;
    pub const AUDIT_KIND_FREIVALDS: u8 = 0x01;
    pub const AUDIT_KIND_LOGUP: u8 = 0x02;
    pub const MAX_FP61_PER_FRAME: usize = 138;
    pub const MAX_EXT2_PER_FRAME: usize = 69;
    pub const AUDIT_FRAME_LEN: usize = 80;
    pub const KANI_FP61_CAP: usize = 4;
    pub const KANI_EXT2_CAP: usize = 2;

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum MpcRssError {
        NonCanonicalFieldElement,
        ReplicationMismatch,
        InvalidWireFrame,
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
        pub const fn from_i64(v: i64) -> Self {
            if v >= 0 {
                Self::from_u64_reduced(v as u64)
            } else {
                Self::from_u64_reduced(v.unsigned_abs()).neg()
            }
        }

        #[inline]
        pub const fn to_signed_centered(self) -> i64 {
            if self.0 <= HALF_P61 {
                self.0 as i64
            } else {
                (self.0 as i64) - (P61 as i64)
            }
        }

        #[inline]
        pub const fn to_le_bytes(self) -> [u8; 8] {
            self.0.to_le_bytes()
        }

        #[inline]
        pub const fn from_le_bytes(bytes: &[u8; 8]) -> Result<Self, MpcRssError> {
            let v = u64::from_le_bytes(*bytes);
            if v >= P61 {
                Err(MpcRssError::NonCanonicalFieldElement)
            } else {
                Ok(Self(v))
            }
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

        #[inline]
        pub const fn new(c0: Fp61, c1: Fp61) -> Self {
            Self { c0, c1 }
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
        pub const fn to_le_bytes(self) -> [u8; 16] {
            let b0 = self.c0.to_le_bytes();
            let b1 = self.c1.to_le_bytes();
            [
                b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7], b1[0], b1[1], b1[2], b1[3],
                b1[4], b1[5], b1[6], b1[7],
            ]
        }

        #[inline]
        pub const fn from_le_bytes(bytes: &[u8; 16]) -> Result<Self, MpcRssError> {
            let w0 = [
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ];
            let w1 = [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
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

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssShareFp61 {
        pub s0: Fp61,
        pub s1: Fp61,
    }

    impl RssShareFp61 {
        #[inline]
        pub const fn new(s0: Fp61, s1: Fp61) -> Self {
            Self { s0, s1 }
        }

        #[inline]
        pub const fn add(self, rhs: Self) -> Self {
            Self {
                s0: self.s0.add(rhs.s0),
                s1: self.s1.add(rhs.s1),
            }
        }

        #[inline]
        pub const fn sub(self, rhs: Self) -> Self {
            Self {
                s0: self.s0.sub(rhs.s0),
                s1: self.s1.sub(rhs.s1),
            }
        }

        #[inline]
        pub const fn add_public_constant(self, party: u8, c: Fp61) -> Self {
            match party {
                0 => Self {
                    s0: self.s0.add(c),
                    s1: self.s1,
                },
                2 => Self {
                    s0: self.s0,
                    s1: self.s1.add(c),
                },
                _ => self,
            }
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssShareExt2 {
        pub s0: Fp61Ext2,
        pub s1: Fp61Ext2,
    }

    impl RssShareExt2 {
        #[inline]
        pub const fn new(s0: Fp61Ext2, s1: Fp61Ext2) -> Self {
            Self { s0, s1 }
        }

        #[inline]
        pub const fn add_public_constant(self, party: u8, c: Fp61Ext2) -> Self {
            match party {
                0 => Self {
                    s0: self.s0.add(c),
                    s1: self.s1,
                },
                2 => Self {
                    s0: self.s0,
                    s1: self.s1.add(c),
                },
                _ => self,
            }
        }
    }

    #[inline]
    pub const fn share_fp61_from_additive(x0: Fp61, x1: Fp61, x2: Fp61) -> [RssShareFp61; 3] {
        [
            RssShareFp61::new(x0, x1),
            RssShareFp61::new(x1, x2),
            RssShareFp61::new(x2, x0),
        ]
    }

    #[inline]
    pub const fn share_ext2_from_additive(
        x0: Fp61Ext2,
        x1: Fp61Ext2,
        x2: Fp61Ext2,
    ) -> [RssShareExt2; 3] {
        [
            RssShareExt2::new(x0, x1),
            RssShareExt2::new(x1, x2),
            RssShareExt2::new(x2, x0),
        ]
    }

    #[inline]
    pub fn reconstruct_verified_fp61(shares: [RssShareFp61; 3]) -> Result<Fp61, MpcRssError> {
        if shares[0].s1 != shares[1].s0
            || shares[1].s1 != shares[2].s0
            || shares[2].s1 != shares[0].s0
        {
            return Err(MpcRssError::ReplicationMismatch);
        }
        Ok(shares[0].s0.add(shares[1].s0).add(shares[2].s0))
    }

    #[inline]
    pub fn reconstruct_verified_ext2(shares: [RssShareExt2; 3]) -> Result<Fp61Ext2, MpcRssError> {
        if shares[0].s1 != shares[1].s0
            || shares[1].s1 != shares[2].s0
            || shares[2].s1 != shares[0].s0
        {
            return Err(MpcRssError::ReplicationMismatch);
        }
        Ok(shares[0].s0.add(shares[1].s0).add(shares[2].s0))
    }

    #[inline]
    fn write_subheader(
        out: &mut [u8],
        msg_type: u8,
        sender_party: u8,
        aux: u8,
        seq: u32,
        session_id: u64,
    ) -> Result<(), MpcRssError> {
        if out.len() < WIRE_SUBHEADER_LEN {
            return Err(MpcRssError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBTAG_RSS_MPC;
        out[1] = msg_type;
        out[2] = sender_party;
        out[3] = aux;
        let sb = seq.to_be_bytes();
        out[4] = sb[0];
        out[5] = sb[1];
        out[6] = sb[2];
        out[7] = sb[3];
        let idb = session_id.to_be_bytes();
        out[8] = idb[0];
        out[9] = idb[1];
        out[10] = idb[2];
        out[11] = idb[3];
        out[12] = idb[4];
        out[13] = idb[5];
        out[14] = idb[6];
        out[15] = idb[7];
        Ok(())
    }

    #[inline]
    fn read_subheader(inp: &[u8], expected_type: u8) -> Result<(u8, u8, u32, u64), MpcRssError> {
        if inp.len() < WIRE_SUBHEADER_LEN || inp.len() > MAX_WIRE_PAYLOAD {
            return Err(MpcRssError::InvalidWireFrame);
        }
        if inp[0] != WIRE_SUBTAG_RSS_MPC || inp[1] != expected_type || inp[2] >= 3 {
            return Err(MpcRssError::InvalidWireFrame);
        }
        let sender_party = inp[2];
        let aux = inp[3];
        let seq = u32::from_be_bytes([inp[4], inp[5], inp[6], inp[7]]);
        let session_id = u64::from_be_bytes([
            inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
        ]);
        Ok((sender_party, aux, seq, session_id))
    }

    #[inline]
    fn write_fp61_at(out: &mut [u8], offset: usize, val: Fp61) -> Result<(), MpcRssError> {
        if offset + 8 > out.len() {
            return Err(MpcRssError::InvalidWireFrame);
        }
        let b = val.to_le_bytes();
        out[offset] = b[0];
        out[offset + 1] = b[1];
        out[offset + 2] = b[2];
        out[offset + 3] = b[3];
        out[offset + 4] = b[4];
        out[offset + 5] = b[5];
        out[offset + 6] = b[6];
        out[offset + 7] = b[7];
        Ok(())
    }

    #[inline]
    fn read_fp61_at(inp: &[u8], offset: usize) -> Result<Fp61, MpcRssError> {
        if offset + 8 > inp.len() {
            return Err(MpcRssError::InvalidWireFrame);
        }
        let b = [
            inp[offset],
            inp[offset + 1],
            inp[offset + 2],
            inp[offset + 3],
            inp[offset + 4],
            inp[offset + 5],
            inp[offset + 6],
            inp[offset + 7],
        ];
        Fp61::from_le_bytes(&b)
    }

    #[inline]
    fn write_ext2_at(out: &mut [u8], offset: usize, val: Fp61Ext2) -> Result<(), MpcRssError> {
        if offset + 16 > out.len() {
            return Err(MpcRssError::InvalidWireFrame);
        }
        let b = val.to_le_bytes();
        let mut i = 0usize;
        while i < 16 {
            out[offset + i] = b[i];
            i += 1;
        }
        Ok(())
    }

    #[inline]
    fn read_ext2_at(inp: &[u8], offset: usize) -> Result<Fp61Ext2, MpcRssError> {
        if offset + 16 > inp.len() {
            return Err(MpcRssError::InvalidWireFrame);
        }
        let b = [
            inp[offset],
            inp[offset + 1],
            inp[offset + 2],
            inp[offset + 3],
            inp[offset + 4],
            inp[offset + 5],
            inp[offset + 6],
            inp[offset + 7],
            inp[offset + 8],
            inp[offset + 9],
            inp[offset + 10],
            inp[offset + 11],
            inp[offset + 12],
            inp[offset + 13],
            inp[offset + 14],
            inp[offset + 15],
        ];
        Fp61Ext2::from_le_bytes(&b)
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssShareBatchFrame {
        pub session_id: u64,
        pub round: u32,
        pub sender_party: u8,
        pub count: u8,
        pub elements: [Fp61; KANI_FP61_CAP],
    }

    impl RssShareBatchFrame {
        pub fn encode(&self, out: &mut [u8]) -> Result<usize, MpcRssError> {
            let cnt = self.count as usize;
            if self.sender_party >= 3 || cnt > KANI_FP61_CAP || cnt > MAX_FP61_PER_FRAME {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 8;
            if needed > MAX_WIRE_PAYLOAD || out.len() < needed {
                return Err(MpcRssError::InvalidWireFrame);
            }
            write_subheader(
                out,
                MSG_SHARE_BATCH,
                self.sender_party,
                self.count,
                self.round,
                self.session_id,
            )?;
            let mut i = 0usize;
            while i < KANI_FP61_CAP {
                if i < cnt {
                    write_fp61_at(out, WIRE_SUBHEADER_LEN + i * 8, self.elements[i])?;
                }
                i += 1;
            }
            Ok(needed)
        }

        pub fn decode(inp: &[u8]) -> Result<Self, MpcRssError> {
            let (sender_party, count, round, session_id) = read_subheader(inp, MSG_SHARE_BATCH)?;
            let cnt = count as usize;
            if cnt > MAX_FP61_PER_FRAME || cnt > KANI_FP61_CAP {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 8;
            if inp.len() != needed || needed > MAX_WIRE_PAYLOAD {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let mut elements = [Fp61::ZERO; KANI_FP61_CAP];
            let mut i = 0usize;
            while i < KANI_FP61_CAP {
                if i < cnt {
                    elements[i] = read_fp61_at(inp, WIRE_SUBHEADER_LEN + i * 8)?;
                }
                i += 1;
            }
            Ok(Self {
                session_id,
                round,
                sender_party,
                count,
                elements,
            })
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssReshareOpenFrame {
        pub session_id: u64,
        pub gate_id: u32,
        pub sender_party: u8,
        pub count: u8,
        pub openings: [Fp61; KANI_FP61_CAP],
    }

    impl RssReshareOpenFrame {
        pub fn encode(&self, out: &mut [u8]) -> Result<usize, MpcRssError> {
            let cnt = self.count as usize;
            if self.sender_party >= 3 || cnt > KANI_FP61_CAP || cnt > MAX_FP61_PER_FRAME {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 8;
            if needed > MAX_WIRE_PAYLOAD || out.len() < needed {
                return Err(MpcRssError::InvalidWireFrame);
            }
            write_subheader(
                out,
                MSG_RESHARE_OPEN,
                self.sender_party,
                self.count,
                self.gate_id,
                self.session_id,
            )?;
            let mut i = 0usize;
            while i < KANI_FP61_CAP {
                if i < cnt {
                    write_fp61_at(out, WIRE_SUBHEADER_LEN + i * 8, self.openings[i])?;
                }
                i += 1;
            }
            Ok(needed)
        }

        pub fn decode(inp: &[u8]) -> Result<Self, MpcRssError> {
            let (sender_party, count, gate_id, session_id) =
                read_subheader(inp, MSG_RESHARE_OPEN)?;
            let cnt = count as usize;
            if cnt > MAX_FP61_PER_FRAME || cnt > KANI_FP61_CAP {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 8;
            if inp.len() != needed || needed > MAX_WIRE_PAYLOAD {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let mut openings = [Fp61::ZERO; KANI_FP61_CAP];
            let mut i = 0usize;
            while i < KANI_FP61_CAP {
                if i < cnt {
                    openings[i] = read_fp61_at(inp, WIRE_SUBHEADER_LEN + i * 8)?;
                }
                i += 1;
            }
            Ok(Self {
                session_id,
                gate_id,
                sender_party,
                count,
                openings,
            })
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssMacCheckFrame {
        pub session_id: u64,
        pub epoch: u32,
        pub sender_party: u8,
        pub count: u8,
        pub residuals: [Fp61Ext2; KANI_EXT2_CAP],
    }

    impl RssMacCheckFrame {
        pub fn encode(&self, out: &mut [u8]) -> Result<usize, MpcRssError> {
            let cnt = self.count as usize;
            if self.sender_party >= 3 || cnt > KANI_EXT2_CAP || cnt > MAX_EXT2_PER_FRAME {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 16;
            if needed > MAX_WIRE_PAYLOAD || out.len() < needed {
                return Err(MpcRssError::InvalidWireFrame);
            }
            write_subheader(
                out,
                MSG_MAC_CHECK,
                self.sender_party,
                self.count,
                self.epoch,
                self.session_id,
            )?;
            let mut i = 0usize;
            while i < KANI_EXT2_CAP {
                if i < cnt {
                    write_ext2_at(out, WIRE_SUBHEADER_LEN + i * 16, self.residuals[i])?;
                }
                i += 1;
            }
            Ok(needed)
        }

        pub fn decode(inp: &[u8]) -> Result<Self, MpcRssError> {
            let (sender_party, count, epoch, session_id) = read_subheader(inp, MSG_MAC_CHECK)?;
            let cnt = count as usize;
            if cnt > MAX_EXT2_PER_FRAME || cnt > KANI_EXT2_CAP {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let needed = WIRE_SUBHEADER_LEN + cnt * 16;
            if inp.len() != needed || needed > MAX_WIRE_PAYLOAD {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let mut residuals = [Fp61Ext2::ZERO; KANI_EXT2_CAP];
            let mut i = 0usize;
            while i < KANI_EXT2_CAP {
                if i < cnt {
                    residuals[i] = read_ext2_at(inp, WIRE_SUBHEADER_LEN + i * 16)?;
                }
                i += 1;
            }
            Ok(Self {
                session_id,
                epoch,
                sender_party,
                count,
                residuals,
            })
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct RssAuditChallengeFrame {
        pub session_id: u64,
        pub epoch: u32,
        pub sender_party: u8,
        pub audit_kind: u8,
        pub commitment: [u8; 32],
        pub challenge: Fp61Ext2,
        pub response: Fp61Ext2,
    }

    impl RssAuditChallengeFrame {
        pub fn encode(&self, out: &mut [u8]) -> Result<usize, MpcRssError> {
            if self.sender_party >= 3
                || (self.audit_kind != AUDIT_KIND_FREIVALDS && self.audit_kind != AUDIT_KIND_LOGUP)
                || out.len() < AUDIT_FRAME_LEN
            {
                return Err(MpcRssError::InvalidWireFrame);
            }
            write_subheader(
                out,
                MSG_AUDIT_CHALLENGE,
                self.sender_party,
                self.audit_kind,
                self.epoch,
                self.session_id,
            )?;
            let mut i = 0usize;
            while i < 32 {
                out[WIRE_SUBHEADER_LEN + i] = self.commitment[i];
                i += 1;
            }
            write_ext2_at(out, 48, self.challenge)?;
            write_ext2_at(out, 64, self.response)?;
            Ok(AUDIT_FRAME_LEN)
        }

        pub fn decode(inp: &[u8]) -> Result<Self, MpcRssError> {
            let (sender_party, audit_kind, epoch, session_id) =
                read_subheader(inp, MSG_AUDIT_CHALLENGE)?;
            if (audit_kind != AUDIT_KIND_FREIVALDS && audit_kind != AUDIT_KIND_LOGUP)
                || inp.len() != AUDIT_FRAME_LEN
            {
                return Err(MpcRssError::InvalidWireFrame);
            }
            let mut commitment = [0u8; 32];
            let mut i = 0usize;
            while i < 32 {
                commitment[i] = inp[WIRE_SUBHEADER_LEN + i];
                i += 1;
            }
            let challenge = read_ext2_at(inp, 48)?;
            let response = read_ext2_at(inp, 64)?;
            Ok(Self {
                session_id,
                epoch,
                sender_party,
                audit_kind,
                commitment,
                challenge,
                response,
            })
        }
    }
}

use mpc_rss_kani_model::{
    AUDIT_FRAME_LEN, AUDIT_KIND_FREIVALDS, AUDIT_KIND_LOGUP, Fp61, Fp61Ext2, HALF_P61,
    IPV6_MIN_MTU, KANI_EXT2_CAP, KANI_FP61_CAP, MAX_EXT2_PER_FRAME, MAX_FP61_PER_FRAME,
    MAX_WIRE_FRAME, MAX_WIRE_PAYLOAD, MpcRssError, P61, RssAuditChallengeFrame, RssMacCheckFrame,
    RssReshareOpenFrame, RssShareBatchFrame, WIRE_HEADER_LEN, WIRE_SUBHEADER_LEN,
    reconstruct_verified_ext2, reconstruct_verified_fp61, share_ext2_from_additive,
    share_fp61_from_additive,
};

#[kani::proof]
fn kani_fp61_linear_and_signed_canonical() {
    let raw_a: u64 = kani::any();
    let raw_b: u64 = kani::any();
    let raw_c: u64 = kani::any();
    let raw_i: i64 = kani::any();

    let a = Fp61::from_u64_reduced(raw_a);
    let b = Fp61::from_u64_reduced(raw_b);
    let c = Fp61::from_u64_reduced(raw_c);

    assert!(a.raw() < P61);
    assert!(b.raw() < P61);
    assert!(c.raw() < P61);

    let lo_a = raw_a & P61;
    let hi_a = raw_a >> 61;
    let q_a: u128 = (hi_a as u128) + if lo_a + hi_a >= P61 { 1u128 } else { 0u128 };
    assert_eq!(((q_a << 61) - q_a) + (a.raw() as u128), raw_a as u128);

    let ab = a.add(b);
    let ba = b.add(a);
    assert!(ab.raw() < P61);
    assert_eq!(ab, ba);
    assert_eq!(ab.add(c), a.add(b.add(c)));
    assert_eq!(a.add(Fp61::ZERO), a);
    assert_eq!(Fp61::ZERO.add(a), a);
    assert_eq!(a.sub(Fp61::ZERO), a);

    let na = a.neg();
    assert!(na.raw() < P61);
    assert_eq!(a.add(na), Fp61::ZERO);
    assert_eq!(a.sub(a), Fp61::ZERO);
    assert_eq!(na.neg(), a);
    assert_eq!(a.sub(b), a.add(b.neg()));
    assert_eq!(ab.sub(b), a);

    let fi = Fp61::from_i64(raw_i);
    assert!(fi.raw() < P61);
    if raw_i >= 0 {
        assert_eq!(fi, Fp61::from_u64_reduced(raw_i as u64));
    } else {
        assert_eq!(
            fi.add(Fp61::from_u64_reduced(raw_i.unsigned_abs())),
            Fp61::ZERO
        );
    }

    let centered = a.to_signed_centered();
    let half_i = HALF_P61 as i64;
    assert!((-half_i..=half_i).contains(&centered));
    assert_eq!(Fp61::from_i64(centered), a);
    assert_eq!(na.to_signed_centered(), -centered);
    if (-half_i..=half_i).contains(&raw_i) {
        assert_eq!(fi.to_signed_centered(), raw_i);
    }

    assert_eq!(Fp61::from_u64_reduced(u64::MAX), Fp61::from_u64_reduced(7));
    assert_eq!(Fp61::from_i64(i64::MIN), Fp61::from_u64_reduced(P61 - 4));
}

#[kani::proof]
fn kani_fp61_ext2_linear_and_codec() {
    let a = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let b = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let c = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );

    let ab = a.add(b);
    assert_eq!(ab, b.add(a));
    assert_eq!(ab.add(c), a.add(b.add(c)));
    assert_eq!(a.add(Fp61Ext2::ZERO), a);
    assert_eq!(a.add(a.neg()), Fp61Ext2::ZERO);
    assert_eq!(a.neg().neg(), a);
    assert_eq!(a.sub(b), a.add(b.neg()));
    assert_eq!(ab.sub(b), a);

    let enc = a.to_le_bytes();
    assert_eq!(Fp61Ext2::from_le_bytes(&enc), Ok(a));

    let raw_bytes: [u8; 16] = kani::any();
    let w0 = u64::from_le_bytes([
        raw_bytes[0],
        raw_bytes[1],
        raw_bytes[2],
        raw_bytes[3],
        raw_bytes[4],
        raw_bytes[5],
        raw_bytes[6],
        raw_bytes[7],
    ]);
    let w1 = u64::from_le_bytes([
        raw_bytes[8],
        raw_bytes[9],
        raw_bytes[10],
        raw_bytes[11],
        raw_bytes[12],
        raw_bytes[13],
        raw_bytes[14],
        raw_bytes[15],
    ]);
    let decoded = Fp61Ext2::from_le_bytes(&raw_bytes);
    if w0 >= P61 || w1 >= P61 {
        assert_eq!(decoded, Err(MpcRssError::NonCanonicalFieldElement));
    } else {
        assert!(decoded.is_ok());
        if let Ok(v) = decoded {
            assert_eq!(v.c0.raw(), w0);
            assert_eq!(v.c1.raw(), w1);
            assert_eq!(v.to_le_bytes(), raw_bytes);
        }
    }
}

#[kani::proof]
fn kani_rss_zero_sharing_and_replication_tamper() {
    let r01 = Fp61::from_u64_reduced(kani::any());
    let r12 = Fp61::from_u64_reduced(kani::any());
    let r20 = Fp61::from_u64_reduced(kani::any());
    let z0 = r01.sub(r20);
    let z1 = r12.sub(r01);
    let z2 = r20.sub(r12);
    assert_eq!(z0.add(z1).add(z2), Fp61::ZERO);
    let zero_shares_fp61 = share_fp61_from_additive(z0, z1, z2);
    assert_eq!(reconstruct_verified_fp61(zero_shares_fp61), Ok(Fp61::ZERO));

    let e01 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let e12 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let e20 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let ez0 = e01.sub(e20);
    let ez1 = e12.sub(e01);
    let ez2 = e20.sub(e12);
    assert_eq!(ez0.add(ez1).add(ez2), Fp61Ext2::ZERO);
    let zero_shares_ext2 = share_ext2_from_additive(ez0, ez1, ez2);
    assert_eq!(
        reconstruct_verified_ext2(zero_shares_ext2),
        Ok(Fp61Ext2::ZERO)
    );

    let x0 = Fp61::from_u64_reduced(kani::any());
    let x1 = Fp61::from_u64_reduced(kani::any());
    let x2 = Fp61::from_u64_reduced(kani::any());
    let honest_fp61 = share_fp61_from_additive(x0, x1, x2);
    assert_eq!(
        reconstruct_verified_fp61(honest_fp61),
        Ok(x0.add(x1).add(x2))
    );

    let raw_party: u8 = kani::any();
    let party_idx: usize = if raw_party < 85 {
        0
    } else if raw_party < 170 {
        1
    } else {
        2
    };
    let tamper_s1: bool = kani::any();
    let d_raw = Fp61::from_u64_reduced(kani::any());
    let delta_fp61 = if d_raw == Fp61::ZERO {
        Fp61::ONE
    } else {
        d_raw
    };
    let mut tampered_fp61 = honest_fp61;
    if tamper_s1 {
        tampered_fp61[party_idx].s1 = tampered_fp61[party_idx].s1.add(delta_fp61);
    } else {
        tampered_fp61[party_idx].s0 = tampered_fp61[party_idx].s0.add(delta_fp61);
    }
    assert_eq!(
        reconstruct_verified_fp61(tampered_fp61),
        Err(MpcRssError::ReplicationMismatch)
    );

    let y0 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let y1 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let y2 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let honest_ext2 = share_ext2_from_additive(y0, y1, y2);
    assert_eq!(
        reconstruct_verified_ext2(honest_ext2),
        Ok(y0.add(y1).add(y2))
    );

    let de0 = Fp61::from_u64_reduced(kani::any());
    let de1 = Fp61::from_u64_reduced(kani::any());
    let delta_ext2 = if de0 == Fp61::ZERO && de1 == Fp61::ZERO {
        Fp61Ext2::new(Fp61::ONE, Fp61::ZERO)
    } else {
        Fp61Ext2::new(de0, de1)
    };
    let mut tampered_ext2 = honest_ext2;
    if tamper_s1 {
        tampered_ext2[party_idx].s1 = tampered_ext2[party_idx].s1.add(delta_ext2);
    } else {
        tampered_ext2[party_idx].s0 = tampered_ext2[party_idx].s0.add(delta_ext2);
    }
    assert_eq!(
        reconstruct_verified_ext2(tampered_ext2),
        Err(MpcRssError::ReplicationMismatch)
    );
}

#[kani::proof]
fn kani_rss_linear_homomorphism_public_add() {
    let x0 = Fp61::from_u64_reduced(kani::any());
    let x1 = Fp61::from_u64_reduced(kani::any());
    let x2 = Fp61::from_u64_reduced(kani::any());
    let y0 = Fp61::from_u64_reduced(kani::any());
    let y1 = Fp61::from_u64_reduced(kani::any());
    let y2 = Fp61::from_u64_reduced(kani::any());
    let c = Fp61::from_u64_reduced(kani::any());

    let sx = share_fp61_from_additive(x0, x1, x2);
    let sy = share_fp61_from_additive(y0, y1, y2);

    let sx_plus_c = [
        sx[0].add_public_constant(0, c),
        sx[1].add_public_constant(1, c),
        sx[2].add_public_constant(2, c),
    ];
    assert_eq!(sx_plus_c[0].s1, sx_plus_c[1].s0);
    assert_eq!(sx_plus_c[1].s1, sx_plus_c[2].s0);
    assert_eq!(sx_plus_c[2].s1, sx_plus_c[0].s0);
    assert_eq!(
        reconstruct_verified_fp61(sx_plus_c),
        Ok(x0.add(c).add(x1).add(x2))
    );

    let sx_restored = [
        sx_plus_c[0].add_public_constant(0, c.neg()),
        sx_plus_c[1].add_public_constant(1, c.neg()),
        sx_plus_c[2].add_public_constant(2, c.neg()),
    ];
    assert_eq!(sx_restored, sx);

    let sx_add_sy = [sx[0].add(sy[0]), sx[1].add(sy[1]), sx[2].add(sy[2])];
    assert_eq!(sx_add_sy[0].s1, sx_add_sy[1].s0);
    assert_eq!(sx_add_sy[1].s1, sx_add_sy[2].s0);
    assert_eq!(sx_add_sy[2].s1, sx_add_sy[0].s0);
    assert_eq!(
        reconstruct_verified_fp61(sx_add_sy),
        Ok(x0.add(y0).add(x1.add(y1)).add(x2.add(y2)))
    );
    assert_eq!(sx_add_sy[0].sub(sy[0]), sx[0]);
    assert_eq!(sx_add_sy[1].sub(sy[1]), sx[1]);
    assert_eq!(sx_add_sy[2].sub(sy[2]), sx[2]);

    let sx_sub_sy = [sx[0].sub(sy[0]), sx[1].sub(sy[1]), sx[2].sub(sy[2])];
    assert_eq!(sx_sub_sy[0].s1, sx_sub_sy[1].s0);
    assert_eq!(sx_sub_sy[1].s1, sx_sub_sy[2].s0);
    assert_eq!(sx_sub_sy[2].s1, sx_sub_sy[0].s0);
    assert_eq!(sx_sub_sy[0].add(sy[0]), sx[0]);

    let ex0 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let ex1 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let ex2 = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let ec = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let esx = share_ext2_from_additive(ex0, ex1, ex2);
    let esx_plus_ec = [
        esx[0].add_public_constant(0, ec),
        esx[1].add_public_constant(1, ec),
        esx[2].add_public_constant(2, ec),
    ];
    assert_eq!(esx_plus_ec[0].s1, esx_plus_ec[1].s0);
    assert_eq!(esx_plus_ec[1].s1, esx_plus_ec[2].s0);
    assert_eq!(esx_plus_ec[2].s1, esx_plus_ec[0].s0);
    assert_eq!(
        reconstruct_verified_ext2(esx_plus_ec),
        Ok(ex0.add(ec).add(ex1).add(ex2))
    );
    let esx_restored = [
        esx_plus_ec[0].add_public_constant(0, ec.neg()),
        esx_plus_ec[1].add_public_constant(1, ec.neg()),
        esx_plus_ec[2].add_public_constant(2, ec.neg()),
    ];
    assert_eq!(esx_restored, esx);
}

#[kani::proof]
fn kani_wire_frame_1120b_roundtrip_and_bounds() {
    assert_eq!(WIRE_SUBHEADER_LEN + MAX_FP61_PER_FRAME * 8, MAX_WIRE_PAYLOAD);
    assert_eq!(WIRE_SUBHEADER_LEN + MAX_EXT2_PER_FRAME * 16, MAX_WIRE_PAYLOAD);
    assert!(AUDIT_FRAME_LEN <= MAX_WIRE_PAYLOAD);
    assert_eq!(WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD, MAX_WIRE_FRAME);
    assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU);

    let raw_party: u8 = kani::any();
    let party: u8 = if raw_party < 85 {
        0
    } else if raw_party < 170 {
        1
    } else {
        2
    };
    let raw_cnt: u8 = kani::any();
    let cnt: usize = if raw_cnt < (KANI_FP61_CAP as u8) {
        raw_cnt as usize
    } else {
        KANI_FP61_CAP
    };

    let mut elems = [Fp61::ZERO; KANI_FP61_CAP];
    let mut i = 0usize;
    while i < KANI_FP61_CAP {
        if i < cnt {
            elems[i] = Fp61::from_u64_reduced(kani::any());
        }
        i += 1;
    }

    let mut buf = [0u8; 128];

    let f1 = RssShareBatchFrame {
        session_id: kani::any(),
        round: kani::any(),
        sender_party: party,
        count: cnt as u8,
        elements: elems,
    };
    let enc1 = f1.encode(&mut buf);
    assert!(enc1.is_ok());
    if let Ok(n1) = enc1 {
        assert!(n1 <= MAX_WIRE_PAYLOAD);
        assert!(WIRE_HEADER_LEN + n1 <= MAX_WIRE_FRAME);
        assert_eq!(RssShareBatchFrame::decode(&buf[..n1]), Ok(f1));
        assert_eq!(
            RssShareBatchFrame::decode(&buf[..n1 - 1]),
            Err(MpcRssError::InvalidWireFrame)
        );
    }

    let f2 = RssReshareOpenFrame {
        session_id: kani::any(),
        gate_id: kani::any(),
        sender_party: party,
        count: cnt as u8,
        openings: elems,
    };
    let enc2 = f2.encode(&mut buf);
    assert!(enc2.is_ok());
    if let Ok(n2) = enc2 {
        assert!(n2 <= MAX_WIRE_PAYLOAD);
        assert!(WIRE_HEADER_LEN + n2 <= MAX_WIRE_FRAME);
        assert_eq!(RssReshareOpenFrame::decode(&buf[..n2]), Ok(f2));
    }

    let raw_mcnt: u8 = kani::any();
    let mcnt: usize = if raw_mcnt < (KANI_EXT2_CAP as u8) {
        raw_mcnt as usize
    } else {
        KANI_EXT2_CAP
    };
    let mut res = [Fp61Ext2::ZERO; KANI_EXT2_CAP];
    let mut j = 0usize;
    while j < KANI_EXT2_CAP {
        if j < mcnt {
            res[j] = Fp61Ext2::new(
                Fp61::from_u64_reduced(kani::any()),
                Fp61::from_u64_reduced(kani::any()),
            );
        }
        j += 1;
    }
    let f3 = RssMacCheckFrame {
        session_id: kani::any(),
        epoch: kani::any(),
        sender_party: party,
        count: mcnt as u8,
        residuals: res,
    };
    let enc3 = f3.encode(&mut buf);
    assert!(enc3.is_ok());
    if let Ok(n3) = enc3 {
        assert!(n3 <= MAX_WIRE_PAYLOAD);
        assert!(WIRE_HEADER_LEN + n3 <= MAX_WIRE_FRAME);
        assert_eq!(RssMacCheckFrame::decode(&buf[..n3]), Ok(f3));
    }

    let kind_flag: bool = kani::any();
    let f4 = RssAuditChallengeFrame {
        session_id: kani::any(),
        epoch: kani::any(),
        sender_party: party,
        audit_kind: if kind_flag {
            AUDIT_KIND_FREIVALDS
        } else {
            AUDIT_KIND_LOGUP
        },
        commitment: kani::any(),
        challenge: Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
        response: Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
    };
    let enc4 = f4.encode(&mut buf);
    assert!(enc4.is_ok());
    if let Ok(n4) = enc4 {
        assert_eq!(n4, AUDIT_FRAME_LEN);
        assert!(n4 <= MAX_WIRE_PAYLOAD);
        assert!(WIRE_HEADER_LEN + n4 <= MAX_WIRE_FRAME);
        assert_eq!(RssAuditChallengeFrame::decode(&buf[..n4]), Ok(f4));

        let raw_bad: u64 = kani::any();
        let non_canon = if raw_bad < P61 {
            raw_bad + P61
        } else {
            raw_bad
        };
        let bad_bytes = non_canon.to_le_bytes();
        let mut k = 0usize;
        while k < 8 {
            buf[48 + k] = bad_bytes[k];
            k += 1;
        }
        assert_eq!(
            RssAuditChallengeFrame::decode(&buf[..n4]),
            Err(MpcRssError::NonCanonicalFieldElement)
        );

        buf[0] = 0x04;
        assert_eq!(
            RssAuditChallengeFrame::decode(&buf[..n4]),
            Err(MpcRssError::InvalidWireFrame)
        );
    }
}
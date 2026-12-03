pub const WIRE_VERSION: u8 = 1;
pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_AUTHENTICATED_PREFIX_BYTES: usize = 24;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_PACKET_BYTES: usize = WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES;
pub const WIRE_IPV6_MIN_MTU_BYTES: usize = 1_280;

pub const RLNC_COEFFS_BYTES: usize = 32;
pub const RLNC_HM_MAC_BYTES: usize = 16;
pub const RLNC_CIPHERTEXT_BYTES: usize = 1_072;
pub const RLNC_SIMD128_CHUNK_BYTES: usize = 16;
pub const RLNC_SIMD128_CHUNKS: usize = 67;

pub const U24_MAX: u32 = 0x00FF_FFFF;
pub const FLAGS_ALL_MASK: u8 = 0x3F;
pub const QOS_MASK: u8 = 0x03;

pub const FLAG_ACK_REQUIRED: u8 = 1 << 0;
pub const FLAG_COMPRESSED: u8 = 1 << 1;
pub const FLAG_ENCRYPTED: u8 = 1 << 2;
pub const FLAG_RELAYED: u8 = 1 << 3;
pub const FLAG_FINAL_FRAGMENT: u8 = 1 << 4;
pub const FLAG_ECN_MARKED: u8 = 1 << 5;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PacketKind {
    ControlPing = 0,
    HandshakeKex = 1,
    DhtGossip = 2,
    JobDispatch = 3,
    RaptorQSource = 4,
    RaptorQRepair = 5,
    GradientDelta = 6,
    VerifyAudit = 7,
    RlncCoded = 8,
    CheckpointSync = 9,
}

impl PacketKind {
    pub const MAX_RAW: u8 = 9;

    #[must_use]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::ControlPing),
            1 => Some(Self::HandshakeKex),
            2 => Some(Self::DhtGossip),
            3 => Some(Self::JobDispatch),
            4 => Some(Self::RaptorQSource),
            5 => Some(Self::RaptorQRepair),
            6 => Some(Self::GradientDelta),
            7 => Some(Self::VerifyAudit),
            8 => Some(Self::RlncCoded),
            9 => Some(Self::CheckpointSync),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QosClass {
    Bulk = 0,
    Standard = 1,
    Interactive = 2,
    Critical = 3,
}

impl QosClass {
    #[must_use]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Bulk),
            1 => Some(Self::Standard),
            2 => Some(Self::Interactive),
            3 => Some(Self::Critical),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WireHeaderError {
    InvalidVersion(u8),
    InvalidKind(u8),
    FlagsOutOfRange(u8),
    SymbolOrBaseOutOfRange(u32),
    PayloadLenExceeded(u16),
    SenderTsOutOfRange(u32),
    NotRlncPacket(PacketKind),
    InvalidRlncPayloadLen(u16),
    BufferTooShort { expected: usize, actual: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RlncBodySlices<'a> {
    pub coeffs: &'a [u8; RLNC_COEFFS_BYTES],
    pub hm_mac: &'a [u8; RLNC_HM_MAC_BYTES],
    pub ciphertext: &'a [u8; RLNC_CIPHERTEXT_BYTES],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WireHeader256 {
    pub version: u8,
    pub kind: PacketKind,
    pub flags: u8,
    pub qos: QosClass,
    pub epoch: u16,
    pub object_id: u64,
    pub block_or_gen: u16,
    pub symbol_or_base: u32,
    pub block_or_window_count: u16,
    pub payload_len: u16,
    pub sender_ts_us: u32,
    pub hop_mac: u64,
}

impl WireHeader256 {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub const fn try_new(
        kind: PacketKind,
        flags: u8,
        qos: QosClass,
        epoch: u16,
        object_id: u64,
        block_or_gen: u16,
        symbol_or_base: u32,
        block_or_window_count: u16,
        payload_len: u16,
        sender_ts_us: u32,
        hop_mac: u64,
    ) -> Result<Self, WireHeaderError> {
        let header = Self {
            version: WIRE_VERSION,
            kind,
            flags,
            qos,
            epoch,
            object_id,
            block_or_gen,
            symbol_or_base,
            block_or_window_count,
            payload_len,
            sender_ts_us,
            hop_mac,
        };
        match header.validate() {
            Ok(()) => Ok(header),
            Err(err) => Err(err),
        }
    }

    #[must_use]
    pub const fn validate(&self) -> Result<(), WireHeaderError> {
        if self.version != WIRE_VERSION {
            return Err(WireHeaderError::InvalidVersion(self.version));
        }
        if (self.flags & !FLAGS_ALL_MASK) != 0 {
            return Err(WireHeaderError::FlagsOutOfRange(self.flags));
        }
        if self.symbol_or_base > U24_MAX {
            return Err(WireHeaderError::SymbolOrBaseOutOfRange(self.symbol_or_base));
        }
        if (self.payload_len as usize) > WIRE_MAX_PAYLOAD_BYTES {
            return Err(WireHeaderError::PayloadLenExceeded(self.payload_len));
        }
        if self.sender_ts_us > U24_MAX {
            return Err(WireHeaderError::SenderTsOutOfRange(self.sender_ts_us));
        }
        Ok(())
    }

    #[must_use]
    pub const fn with_hop_mac(mut self, hop_mac: u64) -> Self {
        self.hop_mac = hop_mac;
        self
    }

    #[must_use]
    pub const fn has_flag(&self, flag_bit: u8) -> bool {
        (self.flags & flag_bit) != 0
    }

    #[must_use]
    pub const fn total_packet_bytes(&self) -> usize {
        WIRE_HEADER_BYTES + (self.payload_len as usize)
    }

    #[must_use]
    pub const fn authenticated_prefix(
        &self,
    ) -> Result<[u8; WIRE_AUTHENTICATED_PREFIX_BYTES], WireHeaderError> {
        if let Err(err) = self.validate() {
            return Err(err);
        }
        let epoch_be = self.epoch.to_be_bytes();
        let obj_be = self.object_id.to_be_bytes();
        let bg_be = self.block_or_gen.to_be_bytes();
        let bwc_be = self.block_or_window_count.to_be_bytes();
        let plen_be = self.payload_len.to_be_bytes();
        Ok([
            (self.version << 4) | self.kind.as_u8(),
            (self.flags << 2) | self.qos.as_u8(),
            epoch_be[0],
            epoch_be[1],
            obj_be[0],
            obj_be[1],
            obj_be[2],
            obj_be[3],
            obj_be[4],
            obj_be[5],
            obj_be[6],
            obj_be[7],
            bg_be[0],
            bg_be[1],
            ((self.symbol_or_base >> 16) & 0xFF) as u8,
            ((self.symbol_or_base >> 8) & 0xFF) as u8,
            (self.symbol_or_base & 0xFF) as u8,
            bwc_be[0],
            bwc_be[1],
            plen_be[0],
            plen_be[1],
            ((self.sender_ts_us >> 16) & 0xFF) as u8,
            ((self.sender_ts_us >> 8) & 0xFF) as u8,
            (self.sender_ts_us & 0xFF) as u8,
        ])
    }

    #[must_use]
    pub const fn encode_to_array(&self) -> Result<[u8; WIRE_HEADER_BYTES], WireHeaderError> {
        let prefix = match self.authenticated_prefix() {
            Ok(p) => p,
            Err(err) => return Err(err),
        };
        let mac_be = self.hop_mac.to_be_bytes();
        Ok([
            prefix[0], prefix[1], prefix[2], prefix[3], prefix[4], prefix[5], prefix[6], prefix[7],
            prefix[8], prefix[9], prefix[10], prefix[11], prefix[12], prefix[13], prefix[14],
            prefix[15], prefix[16], prefix[17], prefix[18], prefix[19], prefix[20], prefix[21],
            prefix[22], prefix[23], mac_be[0], mac_be[1], mac_be[2], mac_be[3], mac_be[4],
            mac_be[5], mac_be[6], mac_be[7],
        ])
    }

    #[must_use]
    pub fn encode_into(&self, dst: &mut [u8]) -> Result<(), WireHeaderError> {
        let encoded = self.encode_to_array()?;
        let Some((head, _)) = dst.split_first_chunk_mut::<WIRE_HEADER_BYTES>() else {
            return Err(WireHeaderError::BufferTooShort {
                expected: WIRE_HEADER_BYTES,
                actual: dst.len(),
            });
        };
        *head = encoded;
        Ok(())
    }

    #[must_use]
    pub const fn decode_from_array(
        bytes: &[u8; WIRE_HEADER_BYTES],
    ) -> Result<Self, WireHeaderError> {
        let version = bytes[0] >> 4;
        if version != WIRE_VERSION {
            return Err(WireHeaderError::InvalidVersion(version));
        }
        let kind_raw = bytes[0] & 0x0F;
        let kind = match PacketKind::from_u8(kind_raw) {
            Some(k) => k,
            None => return Err(WireHeaderError::InvalidKind(kind_raw)),
        };
        let flags = bytes[1] >> 2;
        let qos = match QosClass::from_u8(bytes[1] & QOS_MASK) {
            Some(q) => q,
            None => QosClass::Bulk,
        };
        let epoch = u16::from_be_bytes([bytes[2], bytes[3]]);
        let object_id = u64::from_be_bytes([
            bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
        ]);
        let block_or_gen = u16::from_be_bytes([bytes[12], bytes[13]]);
        let symbol_or_base =
            ((bytes[14] as u32) << 16) | ((bytes[15] as u32) << 8) | (bytes[16] as u32);
        let block_or_window_count = u16::from_be_bytes([bytes[17], bytes[18]]);
        let payload_len = u16::from_be_bytes([bytes[19], bytes[20]]);
        if (payload_len as usize) > WIRE_MAX_PAYLOAD_BYTES {
            return Err(WireHeaderError::PayloadLenExceeded(payload_len));
        }
        let sender_ts_us =
            ((bytes[21] as u32) << 16) | ((bytes[22] as u32) << 8) | (bytes[23] as u32);
        let hop_mac = u64::from_be_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
        ]);
        Ok(Self {
            version,
            kind,
            flags,
            qos,
            epoch,
            object_id,
            block_or_gen,
            symbol_or_base,
            block_or_window_count,
            payload_len,
            sender_ts_us,
            hop_mac,
        })
    }

    #[must_use]
    pub fn decode_from_slice(src: &[u8]) -> Result<Self, WireHeaderError> {
        let Some((header_bytes, _)) = src.split_first_chunk::<WIRE_HEADER_BYTES>() else {
            return Err(WireHeaderError::BufferTooShort {
                expected: WIRE_HEADER_BYTES,
                actual: src.len(),
            });
        };
        Self::decode_from_array(header_bytes)
    }

    #[must_use]
    pub fn validate_rlnc_body<'a>(
        &self,
        payload: &'a [u8],
    ) -> Result<RlncBodySlices<'a>, WireHeaderError> {
        if self.kind.as_u8() != PacketKind::RlncCoded.as_u8() {
            return Err(WireHeaderError::NotRlncPacket(self.kind));
        }
        if (self.payload_len as usize) != WIRE_MAX_PAYLOAD_BYTES {
            return Err(WireHeaderError::InvalidRlncPayloadLen(self.payload_len));
        }
        let clamped_len = if payload.len() > (u16::MAX as usize) {
            u16::MAX
        } else {
            payload.len() as u16
        };
        let Some((coeffs, rest)) = payload.split_first_chunk::<RLNC_COEFFS_BYTES>() else {
            return Err(WireHeaderError::InvalidRlncPayloadLen(clamped_len));
        };
        let Some((hm_mac, rest)) = rest.split_first_chunk::<RLNC_HM_MAC_BYTES>() else {
            return Err(WireHeaderError::InvalidRlncPayloadLen(clamped_len));
        };
        let Some((ciphertext, tail)) = rest.split_first_chunk::<RLNC_CIPHERTEXT_BYTES>() else {
            return Err(WireHeaderError::InvalidRlncPayloadLen(clamped_len));
        };
        if !tail.is_empty() {
            return Err(WireHeaderError::InvalidRlncPayloadLen(clamped_len));
        }
        Ok(RlncBodySlices {
            coeffs,
            hm_mac,
            ciphertext,
        })
    }
}

const _: () = {
    assert!(WIRE_HEADER_BYTES == 32);
    assert!(WIRE_AUTHENTICATED_PREFIX_BYTES == 24);
    assert!(WIRE_MAX_PAYLOAD_BYTES == 1_120);
    assert!(WIRE_MAX_PACKET_BYTES == 1_152);
    assert!(WIRE_MAX_PACKET_BYTES + 128 == WIRE_IPV6_MIN_MTU_BYTES);
    assert!(RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES + RLNC_CIPHERTEXT_BYTES == WIRE_MAX_PAYLOAD_BYTES);
    assert!(RLNC_SIMD128_CHUNKS * RLNC_SIMD128_CHUNK_BYTES == RLNC_CIPHERTEXT_BYTES);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_big_endian_vector_roundtrip() {
        let Ok(header) = WireHeader256::try_new(
            PacketKind::RlncCoded,
            0x2D,
            QosClass::Critical,
            0xCAFE,
            0x0123_4567_89AB_CDEF,
            0xBEEF,
            0x00AB_CDEF,
            0x1234,
            1_120,
            0x0065_4321,
            0xFEDC_BA98_7654_3210,
        ) else {
            assert_eq!(0, 1);
            return;
        };

        let expected: [u8; 32] = [
            0x18, 0xB7, 0xCA, 0xFE, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0xBE, 0xEF,
            0xAB, 0xCD, 0xEF, 0x12, 0x34, 0x04, 0x60, 0x65, 0x43, 0x21, 0xFE, 0xDC, 0xBA, 0x98,
            0x76, 0x54, 0x32, 0x10,
        ];
        assert_eq!(header.encode_to_array(), Ok(expected));
        assert_eq!(WireHeader256::decode_from_array(&expected), Ok(header));
        assert_eq!(header.total_packet_bytes(), WIRE_MAX_PACKET_BYTES);
    }

    #[test]
    fn rejects_malformed_fields_and_splits_rlnc_body() {
        let mut bad_ver = [0u8; 32];
        bad_ver[0] = 0x20;
        assert_eq!(
            WireHeader256::decode_from_array(&bad_ver),
            Err(WireHeaderError::InvalidVersion(2))
        );

        let mut bad_kind = [0u8; 32];
        bad_kind[0] = 0x1A;
        assert_eq!(
            WireHeader256::decode_from_array(&bad_kind),
            Err(WireHeaderError::InvalidKind(10))
        );

        let mut bad_len = [0u8; 32];
        bad_len[0] = 0x10;
        bad_len[19] = 0x04;
        bad_len[20] = 0x61;
        assert_eq!(
            WireHeader256::decode_from_array(&bad_len),
            Err(WireHeaderError::PayloadLenExceeded(1_121))
        );

        let Ok(rlnc) = WireHeader256::try_new(
            PacketKind::RlncCoded,
            FLAG_ENCRYPTED | FLAG_RELAYED,
            QosClass::Standard,
            1,
            7,
            2,
            3,
            32,
            1_120,
            100,
            999,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        let payload = [0xA5u8; WIRE_MAX_PAYLOAD_BYTES];
        let Ok(parts) = rlnc.validate_rlnc_body(&payload) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(parts.coeffs.len(), 32);
        assert_eq!(parts.hm_mac.len(), 16);
        assert_eq!(parts.ciphertext.len(), 1_072);
    }
}

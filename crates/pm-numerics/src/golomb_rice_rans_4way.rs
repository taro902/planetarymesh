pub const RICE_MAX_K: u8 = 15;
pub const RANS_LANES: usize = 4;
pub const RANS_PROB_BITS: u32 = 12;
pub const RANS_PROB_SCALE: u32 = 1 << RANS_PROB_BITS;
pub const RANS_PROB_MASK: u32 = RANS_PROB_SCALE - 1;
pub const RANS_LOWER_BOUND: u32 = 1 << 23;
pub const RANS_STATE_HEADER_BYTES: usize = RANS_LANES * 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodecError {
    InvalidRiceParameter(u8),
    BufferTooSmall,
    TruncatedStream,
    EmptyAlphabet,
    ZeroProbabilitySymbol(u8),
    CorruptedRansStream,
}

#[must_use]
pub fn estimate_rice_k(values: &[u32]) -> u8 {
    if values.is_empty() {
        return 0;
    }
    let mut sum: u64 = 0;
    let mut i = 0;
    while i < values.len() {
        sum = sum.saturating_add(values[i] as u64);
        i += 1;
    }
    let mean = sum / (values.len() as u64);
    let scaled = (mean * 693) / 1_000;
    if scaled == 0 {
        return 0;
    }
    let k = (63u32 - scaled.leading_zeros()) as u8;
    if k > RICE_MAX_K { RICE_MAX_K } else { k }
}

struct BitWriter<'a> {
    dst: &'a mut [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u32,
}

impl<'a> BitWriter<'a> {
    fn new(dst: &'a mut [u8]) -> Self {
        Self {
            dst,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn push_bits(&mut self, value: u64, count: u32) -> Result<(), CodecError> {
        self.bit_buf |= (value & ((1u64 << count) - 1)) << self.bit_count;
        self.bit_count += count;
        while self.bit_count >= 8 {
            if self.byte_pos >= self.dst.len() {
                return Err(CodecError::BufferTooSmall);
            }
            self.dst[self.byte_pos] = (self.bit_buf & 0xFF) as u8;
            self.byte_pos += 1;
            self.bit_buf >>= 8;
            self.bit_count -= 8;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<usize, CodecError> {
        if self.bit_count > 0 {
            if self.byte_pos >= self.dst.len() {
                return Err(CodecError::BufferTooSmall);
            }
            self.dst[self.byte_pos] = (self.bit_buf & 0xFF) as u8;
            self.byte_pos += 1;
        }
        Ok(self.byte_pos)
    }
}

struct BitReader<'a> {
    src: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(src: &'a [u8]) -> Self {
        Self {
            src,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn refill(&mut self) {
        while self.bit_count <= 56 && self.byte_pos < self.src.len() {
            self.bit_buf |= (self.src[self.byte_pos] as u64) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
    }

    fn read_bit(&mut self) -> Result<u32, CodecError> {
        if self.bit_count == 0 {
            self.refill();
            if self.bit_count == 0 {
                return Err(CodecError::TruncatedStream);
            }
        }
        let bit = (self.bit_buf & 1) as u32;
        self.bit_buf >>= 1;
        self.bit_count -= 1;
        Ok(bit)
    }

    fn read_bits(&mut self, count: u32) -> Result<u32, CodecError> {
        if count == 0 {
            return Ok(0);
        }
        if self.bit_count < count {
            self.refill();
            if self.bit_count < count {
                return Err(CodecError::TruncatedStream);
            }
        }
        let val = (self.bit_buf & ((1u64 << count) - 1)) as u32;
        self.bit_buf >>= count;
        self.bit_count -= count;
        Ok(val)
    }
}

#[must_use]
pub fn golomb_rice_encode(
    values: &[u32],
    k: u8,
    dst: &mut [u8],
) -> Result<usize, CodecError> {
    if k > RICE_MAX_K {
        return Err(CodecError::InvalidRiceParameter(k));
    }
    let mut writer = BitWriter::new(dst);
    let rem_mask = (1u32 << k) - 1;
    let mut i = 0;
    while i < values.len() {
        let v = values[i];
        let mut q = v >> k;
        while q >= 32 {
            writer.push_bits(0xFFFF_FFFF, 32)?;
            q -= 32;
        }
        if q > 0 {
            writer.push_bits((1u64 << q) - 1, q)?;
        }
        writer.push_bits(0, 1)?;
        if k > 0 {
            writer.push_bits((v & rem_mask) as u64, k as u32)?;
        }
        i += 1;
    }
    writer.finish()
}

#[must_use]
pub fn golomb_rice_decode(
    src: &[u8],
    k: u8,
    out: &mut [u32],
) -> Result<usize, CodecError> {
    if k > RICE_MAX_K {
        return Err(CodecError::InvalidRiceParameter(k));
    }
    let max_q = u32::MAX >> k;
    let mut reader = BitReader::new(src);
    let mut i = 0;
    while i < out.len() {
        let mut q: u32 = 0;
        loop {
            let bit = reader.read_bit()?;
            if bit == 0 {
                break;
            }
            if q >= max_q {
                return Err(CodecError::TruncatedStream);
            }
            q += 1;
        }
        let r = reader.read_bits(k as u32)?;
        out[i] = (q << k) | r;
        i += 1;
    }
    let unread_bytes = (reader.bit_count / 8) as usize;
    Ok(reader.byte_pos.saturating_sub(unread_bytes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RansFreqTable {
    pub freqs: [u16; 256],
    pub cum: [u16; 256],
}

impl RansFreqTable {
    #[must_use]
    pub fn from_counts(counts: &[u32; 256]) -> Result<Self, CodecError> {
        let mut total: u64 = 0;
        let mut i = 0;
        while i < 256 {
            total += counts[i] as u64;
            i += 1;
        }
        if total == 0 {
            return Err(CodecError::EmptyAlphabet);
        }

        let mut freqs = [0u16; 256];
        let mut freq_sum: u32 = 0;
        let mut s = 0;
        while s < 256 {
            if counts[s] > 0 {
                let scaled = ((counts[s] as u64) * (RANS_PROB_SCALE as u64)) / total;
                let f = if scaled == 0 { 1u16 } else { scaled as u16 };
                freqs[s] = f;
                freq_sum += f as u32;
            }
            s += 1;
        }

        while freq_sum < RANS_PROB_SCALE {
            let mut best_sym = 0usize;
            let mut best_count = 0u32;
            let mut idx = 0;
            while idx < 256 {
                if counts[idx] > best_count {
                    best_count = counts[idx];
                    best_sym = idx;
                }
                idx += 1;
            }
            freqs[best_sym] += 1;
            freq_sum += 1;
        }

        while freq_sum > RANS_PROB_SCALE {
            let mut best_sym = 0usize;
            let mut best_freq = 0u16;
            let mut idx = 0;
            while idx < 256 {
                if freqs[idx] > 1 && freqs[idx] > best_freq {
                    best_freq = freqs[idx];
                    best_sym = idx;
                }
                idx += 1;
            }
            freqs[best_sym] -= 1;
            freq_sum -= 1;
        }

        let mut cum = [0u16; 256];
        let mut running = 0u16;
        let mut c_idx = 0;
        while c_idx < 256 {
            cum[c_idx] = running;
            running += freqs[c_idx];
            c_idx += 1;
        }

        Ok(Self { freqs, cum })
    }

    #[must_use]
    pub fn symbol_for_slot(&self, slot: u32) -> u8 {
        let target = slot as u16;
        let mut lo = 0usize;
        let mut hi = 256usize;
        while lo + 1 < hi {
            let mid = (lo + hi) >> 1;
            if self.cum[mid] <= target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        while lo < 255 && self.freqs[lo] == 0 {
            lo += 1;
        }
        lo as u8
    }
}

#[must_use]
pub fn rans4_encode(
    symbols: &[u8],
    table: &RansFreqTable,
    dst: &mut [u8],
) -> Result<usize, CodecError> {
    if dst.len() < RANS_STATE_HEADER_BYTES {
        return Err(CodecError::BufferTooSmall);
    }

    let mut states = [RANS_LOWER_BOUND; RANS_LANES];
    let mut cursor = dst.len();
    let mut i = symbols.len();

    while i > 0 {
        i -= 1;
        let lane = i & 3;
        let sym = symbols[i];
        let f = table.freqs[sym as usize] as u32;
        if f == 0 {
            return Err(CodecError::ZeroProbabilitySymbol(sym));
        }
        let c = table.cum[sym as usize] as u32;
        let mut x = states[lane];
        let x_max = ((RANS_LOWER_BOUND >> RANS_PROB_BITS) << 8).wrapping_mul(f);
        while x >= x_max {
            if cursor <= RANS_STATE_HEADER_BYTES {
                return Err(CodecError::BufferTooSmall);
            }
            cursor -= 1;
            dst[cursor] = (x & 0xFF) as u8;
            x >>= 8;
        }
        states[lane] = ((x / f) << RANS_PROB_BITS) + (x % f) + c;
    }

    let payload_len = dst.len() - cursor;
    dst.copy_within(cursor..dst.len(), RANS_STATE_HEADER_BYTES);

    let mut lane = 0;
    while lane < RANS_LANES {
        let le = states[lane].to_le_bytes();
        let base = lane * 4;
        dst[base] = le[0];
        dst[base + 1] = le[1];
        dst[base + 2] = le[2];
        dst[base + 3] = le[3];
        lane += 1;
    }

    Ok(RANS_STATE_HEADER_BYTES + payload_len)
}

#[must_use]
pub fn rans4_decode(
    src: &[u8],
    table: &RansFreqTable,
    out: &mut [u8],
) -> Result<(), CodecError> {
    if src.len() < RANS_STATE_HEADER_BYTES {
        return Err(CodecError::TruncatedStream);
    }

    let mut states = [0u32; RANS_LANES];
    let mut lane = 0;
    while lane < RANS_LANES {
        let base = lane * 4;
        states[lane] = u32::from_le_bytes([
            src[base],
            src[base + 1],
            src[base + 2],
            src[base + 3],
        ]);
        if states[lane] < RANS_LOWER_BOUND {
            return Err(CodecError::CorruptedRansStream);
        }
        lane += 1;
    }

    let mut cursor = RANS_STATE_HEADER_BYTES;
    let mut i = 0;
    while i < out.len() {
        let lane_idx = i & 3;
        let x = states[lane_idx];
        let slot = x & RANS_PROB_MASK;
        let sym = table.symbol_for_slot(slot);
        let f = table.freqs[sym as usize] as u32;
        if f == 0 {
            return Err(CodecError::CorruptedRansStream);
        }
        let c = table.cum[sym as usize] as u32;
        if slot < c || slot - c >= f {
            return Err(CodecError::CorruptedRansStream);
        }
        out[i] = sym;
        let mut next_x = f.wrapping_mul(x >> RANS_PROB_BITS).wrapping_add(slot - c);
        while next_x < RANS_LOWER_BOUND {
            if cursor >= src.len() {
                return Err(CodecError::TruncatedStream);
            }
            next_x = (next_x << 8) | (src[cursor] as u32);
            cursor += 1;
        }
        states[lane_idx] = next_x;
        i += 1;
    }

    let mut check_lane = 0;
    while check_lane < RANS_LANES {
        if states[check_lane] != RANS_LOWER_BOUND {
            return Err(CodecError::CorruptedRansStream);
        }
        check_lane += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golomb_rice_and_rans4_exact_roundtrip() {
        let deltas = [0u32, 1, 2, 5, 19, 128, 3, 7, 42, 0, 1, 999];
        let k = estimate_rice_k(&deltas);
        let mut enc = [0u8; 256];
        let Ok(enc_len) = golomb_rice_encode(&deltas, k, &mut enc) else {
            assert_eq!(0, 1);
            return;
        };
        let mut dec = [0u32; 12];
        assert!(golomb_rice_decode(&enc[..enc_len], k, &mut dec).is_ok());
        assert_eq!(dec, deltas);

        let mut symbols = [0u8; 256];
        let mut counts = [0u32; 256];
        let mut i = 0;
        while i < symbols.len() {
            let sym = if i % 5 == 0 {
                128u8
            } else if i % 3 == 0 {
                127u8
            } else {
                129u8
            };
            symbols[i] = sym;
            counts[sym as usize] += 1;
            i += 1;
        }
        let Ok(table) = RansFreqTable::from_counts(&counts) else {
            assert_eq!(0, 1);
            return;
        };
        let mut rans_buf = [0u8; 512];
        let Ok(rans_len) = rans4_encode(&symbols, &table, &mut rans_buf) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(rans_len < symbols.len());
        let mut restored = [0u8; 256];
        assert_eq!(rans4_decode(&rans_buf[..rans_len], &table, &mut restored), Ok(()));
        assert_eq!(restored, symbols);
    }
}

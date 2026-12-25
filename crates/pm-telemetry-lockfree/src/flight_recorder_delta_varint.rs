use core::sync::atomic::Ordering;

use pm_abi::SabControlPage;

pub const MAX_VARINT64_BYTES: usize = 10;
pub const MAX_ENCODED_SAMPLE_BYTES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlightRecorderError {
    InvalidRingCapacity,
    BufferTooSmall,
    TruncatedVarint,
    VarintOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlightRecorderSample {
    pub timestamp_us: u64,
    pub metric_kind: u16,
    pub value: i64,
}

#[must_use]
pub const fn zigzag_encode_i64(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

#[must_use]
pub const fn zigzag_decode_i64(encoded: u64) -> i64 {
    ((encoded >> 1) as i64) ^ (-((encoded & 1) as i64))
}

#[must_use]
pub fn encode_leb128_u64(mut value: u64, dst: &mut [u8]) -> Result<usize, FlightRecorderError> {
    let mut written = 0usize;
    loop {
        if written >= dst.len() {
            return Err(FlightRecorderError::BufferTooSmall);
        }
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        dst[written] = byte;
        written += 1;
        if value == 0 {
            return Ok(written);
        }
    }
}

#[must_use]
pub fn decode_leb128_u64(src: &[u8]) -> Result<(u64, usize), FlightRecorderError> {
    let mut result = 0u64;
    let mut shift = 0u32;
    let mut pos = 0usize;
    while pos < src.len() {
        let byte = src[pos];
        pos += 1;
        if shift >= 64 || (shift == 63 && (byte & 0x7F) > 1) {
            return Err(FlightRecorderError::VarintOverflow);
        }
        result |= ((byte & 0x7F) as u64) << shift;
        if (byte & 0x80) == 0 {
            return Ok((result, pos));
        }
        shift += 7;
    }
    Err(FlightRecorderError::TruncatedVarint)
}

pub struct FlightRecorderEncoder {
    last_timestamp_us: u64,
    last_value: i64,
    write_head: u32,
    wrap_count: u32,
    anomaly_latched: bool,
    samples_written: u64,
}

impl FlightRecorderEncoder {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_timestamp_us: 0,
            last_value: 0,
            write_head: 0,
            wrap_count: 0,
            anomaly_latched: false,
            samples_written: 0,
        }
    }

    #[must_use]
    pub const fn write_head(&self) -> u32 {
        self.write_head
    }

    #[must_use]
    pub const fn wrap_count(&self) -> u32 {
        self.wrap_count
    }

    #[must_use]
    pub const fn anomaly_latched(&self) -> bool {
        self.anomaly_latched
    }

    pub fn latch_anomaly(&mut self, ctrl: Option<&SabControlPage>) {
        self.anomaly_latched = true;
        if let Some(page) = ctrl {
            page.flight_recorder
                .fr_anomaly_flag
                .store(1, Ordering::Release);
        }
    }

    #[must_use]
    pub fn record_sample(
        &mut self,
        ring_buf: &mut [u8],
        sample: FlightRecorderSample,
        ctrl: Option<&SabControlPage>,
    ) -> Result<usize, FlightRecorderError> {
        let cap = ring_buf.len();
        if cap < MAX_ENCODED_SAMPLE_BYTES || !cap.is_power_of_two() {
            return Err(FlightRecorderError::InvalidRingCapacity);
        }

        let dt = sample.timestamp_us.wrapping_sub(self.last_timestamp_us);
        let dv = sample.value.wrapping_sub(self.last_value);
        self.last_timestamp_us = sample.timestamp_us;
        self.last_value = sample.value;

        let mut tmp = [0u8; MAX_ENCODED_SAMPLE_BYTES];
        let mut len = 0usize;
        len += encode_leb128_u64(dt, &mut tmp[len..])?;
        len += encode_leb128_u64(sample.metric_kind as u64, &mut tmp[len..])?;
        len += encode_leb128_u64(zigzag_encode_i64(dv), &mut tmp[len..])?;

        let mask = cap - 1;
        let mut cursor = self.write_head as usize;
        let mut i = 0;
        while i < len {
            ring_buf[cursor & mask] = tmp[i];
            cursor += 1;
            if (cursor & mask) == 0 {
                self.wrap_count = self.wrap_count.wrapping_add(1);
            }
            i += 1;
        }

        self.write_head = (cursor & mask) as u32;
        self.samples_written = self.samples_written.saturating_add(1);

        if let Some(page) = ctrl {
            page.flight_recorder
                .fr_wrap_count
                .store(self.wrap_count, Ordering::Relaxed);
            page.flight_recorder
                .fr_write_head
                .store(self.write_head, Ordering::Release);
        }

        Ok(len)
    }
}

impl Default for FlightRecorderEncoder {
    fn default() -> Self {
        Self::new()
    }
}

pub struct FlightRecorderDecoder {
    last_timestamp_us: u64,
    last_value: i64,
}

impl FlightRecorderDecoder {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_timestamp_us: 0,
            last_value: 0,
        }
    }

    #[must_use]
    pub fn decode_linear_stream(
        &mut self,
        encoded: &[u8],
        out: &mut [FlightRecorderSample],
    ) -> Result<usize, FlightRecorderError> {
        let mut pos = 0usize;
        let mut count = 0usize;
        while pos < encoded.len() && count < out.len() {
            let (dt, n0) = decode_leb128_u64(&encoded[pos..])?;
            pos += n0;
            let (kind, n1) = decode_leb128_u64(&encoded[pos..])?;
            let metric_kind =
                u16::try_from(kind).map_err(|_| FlightRecorderError::VarintOverflow)?;
            pos += n1;
            let (zz_dv, n2) = decode_leb128_u64(&encoded[pos..])?;
            pos += n2;

            self.last_timestamp_us = self.last_timestamp_us.wrapping_add(dt);
            self.last_value = self.last_value.wrapping_add(zigzag_decode_i64(zz_dv));
            out[count] = FlightRecorderSample {
                timestamp_us: self.last_timestamp_us,
                metric_kind,
                value: self.last_value,
            };
            count += 1;
        }
        Ok(count)
    }
}

impl Default for FlightRecorderDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_varint_flight_recorder_losslessly_compresses_samples() {
        let ctrl = SabControlPage::new_initialized();
        let mut ring = [0u8; 256];
        let mut enc = FlightRecorderEncoder::new();

        let samples = [
            FlightRecorderSample { timestamp_us: 1_000, metric_kind: 1, value: 300 },
            FlightRecorderSample { timestamp_us: 1_016, metric_kind: 1, value: 295 },
            FlightRecorderSample { timestamp_us: 1_033, metric_kind: 2, value: 310 },
            FlightRecorderSample { timestamp_us: 1_050, metric_kind: 1, value: -50 },
        ];
        let mut total_bytes = 0usize;
        for &s in &samples {
            let Ok(n) = enc.record_sample(&mut ring, s, Some(&ctrl)) else {
                assert_eq!(0, 1);
                return;
            };
            total_bytes += n;
        }
        assert!(total_bytes < samples.len() * 18);
        assert_eq!(
            ctrl.flight_recorder.fr_write_head.load(Ordering::Acquire),
            total_bytes as u32
        );

        let mut dec = FlightRecorderDecoder::new();
        let mut decoded = [FlightRecorderSample {
            timestamp_us: 0,
            metric_kind: 0,
            value: 0,
        }; 4];
        assert_eq!(dec.decode_linear_stream(&ring[..total_bytes], &mut decoded), Ok(4));
        assert_eq!(decoded, samples);

        let mut bad_buf = [0u8; 32];
        let mut n = 0usize;
        let Ok(n0) = encode_leb128_u64(10, &mut bad_buf[n..]) else {
            assert_eq!(0, 1);
            return;
        };
        n += n0;
        let Ok(n1) = encode_leb128_u64(u64::from(u16::MAX) + 1, &mut bad_buf[n..]) else {
            assert_eq!(0, 1);
            return;
        };
        n += n1;
        let Ok(n2) = encode_leb128_u64(0, &mut bad_buf[n..]) else {
            assert_eq!(0, 1);
            return;
        };
        n += n2;
        let mut bad_dec = FlightRecorderDecoder::new();
        assert_eq!(
            bad_dec.decode_linear_stream(&bad_buf[..n], &mut decoded),
            Err(FlightRecorderError::VarintOverflow)
        );
    }

    #[test]
    fn adv_flight_recorder_rejects_truncated_and_overflow_varints() {
        assert_eq!(zigzag_decode_i64(zigzag_encode_i64(i64::MIN)), i64::MIN);
        assert_eq!(zigzag_decode_i64(zigzag_encode_i64(i64::MAX)), i64::MAX);
        assert_eq!(decode_leb128_u64(&[0x80, 0x80]), Err(FlightRecorderError::TruncatedVarint));
        assert_eq!(
            decode_leb128_u64(&[0xFF; 10]),
            Err(FlightRecorderError::VarintOverflow)
        );
        let mut enc = FlightRecorderEncoder::new();
        let mut bad_ring = [0u8; 30];
        let sample = FlightRecorderSample {
            timestamp_us: 1,
            metric_kind: 1,
            value: 0,
        };
        assert_eq!(
            enc.record_sample(&mut bad_ring, sample, None),
            Err(FlightRecorderError::InvalidRingCapacity)
        );
        let mut small = [0u8; 1];
        assert_eq!(
            encode_leb128_u64(128, &mut small),
            Err(FlightRecorderError::BufferTooSmall)
        );
    }
}
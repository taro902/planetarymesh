use pm_numerics::MERSENNE_P61;

pub const TRANSCRIPT_DIGEST_BYTES: usize = 32;

const IV: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];
const MSG_PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FiatShamirTranscript {
    cv: [u32; 8],
    step_counter: u64,
}

#[inline]
const fn g_round(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(mx);
    s[d] = (s[d] ^ s[a]).rotate_right(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(12);
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(my);
    s[d] = (s[d] ^ s[a]).rotate_right(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(7);
}

const fn compress_block(cv: &[u32; 8], block: &[u8; 64], counter: u64, len: u32, flags: u32) -> [u32; 16] {
    let mut m = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let b = i * 4;
        m[i] = u32::from_le_bytes([block[b], block[b + 1], block[b + 2], block[b + 3]]);
        i += 1;
    }
    let mut s = [
        cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
        IV[0], IV[1], IV[2], IV[3],
        counter as u32, (counter >> 32) as u32, len, flags,
    ];
    let mut r = 0;
    while r < 7 {
        g_round(&mut s, 0, 4, 8, 12, m[0], m[1]);
        g_round(&mut s, 1, 5, 9, 13, m[2], m[3]);
        g_round(&mut s, 2, 6, 10, 14, m[4], m[5]);
        g_round(&mut s, 3, 7, 11, 15, m[6], m[7]);
        g_round(&mut s, 0, 5, 10, 15, m[8], m[9]);
        g_round(&mut s, 1, 6, 11, 12, m[10], m[11]);
        g_round(&mut s, 2, 7, 8, 13, m[12], m[13]);
        g_round(&mut s, 3, 4, 9, 14, m[14], m[15]);
        if r < 6 {
            let mut next = [0u32; 16];
            let mut j = 0;
            while j < 16 {
                next[j] = m[MSG_PERM[j]];
                j += 1;
            }
            m = next;
        }
        r += 1;
    }
    let mut k = 0;
    while k < 8 {
        s[k] ^= s[k + 8];
        s[k + 8] ^= cv[k];
        k += 1;
    }
    s
}

impl FiatShamirTranscript {
    #[must_use]
    pub fn new(domain_separator: &[u8]) -> Self {
        let mut t = Self {
            cv: IV,
            step_counter: 0,
        };
        t.append_message(b"PM-FS-DOMAIN", domain_separator);
        t
    }

    fn absorb_raw(&mut self, data: &[u8], tag: u32) {
        let mut pos = 0;
        if data.is_empty() {
            let blk = [0u8; 64];
            let out = compress_block(&self.cv, &blk, self.step_counter, 0, tag);
            self.cv = [
                out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
            ];
            self.step_counter += 1;
            return;
        }
        while pos < data.len() {
            let mut blk = [0u8; 64];
            let take = (data.len() - pos).min(64);
            blk[..take].copy_from_slice(&data[pos..pos + take]);
            let out = compress_block(&self.cv, &blk, self.step_counter, take as u32, tag);
            self.cv = [
                out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
            ];
            self.step_counter += 1;
            pos += take;
        }
    }

    pub fn append_message(&mut self, label: &[u8], msg: &[u8]) {
        self.absorb_raw(&(label.len() as u64).to_le_bytes(), 1);
        self.absorb_raw(label, 1);
        self.absorb_raw(&(msg.len() as u64).to_le_bytes(), 2);
        self.absorb_raw(msg, 2);
    }

    pub fn append_u64(&mut self, label: &[u8], val: u64) {
        self.append_message(label, &val.to_le_bytes());
    }

    #[must_use]
    pub fn challenge_bytes(&mut self, label: &[u8]) -> [u8; TRANSCRIPT_DIGEST_BYTES] {
        self.absorb_raw(label, 0x0B);
        let blk = [0u8; 64];
        let words = compress_block(&self.cv, &blk, self.step_counter, 0, 0x0F);
        self.cv = [
            words[8], words[9], words[10], words[11], words[12], words[13], words[14], words[15],
        ];
        self.step_counter += 1;

        let mut out = [0u8; TRANSCRIPT_DIGEST_BYTES];
        let mut i = 0;
        while i < 8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
            i += 1;
        }
        out
    }

    #[must_use]
    pub fn challenge_u64(&mut self, label: &[u8]) -> u64 {
        let bytes = self.challenge_bytes(label);
        u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ])
    }

    #[must_use]
    pub fn challenge_m61_nonzero(&mut self, label: &[u8]) -> u64 {
        let mut attempt = 0u64;
        loop {
            self.absorb_raw(&attempt.to_le_bytes(), 0x13);
            let raw = self.challenge_u64(label) & MERSENNE_P61;
            if raw != 0 && raw < MERSENNE_P61 {
                return raw;
            }
            attempt += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fiat_shamir_transcript_is_deterministic_and_domain_separated() {
        let mut t1 = FiatShamirTranscript::new(b"PM-FREIVALDS");
        let mut t2 = FiatShamirTranscript::new(b"PM-FREIVALDS");
        let mut t3 = FiatShamirTranscript::new(b"PM-OTHER");

        t1.append_u64(b"epoch", 77);
        t2.append_u64(b"epoch", 77);
        t3.append_u64(b"epoch", 77);

        let c1 = t1.challenge_m61_nonzero(b"alpha_0");
        let c2 = t2.challenge_m61_nonzero(b"alpha_0");
        let c3 = t3.challenge_m61_nonzero(b"alpha_0");
        assert_eq!(c1, c2);
        assert_ne!(c1, c3);
        assert!(c1 > 0 && c1 < MERSENNE_P61);
    }
}
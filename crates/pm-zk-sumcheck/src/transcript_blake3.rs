use crate::field_ext2::{Ext2, m61_reduce_u64};
use alloc::vec::Vec;

const IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const MSG_PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const PARENT: u32 = 1 << 2;
const ROOT: u32 = 1 << 3;

#[inline]
fn g_mix(st: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    st[a] = st[a].wrapping_add(st[b]).wrapping_add(mx);
    st[d] = (st[d] ^ st[a]).rotate_right(16);
    st[c] = st[c].wrapping_add(st[d]);
    st[b] = (st[b] ^ st[c]).rotate_right(12);
    st[a] = st[a].wrapping_add(st[b]).wrapping_add(my);
    st[d] = (st[d] ^ st[a]).rotate_right(8);
    st[c] = st[c].wrapping_add(st[d]);
    st[b] = (st[b] ^ st[c]).rotate_right(7);
}

fn compress(
    cv: &[u32; 8],
    block_words: &[u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
) -> [u32; 16] {
    let mut st = [
        cv[0],
        cv[1],
        cv[2],
        cv[3],
        cv[4],
        cv[5],
        cv[6],
        cv[7],
        IV[0],
        IV[1],
        IV[2],
        IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut m = *block_words;
    for r in 0..7 {
        g_mix(&mut st, 0, 4, 8, 12, m[0], m[1]);
        g_mix(&mut st, 1, 5, 9, 13, m[2], m[3]);
        g_mix(&mut st, 2, 6, 10, 14, m[4], m[5]);
        g_mix(&mut st, 3, 7, 11, 15, m[6], m[7]);
        g_mix(&mut st, 0, 5, 10, 15, m[8], m[9]);
        g_mix(&mut st, 1, 6, 11, 12, m[10], m[11]);
        g_mix(&mut st, 2, 7, 8, 13, m[12], m[13]);
        g_mix(&mut st, 3, 4, 9, 14, m[14], m[15]);
        if r < 6 {
            let mut next_m = [0u32; 16];
            for idx in 0..16 {
                next_m[idx] = m[MSG_PERM[idx]];
            }
            m = next_m;
        }
    }
    for idx in 0..8 {
        st[idx] ^= st[idx + 8];
        st[idx + 8] ^= cv[idx];
    }
    st
}

fn words_from_block(block: &[u8]) -> [u32; 16] {
    let mut padded = [0u8; 64];
    padded[..block.len()].copy_from_slice(block);
    let mut words = [0u32; 16];
    for idx in 0..16 {
        let o = idx * 4;
        words[idx] = u32::from_le_bytes([padded[o], padded[o + 1], padded[o + 2], padded[o + 3]]);
    }
    words
}

fn words_to_hash(words: &[u32; 16]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for idx in 0..8 {
        let b = words[idx].to_le_bytes();
        let o = idx * 4;
        out[o] = b[0];
        out[o + 1] = b[1];
        out[o + 2] = b[2];
        out[o + 3] = b[3];
    }
    out
}

fn first_eight(words: &[u32; 16]) -> [u32; 8] {
    [
        words[0], words[1], words[2], words[3], words[4], words[5], words[6], words[7],
    ]
}

fn parent_words(left: &[u32; 8], right: &[u32; 8]) -> [u32; 16] {
    [
        left[0], left[1], left[2], left[3], left[4], left[5], left[6], left[7], right[0],
        right[1], right[2], right[3], right[4], right[5], right[6], right[7],
    ]
}

pub fn blake3_hash(data: &[u8]) -> [u8; 32] {
    if data.is_empty() {
        let out = compress(&IV, &[0u32; 16], 0, 0, CHUNK_START | CHUNK_END | ROOT);
        return words_to_hash(&out);
    }
    let mut cv_stack: Vec<[u32; 8]> = Vec::new();
    let mut chunk_counter = 0u64;
    let mut pos = 0usize;
    while pos < data.len() {
        let chunk_end = if pos + 1024 < data.len() {
            pos + 1024
        } else {
            data.len()
        };
        let chunk = &data[pos..chunk_end];
        let is_last_chunk = chunk_end == data.len();
        let mut cv = IV;
        let mut cpos = 0usize;
        loop {
            let blk_end = if cpos + 64 < chunk.len() {
                cpos + 64
            } else {
                chunk.len()
            };
            let blk = &chunk[cpos..blk_end];
            let mut flags = 0u32;
            if cpos == 0 {
                flags |= CHUNK_START;
            }
            let is_last_blk = blk_end == chunk.len();
            if is_last_blk {
                flags |= CHUNK_END;
            }
            let bw = words_from_block(blk);
            if is_last_chunk && is_last_blk && cv_stack.is_empty() {
                let out = compress(&cv, &bw, chunk_counter, blk.len() as u32, flags | ROOT);
                return words_to_hash(&out);
            }
            let out = compress(&cv, &bw, chunk_counter, blk.len() as u32, flags);
            cv = first_eight(&out);
            if is_last_blk {
                break;
            }
            cpos += 64;
        }
        chunk_counter += 1;
        pos = chunk_end;
        if !is_last_chunk {
            let mut total = chunk_counter;
            while (total & 1) == 0 {
                if let Some(left) = cv_stack.pop() {
                    let pw = parent_words(&left, &cv);
                    let out = compress(&IV, &pw, 0, 64, PARENT);
                    cv = first_eight(&out);
                }
                total >>= 1;
            }
            cv_stack.push(cv);
        } else {
            while cv_stack.len() > 1 {
                if let Some(left) = cv_stack.pop() {
                    let pw = parent_words(&left, &cv);
                    let out = compress(&IV, &pw, 0, 64, PARENT);
                    cv = first_eight(&out);
                }
            }
            if let Some(left) = cv_stack.pop() {
                let pw = parent_words(&left, &cv);
                let out = compress(&IV, &pw, 0, 64, PARENT | ROOT);
                return words_to_hash(&out);
            }
        }
    }
    [0u8; 32]
}

#[derive(Clone, Debug)]
pub struct FiatShamirTranscript {
    state: [u8; 32],
    counter: u64,
}

impl FiatShamirTranscript {
    pub fn new(domain_label: &[u8]) -> Self {
        let mut buf = Vec::with_capacity(domain_label.len() + 16);
        buf.extend_from_slice(b"pm-zk-fs-v1:");
        buf.extend_from_slice(domain_label);
        Self {
            state: blake3_hash(&buf),
            counter: 0,
        }
    }

    pub fn absorb_bytes(&mut self, tag: u8, bytes: &[u8]) {
        let mut buf = Vec::with_capacity(32 + 2 + 8 + bytes.len());
        buf.extend_from_slice(&self.state);
        buf.push(0x00);
        buf.push(tag);
        buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        buf.extend_from_slice(bytes);
        self.state = blake3_hash(&buf);
    }

    pub fn absorb_u64(&mut self, tag: u8, val: u64) {
        self.absorb_bytes(tag, &val.to_le_bytes());
    }

    pub fn absorb_ext2(&mut self, tag: u8, elem: Ext2) {
        self.absorb_bytes(tag, &elem.to_le_bytes());
    }

    pub fn absorb_root(&mut self, tag: u8, root: &[u8; 32]) {
        self.absorb_bytes(tag, root);
    }

    pub fn squeeze_bytes32(&mut self, tag: u8) -> [u8; 32] {
        let mut buf = [0u8; 42];
        buf[..32].copy_from_slice(&self.state);
        buf[32] = 0x01;
        buf[33] = tag;
        buf[34..42].copy_from_slice(&self.counter.to_le_bytes());
        self.counter = self.counter.wrapping_add(1);
        let out = blake3_hash(&buf);
        self.state = out;
        out
    }

    pub fn challenge_ext2(&mut self, tag: u8) -> Ext2 {
        let bytes = self.squeeze_bytes32(tag);
        let w0 = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let w1 = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        Ext2::new(m61_reduce_u64(w0), m61_reduce_u64(w1))
    }

    pub fn challenge_usize(&mut self, tag: u8, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let bytes = self.squeeze_bytes32(tag);
        let raw = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        (raw as usize) % bound
    }

    pub fn grind_pow_bits(&mut self, bits: u32) -> u64 {
        let mask: u64 = if bits >= 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let mut nonce = 0u64;
        loop {
            let mut buf = [0u8; 40];
            buf[..32].copy_from_slice(&self.state);
            buf[32..40].copy_from_slice(&nonce.to_le_bytes());
            let h = blake3_hash(&buf);
            let head = u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
            if (head & mask) == 0 {
                self.absorb_u64(0xF0, nonce);
                return nonce;
            }
            nonce = nonce.wrapping_add(1);
        }
    }

    pub fn verify_pow_bits(&mut self, bits: u32, nonce: u64) -> bool {
        let mask: u64 = if bits >= 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let mut buf = [0u8; 40];
        buf[..32].copy_from_slice(&self.state);
        buf[32..40].copy_from_slice(&nonce.to_le_bytes());
        let h = blake3_hash(&buf);
        let head = u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
        if (head & mask) != 0 {
            return false;
        }
        self.absorb_u64(0xF0, nonce);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_official_vectors_and_pow_grinding() {
        let h_empty = blake3_hash(b"");
        let exp_empty: [u8; 32] = [
            0xaf, 0x13, 0x49, 0xb9, 0xf5, 0xf9, 0xa1, 0xa6,
            0xa0, 0x40, 0x4d, 0xea, 0x36, 0xdc, 0xc9, 0x49,
            0x9b, 0xcb, 0x25, 0xc9, 0xad, 0xc1, 0x12, 0xb7,
            0xcc, 0x9a, 0x93, 0xca, 0xe4, 0x1f, 0x32, 0x62,
        ];
        assert_eq!(h_empty, exp_empty);

        let h_abc = blake3_hash(b"abc");
        let exp_abc: [u8; 32] = [
            0x64, 0x37, 0xb3, 0xac, 0x38, 0x46, 0x51, 0x33,
            0xff, 0xb6, 0x3b, 0x75, 0x27, 0x3a, 0x8d, 0xb5,
            0x48, 0xc5, 0x58, 0x46, 0x5d, 0x79, 0xdb, 0x03,
            0xfd, 0x35, 0x9c, 0x6c, 0xd5, 0xbd, 0x9d, 0x85,
        ];
        assert_eq!(h_abc, exp_abc);

        let mut tp = FiatShamirTranscript::new(b"pow-test");
        let mut tv = FiatShamirTranscript::new(b"pow-test");
        tp.absorb_ext2(1, Ext2::new(42, 99));
        tv.absorb_ext2(1, Ext2::new(42, 99));
        let nonce = tp.grind_pow_bits(12);
        assert!(tv.verify_pow_bits(12, nonce));
        assert_eq!(tp.challenge_ext2(2), tv.challenge_ext2(2));
    }
}
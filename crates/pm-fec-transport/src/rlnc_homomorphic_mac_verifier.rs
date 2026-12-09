use pm_abi::{
    RLNC_CIPHERTEXT_BYTES as ABI_CT, RLNC_COEFFS_BYTES as ABI_COEFFS,
    RLNC_HM_MAC_BYTES as ABI_MAC, WIRE_MAX_PAYLOAD_BYTES,
};

use crate::raptorq_rfc6330_gf256::gf256_mul;

pub const HM_MAC_KEY_LEN: usize = 32;
pub const RLNC_COEFFS_BYTES: usize = ABI_COEFFS;
pub const HM_MAC_TAG_LEN: usize = ABI_MAC;
pub const RLNC_CIPHERTEXT_BYTES: usize = ABI_CT;
pub const RLNC_BODY_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES;

const VECTOR_KEY_DOMAIN: &[u8] = b"PlanetaryMesh Agrawal-Boneh HM-MAC F256-128 Vector";
const BASIS_MASK_DOMAIN: &[u8] = b"PlanetaryMesh Agrawal-Boneh HM-MAC F256-128 Basis";

const BLAKE3_IV: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];
const MSG_PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];
const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const ROOT: u32 = 1 << 3;
const DERIVE_KEY_CONTEXT: u32 = 1 << 5;
const DERIVE_KEY_MATERIAL: u32 = 1 << 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RlncMacError {
    TagVerificationFailed,
}

#[inline]
const fn g_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

const fn compress(
    cv: &[u32; 8],
    bw: &[u32; 16],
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
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut m = *bw;
    let mut r = 0;
    while r < 7 {
        g_round(&mut st, 0, 4, 8, 12, m[0], m[1]);
        g_round(&mut st, 1, 5, 9, 13, m[2], m[3]);
        g_round(&mut st, 2, 6, 10, 14, m[4], m[5]);
        g_round(&mut st, 3, 7, 11, 15, m[6], m[7]);
        g_round(&mut st, 0, 5, 10, 15, m[8], m[9]);
        g_round(&mut st, 1, 6, 11, 12, m[10], m[11]);
        g_round(&mut st, 2, 7, 8, 13, m[12], m[13]);
        g_round(&mut st, 3, 4, 9, 14, m[14], m[15]);
        if r < 6 {
            let mut next = [0u32; 16];
            let mut i = 0;
            while i < 16 {
                next[i] = m[MSG_PERM[i]];
                i += 1;
            }
            m = next;
        }
        r += 1;
    }
    let mut i = 0;
    while i < 8 {
        st[i] ^= st[i + 8];
        st[i + 8] ^= cv[i];
        i += 1;
    }
    st
}

fn words_from_64(block: &[u8; 64]) -> [u32; 16] {
    let mut out = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let b = i * 4;
        out[i] = u32::from_le_bytes([block[b], block[b + 1], block[b + 2], block[b + 3]]);
        i += 1;
    }
    out
}

fn derive_context_key(domain: &[u8]) -> [u32; 8] {
    let mut block = [0u8; 64];
    let len = domain.len().min(64);
    block[..len].copy_from_slice(&domain[..len]);
    let words = compress(
        &BLAKE3_IV,
        &words_from_64(&block),
        0,
        len as u32,
        CHUNK_START | CHUNK_END | ROOT | DERIVE_KEY_CONTEXT,
    );
    [
        words[0], words[1], words[2], words[3], words[4], words[5], words[6], words[7],
    ]
}

fn xof_block_64(ctx_key: &[u32; 8], seed_block_words: &[u32; 16], seed_len: u32, block_ctr: u64) -> [u8; 64] {
    let words = compress(
        ctx_key,
        seed_block_words,
        block_ctr,
        seed_len,
        CHUNK_START | CHUNK_END | ROOT | DERIVE_KEY_MATERIAL,
    );
    let mut out = [0u8; 64];
    let mut i = 0;
    while i < 16 {
        out[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
        i += 1;
    }
    out
}

#[must_use]
pub fn compute_hm_mac_128(
    master_key: &[u8; HM_MAC_KEY_LEN],
    object_id: u64,
    generation_id: u16,
    coeffs: &[u8; RLNC_COEFFS_BYTES],
    ciphertext: &[u8; RLNC_CIPHERTEXT_BYTES],
) -> [u8; HM_MAC_TAG_LEN] {
    let mut seed_block = [0u8; 64];
    seed_block[0..32].copy_from_slice(master_key);
    seed_block[32..40].copy_from_slice(&object_id.to_be_bytes());
    seed_block[40..42].copy_from_slice(&generation_id.to_be_bytes());
    let seed_words = words_from_64(&seed_block);

    let vec_ctx = derive_context_key(VECTOR_KEY_DOMAIN);
    let basis_ctx = derive_context_key(BASIS_MASK_DOMAIN);

    let mut tag = [0u8; HM_MAC_TAG_LEN];

    let mut j = 0usize;
    let mut xof_ctr = 0u64;
    while j < RLNC_CIPHERTEXT_BYTES {
        let blk = xof_block_64(&vec_ctx, &seed_words, 42, xof_ctr);
        xof_ctr += 1;
        let mut sub = 0usize;
        while sub < 4 && j < RLNC_CIPHERTEXT_BYTES {
            let sym = ciphertext[j];
            if sym != 0 {
                let off = sub * HM_MAC_TAG_LEN;
                let mut t = 0;
                while t < HM_MAC_TAG_LEN {
                    tag[t] ^= gf256_mul(blk[off + t], sym);
                    t += 1;
                }
            }
            sub += 1;
            j += 1;
        }
    }

    let mut i = 0usize;
    let mut b_ctr = 0u64;
    while i < RLNC_COEFFS_BYTES {
        let blk = xof_block_64(&basis_ctx, &seed_words, 42, b_ctr);
        b_ctr += 1;
        let mut sub = 0usize;
        while sub < 4 && i < RLNC_COEFFS_BYTES {
            let c = coeffs[i];
            if c != 0 {
                let off = sub * HM_MAC_TAG_LEN;
                let mut t = 0;
                while t < HM_MAC_TAG_LEN {
                    tag[t] ^= gf256_mul(blk[off + t], c);
                    t += 1;
                }
            }
            sub += 1;
            i += 1;
        }
    }

    tag
}

#[must_use]
pub fn verify_hm_mac_128(
    master_key: &[u8; HM_MAC_KEY_LEN],
    object_id: u64,
    generation_id: u16,
    coeffs: &[u8; RLNC_COEFFS_BYTES],
    tag: &[u8; HM_MAC_TAG_LEN],
    ciphertext: &[u8; RLNC_CIPHERTEXT_BYTES],
) -> Result<(), RlncMacError> {
    let expected = compute_hm_mac_128(master_key, object_id, generation_id, coeffs, ciphertext);
    let mut diff = 0u8;
    let mut i = 0;
    while i < HM_MAC_TAG_LEN {
        diff |= expected[i] ^ tag[i];
        i += 1;
    }
    if diff == 0 {
        Ok(())
    } else {
        Err(RlncMacError::TagVerificationFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rlnc_relay_recoder::{RecodePacketView, derive_recoding_weights, recode_rlnc_packets};

    #[test]
    fn homomorphic_mac_survives_relay_recoding_and_rejects_pollution() {
        let key = [0x3Cu8; HM_MAC_KEY_LEN];
        let obj = 0x1122_3344_5566_7788u64;
        let generation = 5u16;

        let mut c0 = [0u8; RLNC_COEFFS_BYTES];
        let mut c1 = [0u8; RLNC_COEFFS_BYTES];
        c0[0] = 1;
        c1[1] = 1;

        let ct0 = [0xAAu8; RLNC_CIPHERTEXT_BYTES];
        let ct1 = [0x55u8; RLNC_CIPHERTEXT_BYTES];
        let t0 = compute_hm_mac_128(&key, obj, generation, &c0, &ct0);
        let t1 = compute_hm_mac_128(&key, obj, generation, &c1, &ct1);

        assert_eq!(verify_hm_mac_128(&key, obj, generation, &c0, &t0, &ct0), Ok(()));
        assert_eq!(verify_hm_mac_128(&key, obj, generation, &c1, &t1, &ct1), Ok(()));

        let views = [
            RecodePacketView {
                coeffs: &c0,
                hm_mac: &t0,
                ciphertext: &ct0,
            },
            RecodePacketView {
                coeffs: &c1,
                hm_mac: &t1,
                ciphertext: &ct1,
            },
        ];
        let mut weights = [0u8; 2];
        derive_recoding_weights(999, generation, &mut weights);

        let mut rc = [0u8; RLNC_COEFFS_BYTES];
        let mut rt = [0u8; HM_MAC_TAG_LEN];
        let mut rct = [0u8; RLNC_CIPHERTEXT_BYTES];
        assert_eq!(recode_rlnc_packets(&views, &weights, &mut rc, &mut rt, &mut rct), Ok(()));
        assert_eq!(verify_hm_mac_128(&key, obj, generation, &rc, &rt, &rct), Ok(()));

        rct[100] ^= 1;
        assert_eq!(
            verify_hm_mac_128(&key, obj, generation, &rc, &rt, &rct),
            Err(RlncMacError::TagVerificationFailed)
        );
    }
}
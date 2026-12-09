use pm_abi::{RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES};

use crate::raptorq_rfc6330_gf256::gf256_mul_acc_slice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecodeError {
    EmptyInputBatch,
    WeightsLengthMismatch { packets: usize, weights: usize },
    AllZeroWeights,
}

#[derive(Debug, Clone, Copy)]
pub struct RecodePacketView<'a> {
    pub coeffs: &'a [u8; RLNC_COEFFS_BYTES],
    pub hm_mac: &'a [u8; RLNC_HM_MAC_BYTES],
    pub ciphertext: &'a [u8; RLNC_CIPHERTEXT_BYTES],
}

pub fn derive_recoding_weights(relay_seed: u64, generation_id: u16, out_weights: &mut [u8]) {
    let mut state = relay_seed ^ ((generation_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut i = 0;
    while i < out_weights.len() {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let w = ((z as u8) % 255).wrapping_add(1);
        out_weights[i] = w;
        i += 1;
    }
}

#[must_use]
pub fn recode_rlnc_packets(
    inputs: &[RecodePacketView<'_>],
    weights: &[u8],
    out_coeffs: &mut [u8; RLNC_COEFFS_BYTES],
    out_hm_mac: &mut [u8; RLNC_HM_MAC_BYTES],
    out_ciphertext: &mut [u8; RLNC_CIPHERTEXT_BYTES],
) -> Result<(), RecodeError> {
    if inputs.is_empty() {
        return Err(RecodeError::EmptyInputBatch);
    }
    if inputs.len() != weights.len() {
        return Err(RecodeError::WeightsLengthMismatch {
            packets: inputs.len(),
            weights: weights.len(),
        });
    }

    let mut any_nonzero = false;
    let mut k = 0;
    while k < weights.len() {
        if weights[k] != 0 {
            any_nonzero = true;
            break;
        }
        k += 1;
    }
    if !any_nonzero {
        return Err(RecodeError::AllZeroWeights);
    }

    out_coeffs.fill(0);
    out_hm_mac.fill(0);
    out_ciphertext.fill(0);

    let mut i = 0;
    while i < inputs.len() {
        let w = weights[i];
        if w != 0 {
            gf256_mul_acc_slice(out_coeffs, inputs[i].coeffs, w);
            gf256_mul_acc_slice(out_hm_mac, inputs[i].hm_mac, w);
            gf256_mul_acc_slice(out_ciphertext, inputs[i].ciphertext, w);
        }
        i += 1;
    }
    Ok(())
}
use pm_abi::{
    RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES, WIRE_MAX_PAYLOAD_BYTES,
};
use pm_fec_transport::{HM_MAC_KEY_LEN, verify_hm_mac_128};
use pm_numerics::{PRIME_COUNT, reconstruct_signed};
use pm_opfs_dag::{BLAKE3_DIGEST_BYTES, blake3_hash_leaf_chunk};
use pm_verify_adversarial::{DefconCircuitBreaker, DefconLevel, PeerReputation};

use crate::SpinLock;

#[cfg(pm_crypto_linked)]
unsafe extern "C" {
    fn pm_garner_reconstruct_i64(residues: *const [u8; 8]) -> i64;
    fn pm_garner_project_m61(residues: *const [u8; 8]) -> u64;
    fn pm_hm_mac_verify(
        master_key: *const [u8; 32],
        object_id: u64,
        generation_id: u16,
        coeffs: *const [u8; 32],
        tag: *const [u8; 16],
        ciphertext: *const [u8; 1072],
    ) -> u32;
}

pub struct CodecCryptoWorkerRuntime {
    pub defcon: DefconCircuitBreaker,
    pub self_reputation: PeerReputation,
}

impl CodecCryptoWorkerRuntime {
    #[must_use]
    pub const fn new_default() -> Self {
        Self {
            defcon: DefconCircuitBreaker::new(),
            self_reputation: PeerReputation::new_probationary(),
        }
    }

    #[must_use]
    pub fn record_audit(&mut self, byzantine_fault: bool) -> DefconLevel {
        self.defcon.record_audit_outcome(byzantine_fault).level
    }
}

static CODEC_RT: SpinLock<CodecCryptoWorkerRuntime> =
    SpinLock::new(CodecCryptoWorkerRuntime::new_default());

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_crypto_garner_reconstruct_i64(residues_ptr: *const u8) -> i64 {
    if residues_ptr.is_null() {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(residues_ptr, PRIME_COUNT) };
    let mut arr = [0u8; PRIME_COUNT];
    arr.copy_from_slice(slice);

    #[cfg(pm_crypto_linked)]
    {
        return unsafe { pm_garner_reconstruct_i64(&arr) };
    }
    #[cfg(not(pm_crypto_linked))]
    {
        match reconstruct_signed(arr) {
            Ok(out) => out.signed_value,
            Err(_) => 0,
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_crypto_garner_project_m61(residues_ptr: *const u8) -> u64 {
    if residues_ptr.is_null() {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(residues_ptr, PRIME_COUNT) };
    let mut arr = [0u8; PRIME_COUNT];
    arr.copy_from_slice(slice);

    #[cfg(pm_crypto_linked)]
    {
        return unsafe { pm_garner_project_m61(&arr) };
    }
    #[cfg(not(pm_crypto_linked))]
    {
        match reconstruct_signed(arr) {
            Ok(out) => out.mersenne61_value,
            Err(_) => 0,
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_crypto_verify_rlnc_hm_mac(
    key32_ptr: *const u8,
    object_id: u64,
    generation_id: u16,
    body1120_ptr: *const u8,
) -> u32 {
    if key32_ptr.is_null() || body1120_ptr.is_null() {
        return 0;
    }
    let key_slice = unsafe { core::slice::from_raw_parts(key32_ptr, HM_MAC_KEY_LEN) };
    let body_slice = unsafe { core::slice::from_raw_parts(body1120_ptr, WIRE_MAX_PAYLOAD_BYTES) };

    let mut key = [0u8; HM_MAC_KEY_LEN];
    key.copy_from_slice(key_slice);
    let mut coeffs = [0u8; RLNC_COEFFS_BYTES];
    coeffs.copy_from_slice(&body_slice[0..RLNC_COEFFS_BYTES]);
    let mut tag = [0u8; RLNC_HM_MAC_BYTES];
    tag.copy_from_slice(&body_slice[RLNC_COEFFS_BYTES..RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES]);
    let mut ct = [0u8; RLNC_CIPHERTEXT_BYTES];
    ct.copy_from_slice(&body_slice[RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES..WIRE_MAX_PAYLOAD_BYTES]);

    #[cfg(pm_crypto_linked)]
    {
        return unsafe { pm_hm_mac_verify(&key, object_id, generation_id, &coeffs, &tag, &ct) };
    }
    #[cfg(not(pm_crypto_linked))]
    {
        if verify_hm_mac_128(&key, object_id, generation_id, &coeffs, &tag, &ct).is_ok() {
            1
        } else {
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_crypto_blake3_leaf_280kib(
    chunk_index: u64,
    data_ptr: *const u8,
    data_len: usize,
    out_digest32_ptr: *mut u8,
) -> u32 {
    if data_ptr.is_null() || out_digest32_ptr.is_null() {
        return 0;
    }
    let data = unsafe { core::slice::from_raw_parts(data_ptr, data_len) };
    let digest = blake3_hash_leaf_chunk(chunk_index, data);
    let out = unsafe { core::slice::from_raw_parts_mut(out_digest32_ptr, BLAKE3_DIGEST_BYTES) };
    out.copy_from_slice(&digest);
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_crypto_record_audit_defcon(byzantine_fault: u32) -> u32 {
    let mut rt = CODEC_RT.lock();
    rt.record_audit(byzantine_fault != 0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_numerics::encode_i64_residues;

    #[test]
    fn codec_crypto_garner_and_defcon_entry_roundtrip() {
        let res = encode_i64_residues(-123_456_789_012i64);
        let got = unsafe { pm_crypto_garner_reconstruct_i64(res.as_ptr()) };
        assert_eq!(got, -123_456_789_012i64);

        let mut rt = CodecCryptoWorkerRuntime::new_default();
        for _ in 0..98 {
            let _ = rt.record_audit(false);
        }
        let _ = rt.record_audit(true);
        assert_eq!(rt.record_audit(true), DefconLevel::Defcon2CircuitTripped);
    }
}
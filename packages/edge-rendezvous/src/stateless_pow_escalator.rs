use std::net::IpAddr;

use pm_overlay_p2p::{
    BASE_POW_BITS, FlashCrowdPowDampener, MAX_POW_BITS, PowEscalationSnapshot,
    count_leading_zero_bits,
};

pub const POW_COOKIE_BYTES: usize = 32;
pub const POW_WINDOW_MS: u64 = 15_000;
pub const POW_COOKIE_TTL_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowGateError {
    ExpiredCookie,
    InvalidServerMac,
    ClientIpMismatch,
    InsufficientWork {
        achieved_bits: u32,
        required_bits: u8,
    },
    MalformedCookie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatelessChallenge {
    pub epoch_window: u32,
    pub required_bits: u8,
    pub flags: u8,
    pub client_ip_tag: u16,
    pub salt: u64,
    pub server_mac: [u8; 16],
}

impl StatelessChallenge {
    #[must_use]
    pub fn to_bytes(&self) -> [u8; POW_COOKIE_BYTES] {
        let mut out = [0u8; POW_COOKIE_BYTES];
        out[0..4].copy_from_slice(&self.epoch_window.to_be_bytes());
        out[4] = self.required_bits;
        out[5] = self.flags;
        out[6..8].copy_from_slice(&self.client_ip_tag.to_be_bytes());
        out[8..16].copy_from_slice(&self.salt.to_be_bytes());
        out[16..32].copy_from_slice(&self.server_mac);
        out
    }

    #[must_use]
    pub fn from_bytes(raw: &[u8]) -> Result<Self, PowGateError> {
        let Some((arr, _)) = raw.split_first_chunk::<POW_COOKIE_BYTES>() else {
            return Err(PowGateError::MalformedCookie);
        };
        let mut mac = [0u8; 16];
        mac.copy_from_slice(&arr[16..32]);
        Ok(Self {
            epoch_window: u32::from_be_bytes([arr[0], arr[1], arr[2], arr[3]]),
            required_bits: arr[4],
            flags: arr[5],
            client_ip_tag: u16::from_be_bytes([arr[6], arr[7]]),
            salt: u64::from_be_bytes([
                arr[8], arr[9], arr[10], arr[11], arr[12], arr[13], arr[14], arr[15],
            ]),
            server_mac: mac,
        })
    }
}

pub struct StatelessPowEscalator {
    master_secret: [u8; 32],
    dampener: FlashCrowdPowDampener,
    salt_counter: u64,
}

impl StatelessPowEscalator {
    #[must_use]
    pub fn new(master_secret: [u8; 32], target_arrivals_per_sec: u32) -> Self {
        Self {
            master_secret,
            dampener: FlashCrowdPowDampener::new(target_arrivals_per_sec, 1_000),
            salt_counter: 1,
        }
    }

    #[must_use]
    pub fn current_bits(&self) -> u8 {
        self.dampener.current_bits()
    }

    #[must_use]
    pub fn issue_challenge(
        &mut self,
        client_ip: IpAddr,
        now_ms: u64,
    ) -> (StatelessChallenge, PowEscalationSnapshot) {
        let snap = self.dampener.record_arrivals(now_ms, 1);
        let epoch_window = (now_ms / POW_WINDOW_MS) as u32;
        let ip_tag = ip_tag_u16(client_ip);
        let salt = mix64(self.salt_counter ^ now_ms ^ (ip_tag as u64));
        self.salt_counter = self.salt_counter.wrapping_add(1);

        let required_bits = snap.required_bits.clamp(BASE_POW_BITS, MAX_POW_BITS);
        let mac = compute_cookie_mac(
            &self.master_secret,
            epoch_window,
            required_bits,
            0,
            ip_tag,
            salt,
            client_ip,
        );
        (
            StatelessChallenge {
                epoch_window,
                required_bits,
                flags: 0,
                client_ip_tag: ip_tag,
                salt,
                server_mac: mac,
            },
            snap,
        )
    }

    #[must_use]
    pub fn verify_solution(
        &self,
        client_ip: IpAddr,
        challenge: &StatelessChallenge,
        solution_nonce: u64,
        now_ms: u64,
    ) -> Result<u8, PowGateError> {
        let current_window = (now_ms / POW_WINDOW_MS) as u32;
        let max_age_windows = (POW_COOKIE_TTL_MS / POW_WINDOW_MS) as u32;
        if challenge.epoch_window > current_window
            || current_window.saturating_sub(challenge.epoch_window) > max_age_windows
        {
            return Err(PowGateError::ExpiredCookie);
        }

        let ip_tag = ip_tag_u16(client_ip);
        if challenge.client_ip_tag != ip_tag {
            return Err(PowGateError::ClientIpMismatch);
        }

        let expected_mac = compute_cookie_mac(
            &self.master_secret,
            challenge.epoch_window,
            challenge.required_bits,
            challenge.flags,
            challenge.client_ip_tag,
            challenge.salt,
            client_ip,
        );
        if !ct_eq_16(&expected_mac, &challenge.server_mac) {
            return Err(PowGateError::InvalidServerMac);
        }

        let work_digest = evaluate_pow_digest(challenge, solution_nonce);
        let lz = count_leading_zero_bits(&work_digest);
        if lz < (challenge.required_bits as u32) {
            return Err(PowGateError::InsufficientWork {
                achieved_bits: lz,
                required_bits: challenge.required_bits,
            });
        }
        Ok(challenge.required_bits)
    }

    #[must_use]
    pub fn solve_bounded(challenge: &StatelessChallenge, max_iters: u64) -> Option<u64> {
        let mut nonce = 0u64;
        while nonce < max_iters {
            let digest = evaluate_pow_digest(challenge, nonce);
            if count_leading_zero_bits(&digest) >= (challenge.required_bits as u32) {
                return Some(nonce);
            }
            nonce += 1;
        }
        None
    }
}

#[must_use]
fn ct_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut diff = 0u8;
    let mut i = 0;
    while i < 16 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    diff == 0
}

#[must_use]
fn ip_bytes_16(ip: IpAddr) -> [u8; 16] {
    match ip {
        IpAddr::V4(v4) => {
            let mut out = [0u8; 16];
            out[10] = 0xFF;
            out[11] = 0xFF;
            out[12..16].copy_from_slice(&v4.octets());
            out
        }
        IpAddr::V6(v6) => v6.octets(),
    }
}

#[must_use]
fn ip_tag_u16(ip: IpAddr) -> u16 {
    let b = ip_bytes_16(ip);
    let mut acc = 0x9E37_79B9_7F4A_7C15u64;
    let mut i = 0;
    while i < 16 {
        acc = mix64(acc ^ ((b[i] as u64) << ((i & 7) * 8)));
        i += 1;
    }
    (acc & 0xFFFF) as u16
}

#[must_use]
fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[must_use]
fn keyed_hash_32(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut s0 = u64::from_le_bytes([
        key[0], key[1], key[2], key[3], key[4], key[5], key[6], key[7],
    ]);
    let mut s1 = u64::from_le_bytes([
        key[8], key[9], key[10], key[11], key[12], key[13], key[14], key[15],
    ]);
    let mut s2 = u64::from_le_bytes([
        key[16], key[17], key[18], key[19], key[20], key[21], key[22], key[23],
    ]);
    let mut s3 = u64::from_le_bytes([
        key[24], key[25], key[26], key[27], key[28], key[29], key[30], key[31],
    ]);

    let mut i = 0usize;
    while i < data.len() {
        let w = (data[i] as u64).wrapping_add((i as u64) << 8);
        s0 = mix64(s0 ^ w);
        s1 = mix64(s1 ^ s0.rotate_left(17));
        s2 = mix64(s2 ^ s1.rotate_left(29));
        s3 = mix64(s3 ^ s2.rotate_left(43));
        i += 1;
    }

    let mut out = [0u8; 32];
    out[0..8].copy_from_slice(&mix64(s0 ^ s3).to_be_bytes());
    out[8..16].copy_from_slice(&mix64(s1 ^ s0).to_be_bytes());
    out[16..24].copy_from_slice(&mix64(s2 ^ s1).to_be_bytes());
    out[24..32].copy_from_slice(&mix64(s3 ^ s2).to_be_bytes());
    out
}

#[must_use]
fn compute_cookie_mac(
    secret: &[u8; 32],
    epoch_window: u32,
    required_bits: u8,
    flags: u8,
    ip_tag: u16,
    salt: u64,
    client_ip: IpAddr,
) -> [u8; 16] {
    let mut msg = [0u8; 32];
    msg[0..4].copy_from_slice(&epoch_window.to_be_bytes());
    msg[4] = required_bits;
    msg[5] = flags;
    msg[6..8].copy_from_slice(&ip_tag.to_be_bytes());
    msg[8..16].copy_from_slice(&salt.to_be_bytes());
    msg[16..32].copy_from_slice(&ip_bytes_16(client_ip));
    let digest = keyed_hash_32(secret, &msg);
    let mut mac = [0u8; 16];
    mac.copy_from_slice(&digest[0..16]);
    mac
}

#[must_use]
pub fn evaluate_pow_digest(challenge: &StatelessChallenge, solution_nonce: u64) -> [u8; 32] {
    let cookie = challenge.to_bytes();
    let mut nonce_bytes = [0u8; 8];
    nonce_bytes.copy_from_slice(&solution_nonce.to_be_bytes());
    keyed_hash_32(&cookie, &nonce_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn stateless_pow_cookie_issues_solves_and_rejects_wrong_ip() {
        let mut esc = StatelessPowEscalator::new([0x42u8; 32], 1_000);
        let client_a = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10));
        let client_b = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 11));

        let (chal, _) = esc.issue_challenge(client_a, 100_000);
        let Some(nonce) = StatelessPowEscalator::solve_bounded(&chal, 500_000) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(
            esc.verify_solution(client_a, &chal, nonce, 105_000),
            Ok(chal.required_bits)
        );
        assert_eq!(
            esc.verify_solution(client_b, &chal, nonce, 105_000),
            Err(PowGateError::ClientIpMismatch)
        );
        assert_eq!(
            esc.verify_solution(client_a, &chal, nonce, 200_000),
            Err(PowGateError::ExpiredCookie)
        );
    }
}
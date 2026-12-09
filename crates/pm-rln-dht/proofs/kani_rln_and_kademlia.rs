pub const KANI_KAD_K: usize = 20;
pub const KANI_KAD_ALPHA: usize = 3;
pub const KANI_WIRE_HDR: usize = 32;
pub const KANI_RLN_HDR: usize = 80;
pub const KANI_MAX_PAYLOAD: usize = 1_120;
pub const KANI_MAX_FRAME: usize = 1_152;
pub const KANI_IPV6_MTU: usize = 1_280;

pub fn kani_classify_rln_pair(
    ep1: u8,
    ep2: u8,
    null1: u32,
    null2: u32,
    x1: u32,
    x2: u32,
    y1: u32,
) -> u8 {
    let _ = y1;
    if ep1 == ep2 && null1 == null2 {
        if x1 != x2 {
            2
        } else {
            1
        }
    } else {
        0
    }
}

#[kani::proof]
fn proof_kademlia_xor_metric_and_bucket_bounds() {
    let a: u32 = kani::any();
    let b: u32 = kani::any();
    let dist_ab = a ^ b;
    let dist_ba = b ^ a;
    assert!(dist_ab == dist_ba);
    assert!((a ^ a) == 0);
    if a != b {
        let lz = dist_ab.leading_zeros() as usize;
        assert!(lz < 32);
        let bucket = 31 - lz;
        assert!(bucket < 32);
    }
}

#[kani::proof]
fn proof_kademlia_kbucket_cap_k20_and_slash_reject() {
    let cur_len: usize = usize::from(kani::any::<u8>() % 21);
    let is_slashed: bool = kani::any();
    let is_existing: bool = kani::any();

    let next_len = if is_slashed {
        cur_len
    } else if is_existing && cur_len > 0 {
        cur_len
    } else if cur_len >= KANI_KAD_K {
        KANI_KAD_K
    } else {
        cur_len + 1
    };

    assert!(next_len <= KANI_KAD_K);
    assert!(KANI_KAD_ALPHA <= KANI_KAD_K);
    if is_slashed {
        assert!(next_len == cur_len);
    }
}

#[kani::proof]
fn proof_rln_double_signal_nullifier_collision_detection() {
    let ep1: u8 = kani::any();
    let ep2: u8 = kani::any();
    let null1: u32 = kani::any();
    let null2: u32 = kani::any();
    let x1: u32 = kani::any();
    let x2: u32 = kani::any();
    let y1: u32 = kani::any();

    let status = kani_classify_rln_pair(ep1, ep2, null1, null2, x1, x2, y1);
    if ep1 == ep2 && null1 == null2 && x1 != x2 {
        assert!(status == 2);
    } else if ep1 == ep2 && null1 == null2 && x1 == x2 {
        assert!(status == 1);
    } else {
        assert!(status == 0);
    }
}

#[kani::proof]
fn proof_rln_shamir_deg1_cross_mul_identity_p251() {
    let p: u32 = 251;
    let vals: [u32; 8] = [0, 1, 2, 13, 125, 126, 249, 250];
    let i0: usize = kani::any();
    let i1: usize = kani::any();
    let i2: usize = kani::any();
    let i3: usize = kani::any();
    if !(i0 < 8 && i1 < 8 && i2 < 8 && i3 < 8) {
        return;
    }
    let a0: u32 = vals[i0];
    let a1: u32 = vals[i1];
    let x1: u32 = vals[i2];
    let x2: u32 = vals[i3];

    let y1: u32 = (a0 + a1 * x1) % p;
    let y2: u32 = (a0 + a1 * x2) % p;
    let lhs: u32 = (y1 * x2 + p * p - y2 * x1) % p;
    let dx: u32 = (x2 + p - x1) % p;
    let rhs: u32 = (a0 * dx) % p;
    assert!(lhs == rhs);
}

#[kani::proof]
fn proof_wire_kind10_subkind0x06_ipv6_mtu() {
    let body_len: usize = usize::from(kani::any::<u16>() % 1_041);
    let payload_len = KANI_RLN_HDR + body_len;
    let frame_len = KANI_WIRE_HDR + payload_len;
    assert!(payload_len <= KANI_MAX_PAYLOAD);
    assert!(frame_len <= KANI_MAX_FRAME);
    assert!(frame_len < KANI_IPV6_MTU);
}

#[kani::proof]
fn proof_sab_cl22_alignment_and_boundaries() {
    let cl22_off: usize = 2_816;
    let cl22_base: usize = 704;
    assert!((cl22_off & 127) == 0);
    assert!(cl22_base * 4 == cl22_off);
    assert!(cl22_off == 2_688 + 128);
    assert!(cl22_off + 128 == 2_944);
}
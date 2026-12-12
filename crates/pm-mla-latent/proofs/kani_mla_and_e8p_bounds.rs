pub fn kani_pair_from_idx(idx: u8) -> (usize, usize) {
    if idx < 7 {
        (0, usize::from(idx) + 1)
    } else if idx < 13 {
        (1, usize::from(idx - 7) + 2)
    } else if idx < 18 {
        (2, usize::from(idx - 13) + 3)
    } else if idx < 22 {
        (3, usize::from(idx - 18) + 4)
    } else if idx < 25 {
        (4, usize::from(idx - 22) + 5)
    } else if idx < 27 {
        (5, usize::from(idx - 25) + 6)
    } else {
        (6, 7)
    }
}

pub fn kani_decode_e8p_code(code: u8) -> [i8; 8] {
    let mut w = [0i8; 8];
    if code < 128 {
        let mut parity: u8 = 0;
        let mut k: usize = 0;
        while k < 7 {
            let bit = (code >> k) & 1;
            parity ^= bit;
            w[k] = if bit == 1 { -1 } else { 1 };
            k += 1;
        }
        w[7] = if parity == 1 { -1 } else { 1 };
    } else if code < 240 {
        let rem = code - 128;
        let pair_idx = rem >> 2;
        let s0 = rem & 1;
        let s1 = (rem >> 1) & 1;
        let (i, j) = kani_pair_from_idx(pair_idx);
        w[i] = if s0 == 1 { -2 } else { 2 };
        w[j] = if s1 == 1 { -2 } else { 2 };
    } else if code > 240 {
        let m = code - 240;
        let lo_odd = usize::from(m & 1);
        let s0: i8 = if ((m >> 1) & 1) == 1 { -1 } else { 1 };
        let s1: i8 = if ((m >> 2) & 1) == 1 { -1 } else { 1 };
        let hi_inv: i8 = if ((m >> 3) & 1) == 1 { -1 } else { 1 };
        w[lo_odd] = s0;
        w[lo_odd + 2] = s1;
        w[4 + lo_odd] = s0 * hi_inv;
        w[6 + lo_odd] = s1 * hi_inv;
    }
    w
}

pub fn kani_wht8(x: [i32; 8]) -> [i32; 8] {
    let a0 = x[0] + x[1];
    let a1 = x[0] - x[1];
    let a2 = x[2] + x[3];
    let a3 = x[2] - x[3];
    let a4 = x[4] + x[5];
    let a5 = x[4] - x[5];
    let a6 = x[6] + x[7];
    let a7 = x[6] - x[7];

    let b0 = a0 + a2;
    let b1 = a1 + a3;
    let b2 = a0 - a2;
    let b3 = a1 - a3;
    let b4 = a4 + a6;
    let b5 = a5 + a7;
    let b6 = a4 - a6;
    let b7 = a5 - a7;

    [
        b0 + b4,
        b1 + b5,
        b2 + b6,
        b3 + b7,
        b0 - b4,
        b1 - b5,
        b2 - b6,
        b3 - b7,
    ]
}

#[kani::proof]
fn proof_mla_q2_28_44x_exact_ratio_and_pack_roundtrip() {
    let gqa_bytes: u64 = 2_048 * 2;
    let mla_vals: u64 = 512 + 64;
    let mla_bytes: u64 = mla_vals / 4;
    assert!(gqa_bytes == 4_096);
    assert!(mla_bytes == 144);
    assert!(gqa_bytes * 9 == mla_bytes * 256);

    let q0: u8 = kani::any::<u8>() & 3;
    let q1: u8 = kani::any::<u8>() & 3;
    let q2: u8 = kani::any::<u8>() & 3;
    let q3: u8 = kani::any::<u8>() & 3;
    let packed: u8 = q0 | (q1 << 2) | (q2 << 4) | (q3 << 6);

    assert!((packed & 3) == q0);
    assert!(((packed >> 2) & 3) == q1);
    assert!(((packed >> 4) & 3) == q2);
    assert!(((packed >> 6) & 3) == q3);

    let l0: i32 = 2 * i32::from(q0) - 3;
    let l1: i32 = 2 * i32::from(q1) - 3;
    let l2: i32 = 2 * i32::from(q2) - 3;
    let l3: i32 = 2 * i32::from(q3) - 3;
    assert!((-3..=3).contains(&l0) && (l0 & 1) != 0);
    assert!((-3..=3).contains(&l1) && (l1 & 1) != 0);
    assert!((-3..=3).contains(&l2) && (l2 & 1) != 0);
    assert!((-3..=3).contains(&l3) && (l3 & 1) != 0);
}

#[kani::proof]
#[kani::solver(z3)]
fn proof_wht8_involution_and_no_overflow() {
    let x: [i32; 8] = [
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
        i32::from(kani::any::<i16>()) >> 3,
    ];
    let h = kani_wht8(x);
    let hh = kani_wht8(h);
    let mut k: usize = 0;
    while k < 8 {
        assert!(hh[k] == 8 * x[k]);
        k += 1;
    }
}

#[kani::proof]
fn proof_e8p_codebook_lattice_invariants_all_256() {
    let code: u8 = kani::any();
    let v = kani_decode_e8p_code(code);
    let mut sum: i32 = 0;
    let mut norm_sq: i32 = 0;
    let mut nz_lo: u8 = 0;
    let mut nz_hi: u8 = 0;
    let mut k: usize = 0;
    while k < 8 {
        let c = v[k];
        assert!((-2..=2).contains(&c));
        sum += i32::from(c);
        norm_sq += i32::from(c) * i32::from(c);
        if c != 0 {
            if k < 4 {
                nz_lo += 1;
            } else {
                nz_hi += 1;
            }
        }
        k += 1;
    }
    assert!((sum & 1) == 0);
    if code < 240 {
        assert!(norm_sq == 8);
    } else if code == 240 {
        assert!(norm_sq == 0);
        assert!(nz_lo == 0 && nz_hi == 0);
    } else {
        assert!(norm_sq == 4);
        assert!(nz_lo == 2 && nz_hi == 2);
    }
}

#[kani::proof]
fn proof_e8p_u32_pack_and_moe_tab_budgets() {
    let c0: u8 = kani::any();
    let c1: u8 = kani::any();
    let c2: u8 = kani::any();
    let c3: u8 = kani::any();
    let word = u32::from_le_bytes([c0, c1, c2, c3]);
    let out = word.to_le_bytes();
    assert!(out[0] == c0 && out[1] == c1 && out[2] == c2 && out[3] == c3);

    let tab_bytes: u64 = 536_870_912;
    let b671: u64 = 671_000_000_000u64 / 8;
    let b1200: u64 = 1_200_000_000_000u64 / 8;
    assert!(b671 == 83_875_000_000);
    assert!(b671.div_ceil(tab_bytes) == 157);
    assert!(b1200 == 150_000_000_000);
    assert!(b1200.div_ceil(tab_bytes) == 280);
    assert!(b1200 * 16 == 1_200_000_000_000u64 * 2);
}

#[kani::proof]
fn proof_ring_torus_overlap_10mbps_to_100mbps() {
    let bw_mbps: u64 = u64::from(kani::any::<u8>() % 91) + 10;
    let rtt_ms: u64 = u64::from(kani::any::<u8>() % 26);
    let rtt_us: u64 = rtt_ms * 1_000;
    let t_comp_us: u64 = 1_099_511;
    let block_bits: u64 = 589_824 * 8;
    assert!(bw_mbps * (t_comp_us - rtt_us) > block_bits);

    let t_comm_50: u64 = 25_000 + (block_bits * 1_000_000).div_ceil(50_000_000);
    let t_comm_10: u64 = 25_000 + (block_bits * 1_000_000).div_ceil(10_000_000);
    assert!(t_comm_50 == 119_372);
    assert!((t_comp_us * 100) / t_comm_50 == 921);
    assert!(t_comm_10 == 496_860);
    assert!(t_comm_10 < t_comp_us);
}

#[kani::proof]
fn proof_wire_ipv6_mtu_and_sab_cl17_alignment() {
    let chunk_len: usize = usize::from(kani::any::<u16>() % 1_105);
    let payload_len = 16 + chunk_len;
    let frame_len = 32 + payload_len;
    assert!(payload_len <= 1_120);
    assert!(frame_len <= 1_152);
    assert!(frame_len < 1_280);

    let cl17_offset: usize = 2_176;
    let cl17_i32_base: usize = 544;
    assert!((cl17_offset & 127) == 0);
    assert!(cl17_i32_base * 4 == cl17_offset);
    assert!(cl17_offset + 128 == 2_304);
}
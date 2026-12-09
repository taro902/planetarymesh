use vstd::prelude::*;

verus! {

pub open spec fn rlnc_wire_frame_bytes(header: nat, coeffs: nat, mac: nat, payload: nat) -> nat {
    header + coeffs + mac + payload
}

pub open spec fn dense_gauss_row_ops(w: nat) -> nat {
    if w > 0 { (w * (w - 1)) as nat } else { 0 }
}

pub open spec fn systematic_banded_row_ops_upper(m: nat, band: nat) -> nat {
    m * band + m * m
}

pub proof fn lemma_rlnc_type8_frame_fits_ipv6_mtu_and_simd128()
    ensures
        rlnc_wire_frame_bytes(32, 32, 16, 1072) == 1152,
        rlnc_wire_frame_bytes(32, 32, 16, 1072) < 1280,
        1072nat == 67nat * 16nat,
{
}

pub proof fn lemma_banded_index_always_within_window(start: nat, off: nat, w: nat)
    requires
        w == 32,
        off < 6,
    ensures
        (start + off) % w < 32,
{
}

pub proof fn lemma_systematic_banded_beats_full_dense_at_wan_loss(m: nat)
    requires
        1 <= m,
        m <= 16,
    ensures
        systematic_banded_row_ops_upper(m, 6) < dense_gauss_row_ops(32),
{
    assert(m * 6 + m * m <= 16 * 6 + 16 * 16) by (nonlinear_arith)
        requires
            1 <= m,
            m <= 16,
    ;
}

}
use vstd::prelude::*;

verus! {

#[derive(Copy, Clone)]
pub struct TileCandidateSpec {
    pub bm: nat,
    pub bn: nat,
    pub bk: nat,
}

pub open spec fn smem_bytes_spec(c: TileCandidateSpec, elem_bytes: nat) -> nat {
    (c.bm * c.bk + c.bk * c.bn) * elem_bytes
}

pub open spec fn valid_4wide_candidate_spec(c: TileCandidateSpec) -> bool {
    let smem: nat = smem_bytes_spec(c, 4nat);
    c.bm > 0nat
        && c.bn > 0nat
        && c.bk > 0nat
        && c.bm % 4nat == 0nat
        && c.bn % 4nat == 0nat
        && c.bk % 4nat == 0nat
        && 2048nat <= smem
        && smem <= 16384nat
        && smem % 16nat == 0nat
}

pub open spec fn default_candidates_spec() -> Seq<TileCandidateSpec> {
    seq![
        TileCandidateSpec { bm: 16nat, bn: 16nat, bk: 16nat },
        TileCandidateSpec { bm: 32nat, bn: 32nat, bk: 16nat },
        TileCandidateSpec { bm: 64nat, bn: 32nat, bk: 16nat },
        TileCandidateSpec { bm: 64nat, bn: 64nat, bk: 8nat },
    ]
}

pub open spec fn div_ceil_spec(a: nat, b: nat) -> nat {
    if a == 0nat || b == 0nat {
        0nat
    } else {
        ((a + b - 1) as nat) / b
    }
}

pub open spec fn micro_batch_count_spec(est_us: nat) -> nat {
    let q: nat = div_ceil_spec(est_us, 300nat);
    if q < 1nat { 1nat } else { q }
}

pub open spec fn per_batch_us_spec(est_us: nat) -> nat {
    div_ceil_spec(est_us, micro_batch_count_spec(est_us))
}

pub proof fn lemma_default_candidates_all_valid()
    ensures
        default_candidates_spec().len() == 4nat,
        forall|i: int|
            0 <= i && i < 4 ==> #[trigger] valid_4wide_candidate_spec(default_candidates_spec()[i]),
{
    let cs: Seq<TileCandidateSpec> = default_candidates_spec();
    assert(cs.len() == 4nat);
    assert(smem_bytes_spec(cs[0], 4nat) == 2048nat);
    assert(smem_bytes_spec(cs[1], 4nat) == 4096nat);
    assert(smem_bytes_spec(cs[2], 4nat) == 6144nat);
    assert(smem_bytes_spec(cs[3], 4nat) == 4096nat);
    assert forall|i: int| 0 <= i && i < 4 implies #[trigger] valid_4wide_candidate_spec(cs[i]) by {
        if i == 0 {
            assert(cs[0].bm == 16nat && cs[0].bn == 16nat && cs[0].bk == 16nat);
        } else if i == 1 {
            assert(cs[1].bm == 32nat && cs[1].bn == 32nat && cs[1].bk == 16nat);
        } else if i == 2 {
            assert(cs[2].bm == 64nat && cs[2].bn == 32nat && cs[2].bk == 16nat);
        } else {
            assert(cs[3].bm == 64nat && cs[3].bn == 64nat && cs[3].bk == 8nat);
        }
    };
}

pub proof fn lemma_div_ceil_pos_and_cover(a: nat, b: nat)
    requires
        a > 0nat,
        b > 0nat,
    ensures
        div_ceil_spec(a, b) >= 1nat,
        div_ceil_spec(a, b) * b >= a,
{
    let num: nat = ((a + b) - 1) as nat;
    let q: nat = num / b;
    let r: nat = num % b;
    assert(num == q * b + r && r < b) by (nonlinear_arith)
        requires
            b > 0nat,
            q == num / b,
            r == num % b,
    ;
    assert(num + 1nat == a + b);
    assert(q * b >= a);
    assert(q >= 1nat) by (nonlinear_arith)
        requires
            a > 0nat,
            b > 0nat,
            q * b >= a,
    ;
    assert(div_ceil_spec(a, b) == q);
}

#[verifier::rlimit(30)]
pub proof fn lemma_roofline_denominators_nonzero(
    m: nat,
    n: nat,
    k: nat,
    elem_bytes: nat,
    peak_gflops_q16: nat,
    mem_bw_gbps_q16: nat,
    c: TileCandidateSpec,
)
    requires
        m > 0nat,
        n > 0nat,
        k > 0nat,
        elem_bytes > 0nat,
        peak_gflops_q16 > 0nat,
        mem_bw_gbps_q16 > 0nat,
        c.bm > 0nat,
        c.bn > 0nat,
        c.bk > 0nat,
    ensures
        smem_bytes_spec(c, elem_bytes) > 0nat,
        peak_gflops_q16 * 1000nat > 0nat,
        mem_bw_gbps_q16 * 1000nat > 0nat,
        div_ceil_spec(m, c.bm) * div_ceil_spec(n, c.bn) * div_ceil_spec(k, c.bk) * smem_bytes_spec(c, elem_bytes) > 0nat,
        m * n * k * 2nat > 0nat,
        c.bm * c.bn * c.bk * 2nat > 0nat,
{
    let a: nat = c.bm * c.bk;
    let b: nat = c.bk * c.bn;
    assert(a > 0nat) by (nonlinear_arith)
        requires
            c.bm > 0nat,
            c.bk > 0nat,
            a == c.bm * c.bk,
    ;
    assert(b > 0nat) by (nonlinear_arith)
        requires
            c.bk > 0nat,
            c.bn > 0nat,
            b == c.bk * c.bn,
    ;
    let smem: nat = (a + b) * elem_bytes;
    assert(smem > 0nat) by (nonlinear_arith)
        requires
            a > 0nat,
            b > 0nat,
            elem_bytes > 0nat,
            smem == (a + b) * elem_bytes,
    ;
    assert(smem == smem_bytes_spec(c, elem_bytes));
    assert(peak_gflops_q16 * 1000nat > 0nat) by (nonlinear_arith)
        requires
            peak_gflops_q16 > 0nat,
    ;
    assert(mem_bw_gbps_q16 * 1000nat > 0nat) by (nonlinear_arith)
        requires
            mem_bw_gbps_q16 > 0nat,
    ;
    lemma_div_ceil_pos_and_cover(m, c.bm);
    lemma_div_ceil_pos_and_cover(n, c.bn);
    lemma_div_ceil_pos_and_cover(k, c.bk);
    let tm: nat = div_ceil_spec(m, c.bm);
    let tn: nat = div_ceil_spec(n, c.bn);
    let tk: nat = div_ceil_spec(k, c.bk);
    assert(tm * tn >= 1nat) by (nonlinear_arith)
        requires
            tm >= 1nat,
            tn >= 1nat,
    ;
    assert(tm * tn * tk >= 1nat) by (nonlinear_arith)
        requires
            tm * tn >= 1nat,
            tk >= 1nat,
    ;
    assert(tm * tn * tk * smem > 0nat) by (nonlinear_arith)
        requires
            tm * tn * tk >= 1nat,
            smem > 0nat,
    ;
    assert(m * n > 0nat) by (nonlinear_arith)
        requires
            m > 0nat,
            n > 0nat,
    ;
    assert(m * n * k * 2nat > 0nat) by (nonlinear_arith)
        requires
            m * n > 0nat,
            k > 0nat,
    ;
    assert(c.bm * c.bn > 0nat) by (nonlinear_arith)
        requires
            c.bm > 0nat,
            c.bn > 0nat,
    ;
    assert(c.bm * c.bn * c.bk * 2nat > 0nat) by (nonlinear_arith)
        requires
            c.bm * c.bn > 0nat,
            c.bk > 0nat,
    ;
}

#[verifier::rlimit(30)]
pub proof fn lemma_micro_batch_300us_governor(est_us: nat)
    ensures
        micro_batch_count_spec(est_us) >= 1nat,
        per_batch_us_spec(est_us) <= 300nat,
        micro_batch_count_spec(est_us) * per_batch_us_spec(est_us) >= est_us,
        est_us > 0nat ==> per_batch_us_spec(est_us) >= 1nat,
{
    let b: nat = micro_batch_count_spec(est_us);
    let per: nat = per_batch_us_spec(est_us);
    if est_us == 0nat {
        assert(div_ceil_spec(0nat, 300nat) == 0nat);
        assert(b == 1nat);
        assert(per == 0nat);
    } else {
        lemma_div_ceil_pos_and_cover(est_us, 300nat);
        assert(b == div_ceil_spec(est_us, 300nat));
        assert(b >= 1nat);
        assert(b * 300nat >= est_us);
        lemma_div_ceil_pos_and_cover(est_us, b);
        assert(per >= 1nat);
        assert(per * b >= est_us);
        let num: nat = ((est_us + b) - 1) as nat;
        assert(num + 1nat == est_us + b);
        assert(num < b * 301nat) by (nonlinear_arith)
            requires
                est_us <= b * 300nat,
                b >= 1nat,
                num + 1nat == est_us + b,
        ;
        assert(per == num / b);
        assert(per <= 300nat) by (nonlinear_arith)
            requires
                b >= 1nat,
                num < b * 301nat,
                per == num / b,
        ;
        assert(b * per >= est_us) by (nonlinear_arith)
            requires
                per * b >= est_us,
        ;
    }
}

#[verifier::rlimit(30)]
pub fn split_micro_batches_verified(est_us: u64) -> (out: (u64, u64))
    requires
        est_us <= 0x00FF_FFFF_FFFFu64,
    ensures
        out.0 >= 1u64,
        out.1 <= 300u64,
        (out.0 as nat) * (out.1 as nat) >= (est_us as nat),
{
    proof {
        lemma_micro_batch_300us_governor(est_us as nat);
    }
    if est_us == 0u64 {
        (1u64, 0u64)
    } else {
        let q: u64 = (est_us + 299u64) / 300u64;
        let b: u64 = if q < 1u64 { 1u64 } else { q };
        assert((b as nat) == micro_batch_count_spec(est_us as nat));
        assert(b <= est_us);
        let per: u64 = ((est_us + b) - 1u64) / b;
        assert((per as nat) == per_batch_us_spec(est_us as nat));
        (b, per)
    }
}

}

fn main() {}

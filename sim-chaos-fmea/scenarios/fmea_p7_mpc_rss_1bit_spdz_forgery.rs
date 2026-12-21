use pm_mpc_rss::correlated_prg::{Blake3Prg, PairwiseZeroPrg};
use pm_mpc_rss::field_fp61_ext2::Fp61;
use pm_mpc_rss::matmul_1rtt::communication_savings_report;
use pm_mpc_rss::rss_shares::{deal_global_key, deal_matrix, RssShareExt2};
use pm_mpc_rss::spdz_mac_check::{
    execute_zk_matrix_mac_check_3party, reconstruct_authenticated_matrix_3party, MpcRssPartyNode,
};
use pm_mpc_rss::{MpcRssError, PartyId};

pub fn run_scenario() -> Result<(), MpcRssError> {
    let session_id = 0x504D_F701_0000_0001u64;
    let m = 4usize;
    let k = 32usize;
    let n = 6usize;

    let savings = communication_savings_report(m, k, n)?;
    if savings.bandwidth_savings_factor != (2 * k) as u64 || savings.rounds_matrix_reshare != 1 {
        return Err(MpcRssError::DimensionMismatch);
    }

    let mut dealer = Blake3Prg::new([0x31; 32], session_id);
    let delta = dealer.next_ext2();
    let keys = deal_global_key(delta, &mut dealer);
    let prgs = PairwiseZeroPrg::from_ring_seeds(session_id, [0x11; 32], [0x22; 32], [0x33; 32]);
    let mut nodes = [
        MpcRssPartyNode::new(session_id, keys[0], prgs[0].clone(), [0x51; 32])?,
        MpcRssPartyNode::new(session_id, keys[1], prgs[1].clone(), [0x52; 32])?,
        MpcRssPartyNode::new(session_id, keys[2], prgs[2].clone(), [0x53; 32])?,
    ];

    let mut x_clear = Vec::with_capacity(m * k);
    let mut w_clear = Vec::with_capacity(k * n);
    for i in 0..(m * k) {
        x_clear.push(Fp61::from_i64((i as i64) - 40));
    }
    for i in 0..(k * n) {
        w_clear.push(Fp61::from_i64(((i as i64) * 5) - 90));
    }

    let mut z_expected = Vec::with_capacity(m * n);
    for r in 0..m {
        for c in 0..n {
            let mut acc = Fp61::ZERO;
            for t in 0..k {
                acc = acc.add(x_clear[r * k + t].mul(w_clear[t * n + c]));
            }
            z_expected.push(acc);
        }
    }

    let x_rss = deal_matrix(m, k, &x_clear, delta, &mut dealer)?;
    let w_rss = deal_matrix(k, n, &w_clear, delta, &mut dealer)?;

    let out0 = nodes[0].matmul_phase1_outbound(&x_rss[0], &w_rss[0])?;
    let out1 = nodes[1].matmul_phase1_outbound(&x_rss[1], &w_rss[1])?;
    let out2 = nodes[2].matmul_phase1_outbound(&x_rss[2], &w_rss[2])?;

    let z0 = nodes[0].matmul_phase2_complete(&out0, &out1)?;
    let z1 = nodes[1].matmul_phase2_complete(&out1, &out2)?;
    let z2 = nodes[2].matmul_phase2_complete(&out2, &out0)?;

    let z_rec = reconstruct_authenticated_matrix_3party(&mut nodes, &[z0, z1, z2])?;
    if z_rec != z_expected {
        return Err(MpcRssError::SpdzMacForgeryDetected);
    }

    let mut forged_out0 = nodes[0].matmul_phase1_outbound(&x_rss[0], &w_rss[0])?;
    let h_out1 = nodes[1].matmul_phase1_outbound(&x_rss[1], &w_rss[1])?;
    let h_out2 = nodes[2].matmul_phase1_outbound(&x_rss[2], &w_rss[2])?;
    forged_out0.z_shares[0] = forged_out0.z_shares[0].add(Fp61::ONE);

    let fz0 = nodes[0].matmul_phase2_complete(&forged_out0, &h_out1)?;
    let fz1 = nodes[1].matmul_phase2_complete(&h_out1, &h_out2)?;
    let fz2 = nodes[2].matmul_phase2_complete(&h_out2, &forged_out0)?;

    let forgery_res = execute_zk_matrix_mac_check_3party(&mut nodes, &[fz0, fz1, fz2]);
    if forgery_res != Err(MpcRssError::SpdzMacForgeryDetected) {
        return Err(MpcRssError::SessionMismatch);
    }
    if !nodes[0].is_aborted()
        || !nodes[1].is_aborted()
        || !nodes[2].is_aborted()
        || nodes[1].key_share().delta != RssShareExt2::ZERO
        || nodes[2].party() != PartyId::P2
    {
        return Err(MpcRssError::SessionAborted);
    }
    Ok(())
}

#[test]
fn fmea_p7_mpc_rss_1bit_spdz_forgery() -> Result<(), MpcRssError> {
    run_scenario()
}
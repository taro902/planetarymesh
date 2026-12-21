use pm_mpc_pcg::dual_lpn_expander::{
    PcgParams, expand_party_authenticated_triples, generate_silent_pcg_triple_bundles,
};
use pm_mpc_pcg::spdz_nparty_mac::{
    MacCheckOutcome, MacCommitment, MacOpening, OpenedAuthItem, SabCl13PcgTelemetry,
    SpdzPartyState, compute_mac_commitment, share_secret_authenticated,
};
use pm_mpc_pcg::{
    Fp61, Fp61Ext2, PCG_OUTPUT_CORRELATIONS, SAB_CL13_WORD_COUNT, SAB_CL13_WORD_OFFSET,
};

pub fn run_scenario() -> Result<(), &'static str> {
    if !PcgParams::PRODUCTION.validate_production() {
        return Err("pcg production params invalid");
    }
    let n = 8usize;
    let session_id = 0xF008_0001u64;
    let epoch = 1u32;

    let mut deltas = Vec::with_capacity(n);
    let mut i = 0usize;
    while i < n {
        deltas.push(Fp61Ext2::new(
            Fp61::from_u64_reduced(10_007 * (i as u64 + 1)),
            Fp61::from_u64_reduced(20_011 * (i as u64 + 1)),
        ));
        i += 1;
    }

    let bundles = generate_silent_pcg_triple_bundles(n, &deltas, &[0x38u8; 32], 32, 4)
        .map_err(|_| "bundle creation failed")?;
    let mut triples = Vec::with_capacity(n);
    let mut states = Vec::with_capacity(n);
    let mut p = 0usize;
    while p < n {
        triples.push(
            expand_party_authenticated_triples(&bundles[p], 32)
                .map_err(|_| "triple expand failed")?,
        );
        states.push(SpdzPartyState::new(p as u8, n as u8, deltas[p]).map_err(|_| "state init")?);
        p += 1;
    }

    let x_val = Fp61::from_raw_u64(98_765).map_err(|_| "x canon")?;
    let y_val = Fp61::from_raw_u64(54_321).map_err(|_| "y canon")?;
    let xs = share_secret_authenticated(x_val, &deltas, &[0xA1u8; 32]).map_err(|_| "share x")?;
    let ys = share_secret_authenticated(y_val, &deltas, &[0xB2u8; 32]).map_err(|_| "share y")?;

    let mut opens = Vec::with_capacity(n);
    let mut d_auths = Vec::with_capacity(n);
    let mut e_auths = Vec::with_capacity(n);
    let mut q = 0usize;
    while q < n {
        let (op, da, ea) = states[q]
            .beaver_prepare_round1(xs[q], ys[q], &triples[q][0])
            .map_err(|_| "beaver r1")?;
        opens.push(op);
        d_auths.push(da);
        e_auths.push(ea);
        q += 1;
    }

    let mut zs = Vec::with_capacity(n);
    let mut d_pub = Fp61::ZERO;
    let mut e_pub = Fp61::ZERO;
    let mut r = 0usize;
    while r < n {
        let (z, dp, ep) = states[r]
            .beaver_complete_online(&triples[r][0], &opens)
            .map_err(|_| "beaver online")?;
        zs.push(z);
        d_pub = dp;
        e_pub = ep;
        r += 1;
    }

    let mut z_rec = Fp61::ZERO;
    let mut s = 0usize;
    while s < n {
        z_rec = z_rec.add(zs[s].value);
        s += 1;
    }
    if z_rec != x_val.mul(y_val) {
        return Err("beaver product mismatch");
    }

    let forged_z = z_rec.add(Fp61::ONE);
    let mut commits = Vec::with_capacity(n);
    let mut mac_opens = Vec::with_capacity(n);
    let mut u = 0usize;
    while u < n {
        let items = [
            OpenedAuthItem {
                opened_value: d_pub,
                mac_share: d_auths[u].mac,
            },
            OpenedAuthItem {
                opened_value: e_pub,
                mac_share: e_auths[u].mac,
            },
            OpenedAuthItem {
                opened_value: forged_z,
                mac_share: zs[u].mac,
            },
        ];
        let sigma = states[u]
            .compute_batch_mac_sigma(session_id, epoch, &items)
            .map_err(|_| "sigma")?;
        let salt = [(u as u8).wrapping_mul(7); 16];
        commits.push(MacCommitment {
            party_id: u as u8,
            digest: compute_mac_commitment(session_id, epoch, u as u8, sigma, &salt),
        });
        mac_opens.push(MacOpening {
            party_id: u as u8,
            sigma,
            salt,
        });
        u += 1;
    }

    let outcome = states[7]
        .verify_commit_then_open_batch(session_id, epoch, &commits, &mac_opens)
        .map_err(|_| "mac verify")?;
    if !matches!(outcome, MacCheckOutcome::MacForgeryAbort { .. }) {
        return Err("7-colluding 1-bit forgery not caught");
    }
    if !states[7].delta_zeroized || states[7].raw_delta_for_audit() != Fp61Ext2::ZERO {
        return Err("delta not zeroized after abort");
    }

    let mut sab = vec![0i32; SAB_CL13_WORD_OFFSET + SAB_CL13_WORD_COUNT];
    let tele = states[7].to_sab_cl13_telemetry(41, PCG_OUTPUT_CORRELATIONS as u32);
    tele.write_to_sab_cl13(&mut sab).map_err(|_| "cl13 write")?;
    let back = SabCl13PcgTelemetry::read_from_sab_cl13(&sab).map_err(|_| "cl13 read")?;
    if back != tele {
        return Err("cl13 roundtrip mismatch");
    }
    Ok(())
}

#[test]
fn fmea_p8_pcg_n_minus_1_collusion_spdz() -> Result<(), &'static str> {
    run_scenario()
}
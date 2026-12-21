use pm_pq_onion::multipath_joint_fec::{
    FEC_K, FEC_N, TransportPath, decode_joint_fec_k64_n128, encode_joint_fec_k64_n128,
};
use pm_pq_onion::sphinx_3hop_onion::SabCl16PqOnionTelemetry;
use pm_pq_onion::{
    PqOnionError, SAB_CL16_MAGIC, SAB_CL16_VERSION, SAB_CL16_WORD_COUNT, SAB_CL16_WORD_OFFSET,
};

pub fn run_scenario() -> Result<(), &'static str> {
    let mut data = Vec::with_capacity(FEC_K);
    let mut i = 0usize;
    while i < FEC_K {
        let mut s = vec![0u8; 24];
        let mut b = 0usize;
        while b < 24 {
            s[b] = ((i * 53 + b * 11 + 5) & 0xFF) as u8;
            b += 1;
        }
        data.push(s);
        i += 1;
    }

    let shards = encode_joint_fec_k64_n128(&data).map_err(|_| "fec encode")?;
    if shards.len() != FEC_N {
        return Err("fec n != 128");
    }

    let mut after_30pct_burst = Vec::with_capacity(FEC_N - 39);
    let mut j = 0usize;
    while j < FEC_N {
        if !(20..59).contains(&j) {
            after_30pct_burst.push(shards[j].clone());
        }
        j += 1;
    }
    let rec_burst = decode_joint_fec_k64_n128(&after_30pct_burst).map_err(|_| "burst decode")?;
    if rec_burst != data {
        return Err("30% burst recovery mismatch");
    }

    let mut wifi_only = Vec::with_capacity(FEC_K);
    let mut k = 0usize;
    while k < FEC_N {
        if shards[k].path == TransportPath::WifiWebTransport {
            wifi_only.push(shards[k].clone());
        }
        k += 1;
    }
    let rec_wifi = decode_joint_fec_k64_n128(&wifi_only).map_err(|_| "wifi only decode")?;
    if rec_wifi != data {
        return Err("full 5g path blackout recovery mismatch");
    }

    if decode_joint_fec_k64_n128(&wifi_only[..63]) != Err(PqOnionError::InsufficientFecShards) {
        return Err("insufficient shards not rejected");
    }

    let tele = SabCl16PqOnionTelemetry {
        magic: SAB_CL16_MAGIC,
        version: SAB_CL16_VERSION,
        mlkem_handshakes_ok: 4,
        ratchet_epochs: 12,
        sphinx_hops: 3,
        sphinx_packets_peeled: 96,
        sphinx_mac_rejects: 1,
        fec_k: FEC_K as u32,
        fec_n: FEC_N as u32,
        fec_burst_recoveries: 2,
        wifi_path_rx: 64,
        cellular_5g_path_rx: 45,
    };
    let mut sab = vec![0i32; SAB_CL16_WORD_OFFSET + SAB_CL16_WORD_COUNT];
    tele.write_to_sab_cl16(&mut sab).map_err(|_| "cl16 write")?;
    let back = SabCl16PqOnionTelemetry::read_from_sab_cl16(&sab).map_err(|_| "cl16 read")?;
    if back != tele {
        return Err("cl16 roundtrip mismatch");
    }
    Ok(())
}

#[test]
fn fmea_p8_multipath_30pct_burst_loss_fec() -> Result<(), &'static str> {
    run_scenario()
}
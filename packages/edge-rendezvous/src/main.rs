#![allow(dead_code)]
mod dual_stun_ip_attestor;
mod http2_auditor_fallback_gate;
mod stateless_pow_escalator;
mod webtransport_h3_beacon;

use std::env;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pm_abi::{PacketKind, QosClass, WIRE_MAX_PACKET_BYTES, WireHeader256};
use pm_overlay_p2p::{NatBehaviorClass, NodeId256};

use crate::dual_stun_ip_attestor::{
    DualStunIpAttestor, MAX_STUN_RESPONSE_BYTES, STUN_BINDING_REQUEST, STUN_MAGIC_COOKIE,
};
use crate::http2_auditor_fallback_gate::Http2AuditorFallbackGate;
use crate::stateless_pow_escalator::StatelessPowEscalator;
use crate::webtransport_h3_beacon::{BeaconPeerRecord, WebTransportH3Beacon};

struct ServerConfig {
    stun_primary: String,
    stun_secondary: String,
    beacon_udp: String,
    fallback_tcp: String,
    target_rps: u32,
    selftest_only: bool,
}

impl ServerConfig {
    fn from_args() -> Self {
        let mut cfg = Self {
            stun_primary: String::from("0.0.0.0:3478"),
            stun_secondary: String::from("0.0.0.0:3479"),
            beacon_udp: String::from("0.0.0.0:4433"),
            fallback_tcp: String::from("0.0.0.0:8443"),
            target_rps: 500,
            selftest_only: false,
        };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--stun-primary" => {
                    if let Some(v) = args.next() {
                        cfg.stun_primary = v;
                    }
                }
                "--stun-secondary" => {
                    if let Some(v) = args.next() {
                        cfg.stun_secondary = v;
                    }
                }
                "--beacon-udp" => {
                    if let Some(v) = args.next() {
                        cfg.beacon_udp = v;
                    }
                }
                "--fallback-tcp" => {
                    if let Some(v) = args.next() {
                        cfg.fallback_tcp = v;
                    }
                }
                "--target-rps" => {
                    if let Some(v) = args.next()
                        && let Ok(parsed) = v.parse::<u32>() {
                            cfg.target_rps = parsed;
                        }
                }
                "--selftest" => {
                    cfg.selftest_only = true;
                }
                _ => {}
            }
        }
        cfg
    }
}

fn now_epoch_ms() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as u64,
        Err(_) => 0,
    }
}

fn run_selftest() -> bool {
    let mut pow = StatelessPowEscalator::new([0x5Au8; 32], 500);
    let client_ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 19));
    let client_addr = SocketAddr::new(client_ip, 50505);
    let now = 100_000u64;

    let (chal, _) = pow.issue_challenge(client_ip, now);
    let Some(nonce) = StatelessPowEscalator::solve_bounded(&chal, 500_000) else {
        return false;
    };
    if pow.verify_solution(client_ip, &chal, nonce, now + 500).is_err() {
        return false;
    }

    let mut stun = DualStunIpAttestor::new(0, [0x33u8; 16]);
    let mut stun_req = [0u8; 20];
    stun_req[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    stun_req[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    let Ok(parsed_req) = DualStunIpAttestor::parse_binding_request(&stun_req) else {
        return false;
    };
    let mut stun_resp = [0u8; MAX_STUN_RESPONSE_BYTES];
    if stun
        .build_attested_response(&parsed_req, client_addr, now / 1_000, &mut stun_resp)
        .is_err()
    {
        return false;
    }

    let mut beacon = WebTransportH3Beacon::new();
    let _ = beacon.register_peer(
        BeaconPeerRecord {
            node_id: NodeId256([0x01u8; 32]),
            ip_16: [0; 16],
            port: 4433,
            nat_class: NatBehaviorClass::OpenInternet,
            asn: 13335,
            last_seen_ms: now,
        },
        now,
    );

    let mut gate = Http2AuditorFallbackGate::new();
    let Ok(audit_hdr) = WireHeader256::try_new(
        PacketKind::VerifyAudit,
        0,
        QosClass::Critical,
        1,
        9,
        0,
        0,
        1,
        4,
        0,
        0,
    ) else {
        return false;
    };
    let Ok(hdr_bytes) = audit_hdr.encode_to_array() else {
        return false;
    };
    let mut frame = [0u8; 36];
    frame[0..32].copy_from_slice(&hdr_bytes);
    gate.evaluate_request(
        client_ip,
        b"POST /v1/audit HTTP/1.1\r\n\r\n",
        &frame,
        Some((&chal, nonce)),
        &pow,
        now + 100,
    )
    .is_ok()
}

fn spawn_stun_loop(
    bind_addr: String,
    server_slot: u8,
    key: [u8; 16],
    running: Arc<AtomicBool>,
) -> Option<thread::JoinHandle<()>> {
    let Ok(socket) = UdpSocket::bind(&bind_addr) else {
        return None;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));

    Some(thread::spawn(move || {
        let mut attestor = DualStunIpAttestor::new(server_slot, key);
        let mut recv_buf = [0u8; 512];
        let mut send_buf = [0u8; MAX_STUN_RESPONSE_BYTES];
        while running.load(Ordering::Relaxed) {
            if let Ok((len, peer)) = socket.recv_from(&mut recv_buf)
                && let Ok(req) = DualStunIpAttestor::parse_binding_request(&recv_buf[..len]) {
                    let now_secs = now_epoch_ms() / 1_000;
                    if let Ok(resp_len) =
                        attestor.build_attested_response(&req, peer, now_secs, &mut send_buf)
                    {
                        let _ = socket.send_to(&send_buf[..resp_len], peer);
                    }
                }
        }
    }))
}

fn spawn_beacon_loop(
    bind_addr: String,
    pow: Arc<Mutex<StatelessPowEscalator>>,
    beacon: Arc<Mutex<WebTransportH3Beacon>>,
    running: Arc<AtomicBool>,
) -> Option<thread::JoinHandle<()>> {
    let Ok(socket) = UdpSocket::bind(&bind_addr) else {
        return None;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));

    Some(thread::spawn(move || {
        let mut recv_buf = [0u8; WIRE_MAX_PACKET_BYTES];
        let mut send_buf = [0u8; WIRE_MAX_PACKET_BYTES];
        while running.load(Ordering::Relaxed) {
            if let Ok((len, peer)) = socket.recv_from(&mut recv_buf) {
                let now = now_epoch_ms();
                let pow_guard = match pow.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                let mut beacon_guard = match beacon.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                if let Ok(reply_len) = beacon_guard.handle_beacon_datagram(
                    &recv_buf[..len],
                    peer,
                    &pow_guard,
                    now,
                    &mut send_buf,
                ) {
                    let _ = socket.send_to(&send_buf[..reply_len], peer);
                }
            }
        }
    }))
}

fn run_fallback_tcp_loop(
    bind_addr: &str,
    pow: Arc<Mutex<StatelessPowEscalator>>,
    running: Arc<AtomicBool>,
) -> bool {
    let Ok(listener) = TcpListener::bind(bind_addr) else {
        return false;
    };
    let _ = listener.set_nonblocking(true);
    let mut gate = Http2AuditorFallbackGate::new();

    while running.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((mut stream, peer)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buf = [0u8; 4_096];
                if let Ok(n) = stream.read(&mut buf) {
                    let now = now_epoch_ms();
                    let pow_guard = match pow.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    match gate.evaluate_request(peer.ip(), &buf[..n], &[], None, &pow_guard, now) {
                        Ok(dec) if dec.is_http2_preface => {
                            let settings = Http2AuditorFallbackGate::build_http2_server_settings_frame();
                            let _ = stream.write_all(&settings);
                        }
                        Ok(_) => {
                            let _ = stream.write_all(
                                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                            );
                        }
                        Err(_) => {
                            let _ = stream.write_all(
                                b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    }
                }
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
    true
}

fn main() -> ExitCode {
    let cfg = ServerConfig::from_args();
    if cfg.selftest_only {
        return if run_selftest() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    let running = Arc::new(AtomicBool::new(true));
    let pow = Arc::new(Mutex::new(StatelessPowEscalator::new(
        [0x50u8; 32],
        cfg.target_rps,
    )));
    let beacon = Arc::new(Mutex::new(WebTransportH3Beacon::new()));

    let h_stun0 = spawn_stun_loop(cfg.stun_primary, 0, [0x11u8; 16], Arc::clone(&running));
    let h_stun1 = spawn_stun_loop(cfg.stun_secondary, 1, [0x22u8; 16], Arc::clone(&running));
    let h_beacon = spawn_beacon_loop(
        cfg.beacon_udp,
        Arc::clone(&pow),
        Arc::clone(&beacon),
        Arc::clone(&running),
    );

    if h_stun0.is_none() || h_stun1.is_none() || h_beacon.is_none() {
        running.store(false, Ordering::Relaxed);
        return ExitCode::FAILURE;
    }

    let ok = run_fallback_tcp_loop(&cfg.fallback_tcp, pow, Arc::clone(&running));
    running.store(false, Ordering::Relaxed);

    if let Some(h) = h_stun0 {
        let _ = h.join();
    }
    if let Some(h) = h_stun1 {
        let _ = h.join();
    }
    if let Some(h) = h_beacon {
        let _ = h.join();
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
use std::hint::black_box;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Instant;

use pm_abi::{CachePadded128, SabControlPage};
use pm_telemetry_lockfree::{TripleBufferConsumer, TripleBufferProducer};

const OPS: u32 = 2_000_000;

#[repr(C)]
struct PackedAdjacent {
    a: AtomicU32,
    b: AtomicU32,
}

#[repr(C)]
struct Isolated128B {
    a: CachePadded128<AtomicU32>,
    b: CachePadded128<AtomicU32>,
}

fn bench_packed_adjacent() -> u128 {
    let pair = Arc::new(PackedAdjacent {
        a: AtomicU32::new(0),
        b: AtomicU32::new(0),
    });
    let p1 = Arc::clone(&pair);
    let p2 = Arc::clone(&pair);
    let start = Instant::now();
    let t1 = thread::spawn(move || {
        for _ in 0..OPS {
            p1.a.fetch_add(1, Ordering::Relaxed);
        }
    });
    let t2 = thread::spawn(move || {
        for _ in 0..OPS {
            p2.b.fetch_add(1, Ordering::Relaxed);
        }
    });
    let _ = t1.join();
    let _ = t2.join();
    let elapsed = start.elapsed().as_micros().max(1);
    let _ = black_box(pair.a.load(Ordering::Relaxed) ^ pair.b.load(Ordering::Relaxed));
    elapsed
}

fn bench_isolated_128b() -> u128 {
    let pair = Arc::new(Isolated128B {
        a: CachePadded128::new(AtomicU32::new(0)),
        b: CachePadded128::new(AtomicU32::new(0)),
    });
    let p1 = Arc::clone(&pair);
    let p2 = Arc::clone(&pair);
    let start = Instant::now();
    let t1 = thread::spawn(move || {
        for _ in 0..OPS {
            p1.a.fetch_add(1, Ordering::Relaxed);
        }
    });
    let t2 = thread::spawn(move || {
        for _ in 0..OPS {
            p2.b.fetch_add(1, Ordering::Relaxed);
        }
    });
    let _ = t1.join();
    let _ = t2.join();
    let elapsed = start.elapsed().as_micros().max(1);
    let _ = black_box(pair.a.load(Ordering::Relaxed) ^ pair.b.load(Ordering::Relaxed));
    elapsed
}

fn bench_waitfree_triple_buffer() -> (u128, u64) {
    let ctrl = Arc::new(SabControlPage::new_initialized());
    let c1 = Arc::clone(&ctrl);
    let c2 = Arc::clone(&ctrl);
    let start = Instant::now();

    let prod_t = thread::spawn(move || {
        let mut prod = TripleBufferProducer::from_control_page(&c1);
        for _ in 0..250_000 {
            let _ = prod.publish_write_plane();
        }
        prod.published_epochs()
    });
    let cons_t = thread::spawn(move || {
        let mut cons = TripleBufferConsumer::from_control_page(&c2);
        for _ in 0..250_000 {
            let _ = cons.acquire_latest_plane();
        }
        cons.swaps_completed()
    });

    let published = prod_t.join().unwrap_or_default();
    let _ = cons_t.join();
    (start.elapsed().as_micros().max(1), published)
}

fn main() -> ExitCode {
    let packed_us = bench_packed_adjacent();
    let isolated_us = bench_isolated_128b();
    let (tb_us, published) = bench_waitfree_triple_buffer();
    if published != 250_000 {
        return ExitCode::FAILURE;
    }
    let speedup = (packed_us as f64) / (isolated_us as f64);
    println!(
        "sab_128b_false_sharing_apple_x86: packed_us={packed_us} isolated_128b_us={isolated_us} speedup={speedup:.2}x triple_buf_250k_us={tb_us}"
    );
    ExitCode::SUCCESS
}
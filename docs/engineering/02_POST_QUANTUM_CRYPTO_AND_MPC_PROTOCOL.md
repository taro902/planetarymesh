# Post-Quantum Cryptography, MPC, Signatures, and Mixnet Protocols

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: Freestanding kernels under `crypto-zig/` total `27` `.zig` files plus `4` `.ll` Fiat-Crypto LLVM IR files (`31` files under `crypto-zig/`, alongside package manifest `crypto-zig/build.zig.zon` and root `build.zig`, totaling `28` `.zig` files repo-wide). Formal cryptographic proofs (Coq, Lean 4, ProVerif, Verus, Kani, and EasyCrypt `DualLpnPcgAndDpfInd.ec`) are `Machine-Checked` when run under `PM_STRICT_PROVERS=1`; `scripts/verify_llvm_ct_secret_taint.py` and `scripts/verify_aeneas_refinement_manifest.py` are `Structural Audit` checks; soundness errors and Prange ISD work factors are `Analytic Bound`; and bare-metal Dudect 1M runs (`bench/dudect_baremetal_1m.c`) are `Hardware-Pending`.

## Mersenne 61 Arithmetic and Three-Party RSS MPC

1. Field parameters: `P61 = 2^61 - 1 = 2,305,843,009,213,693,951` and quadratic extension `Fp61Ext2 = Fp61[i] / (i^2 + 1)`.
2. Three-party Replicated Secret Sharing (`crates/pm-mpc-rss`): provides honest-majority secret sharing with Karatsuba multiplication over `Fp61Ext2`, SPDZ MAC verification, and canonical reduction formalized in `verus_mpc_rss_fp61_mul.rs` and `kani_mpc_rss_invariants.rs`.
3. Audit soundness precision (`Analytic Bound`, locked F08): two-sided bilinear Freivalds soundness error is `-101.9972` bits (`2^-101.9972`), and LogUp activation lookup soundness error is `-100.4262` bits (`2^-100.4262`).

## Dishonest-Majority N-Party MPC via Dual-LPN PCG

Implemented in `crates/pm-mpc-pcg` and modeled in `specs/coq/DualLpnPcgTriples.v`, `specs/proverif/dishonest_majority_n_minus_1_secrecy.pv`, `crates/pm-mpc-pcg/proofs/kani_pcg_ggm_bounds.rs`, and EasyCrypt game-hopping specification `specs/easycrypt/DualLpnPcgAndDpfInd.ec`.

1. Parameters: `n in [3, 16]` browsers tolerating up to `t = n - 1` malicious colluders, `192` regular Dual-LPN blocks, block size `B_blk = 16,384 = 2^14` (GGM depth `14`), noise length `L_e = 3,145,728`, output correlations `N_out = 1,572,864`, Expand-Accumulate row weight `8`, and Prange ISD security `>= 192` bits.
2. Seed streaming: `192` punctured BLAKE3-128 GGM keys x `234` bytes = `44,928` bytes, transported in `41` wire chunks (`kind = 14, subkind = 0x04`) and expanded locally to `37,748,736` bytes (`36.00` MiB, `840.21x` expansion).
3. Active authentication: Commit-then-Open batch SPDZ MAC verification over `Fp61Ext2` (`<= 1 / P61^2 < 2^-121` single check, `<= 2 / P61^2 < 2^-120` batch check) with identifiable abort and immediate `Delta` zeroization.

## Function Secret Sharing, Dealerless Silent OT, and 1-RTT Splines

Implemented in `crates/pm-mpc-fss` and formalized in `specs/coq/FssDcfSplineCorrectness.v`, `specs/proverif/dealerless_silent_ot_uc_secrecy.pv`, `crates/pm-mpc-fss/proofs/verus_dcf_interval_sum.rs`, and `crates/pm-mpc-fss/proofs/kani_fss_dcf_bounds.rs`.

1. Distributed Comparison Functions (`dcf_comparison_tree.rs`): binary prefix tree of depth `DCF_DEPTH = 14` (`DCF_DOMAIN_SIZE = 16,384`) outputting additive `Fp61` shares that reconstruct identically to the target interval indicator without leaking comparison operands.
2. Dealerless Silent OT (`dealerless_silent_ot.rs`): removes any trusted offline dealer assumption via silent correlation expansion framed on `kind = 14, subkind = 0x08` with a `48`-byte subheader strictly under `1,120` bytes per payload.
3. Nonlinear 1-RTT splines (`nonlinear_spline_1rtt.rs`): evaluates SiLU, RSQRT, EXP, and Top-K intervals in `1` online round-trip time with SPDZ MAC checking over `Fp61`.

## Post-Quantum Key Exchange, Signatures, and Sphinx Onion Routing

1. Hybrid key exchange (`crypto-zig/src/kem/ml_kem_768_fips203.zig` and `crates/pm-pq-onion`): NIST FIPS 203 ML-KEM-768 (`q = 3329`, `n = 256`, `k = 3`, `zeta = 17`, Barrett `v = 20159`, Montgomery `q_inv = -3327`, division-free compression multiplier `10321340`) paired with constant-time X25519 in a single `1,112`-byte datagram (`24`-byte subheader + `1,088`-byte ciphertext).
2. 3-hop Sphinx onion routing (`crates/pm-pq-onion`): encapsulates up to `40` authenticated MPC shares inside a `128`-byte fixed Sphinx header (`1,112` bytes total) with forward-secure BLAKE3 ratcheting.
3. Post-quantum consensus signatures (`crates/pm-pq-sig-mixnet/src/pq_consensus_sig.rs`):
   - ML-DSA-65 (FIPS 204): `q = 8,380,417`, `zeta = 1,753`, `qinv_mod_2_32 = 58,728,449`, public key `1,952` bytes, secret key `4,032` bytes, signature `3,309` bytes.
   - SLH-DSA-128s (FIPS 205): stateless hash-based fallback with `n = 16`, `h = 63`, `d = 7`, `hp = 9`, `a = 12`, `k = 14`.
   - Dual-PQ quorum commits require valid domain-separated signatures from distinct validators with duplicate vote rejection.
4. Loopix Poisson Mixnet (`crates/pm-pq-sig-mixnet/src/loopix_poisson_mix.rs`): emits fixed-size `1,088`-byte wire frames (`32` wire header + `32` cell header + `1,024` body, cell tag `0x20`) containing real traffic, drop chaff, and loop chaff delayed using integer Q24 negative-logarithm exponential sampling (`Q24_ONE = 2^24`, `LN2_Q24 = 11,629,080`), with trickle-attack detection when return loops stall.

## ZK-RLN Nullifiers, PQ-Kademlia DHT, and Federated LoRA PIR

1. ZK-RLN Slashing (`crates/pm-rln-dht/src/zk_rln_nullifier.rs`): associates every peer identity commitment and epoch with a deterministic polynomial share over `Fp61`. Submitting two distinct signals in the same epoch enables exact secret recovery via Lagrange interpolation and automatic DHT banlist quarantine; identical replays are ignored without false slashing.
2. PQ-Kademlia Routing (`crates/pm-rln-dht/src/pq_kademlia_table.rs`): `256`-bit (`32`-byte) ML-DSA-bound node identifiers, bucket size `K = 20`, parallel lookup factor `alpha = 3`, removing central rendezvous single points of failure once bootstrapped.
3. Federated LoRA MPC Adapter and OPFS DPF-PIR RAG (`crates/pm-lora-pir-rag`): enforces rank-16 (`LORA_RANK = 16`) low-rank updates against an immutable frozen base-model digest, clips Byzantine outlier updates using Q8.24 L2 norm caps (`Q824_ONE = 2^24`), and serves private vector retrieval over up to `PIR_MAX_SHARDS = 64` shards (`PIR_VECTOR_DIM = 16`) via two-party DPF queries scanning every shard so storage servers remain blind to the queried index.

## Constant-Time Verification and LLVM Taint Analysis

1. Fiat-Crypto LLVM IR modules (`crypto-zig/src/fiat_generated/`): `fiat_curve25519.ll`, `fiat_gf256.ll`, `fiat_mersenne61.ll`, and `fiat_mersenne61_ext2.ll`.
2. Automated SSA taint verification (`scripts/verify_llvm_ct_secret_taint.py`, `Structural Audit`): scans all `4` `.ll` files (`10` functions) and `23` constant-time `.zig` files under `crypto-zig/src/{constant_time.zig,fields/{gf256_simd128,mersenne61,mersenne61_ext2}.zig,{aead,hash,kem,kex,mac,pow,prng,sign,vrf}/*.zig}` for zero tainted `br i1`, zero tainted `switch`, zero `sdiv`/`udiv`/`srem`/`urem`, zero tainted `getelementptr` index operands, and zero variable-time Zig division builtins (`@divTrunc`, `@divFloor`, `@divExact`, `@rem`, `@mod`) outside test blocks. Verified `violations_count = 0` on the scanned constant-time surface.
3. Transparent audit note on non-scanned auxiliary field modules: `crypto-zig/src/fields/dyadic_phi_rotate61.zig:29` and `crypto-zig/src/fields/garner_mrc_signed.zig:65` (outside the constant-time key-handling scan list) use `@mod`; those modules operate on public/numeric CRT values and are recorded explicitly rather than obscured.
4. Bare-metal statistical timing check: `bench/dudect_baremetal_1m.c` (`DUDECT_TOTAL_SAMPLES = 1,000,000`, Welch `|t| < 4.5`) compiles cleanly under `-O2 -std=c11 -Wall -Wextra -Werror` and remains `Hardware-Pending` for physical hardware execution.

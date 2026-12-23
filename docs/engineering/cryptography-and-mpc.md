# Cryptography, MPC Protocols, Post-Quantum PCD, and Onion Transport

## Cryptographic Security Architecture

PlanetaryMesh combines `122`-bit finite-field active MPC security, `100`-bit-plus post-quantum Proof-Carrying Data, NIST FIPS 203 ML-KEM-768 hybrid key establishment, FIPS 204 ML-DSA-65 and FIPS 205 SLH-DSA-128s signatures, 3-hop Sphinx onion unlinkability, fixed-frame Loopix Poisson mixnet scheduling, ZK-RLN double-signaling slashing, and constant-time execution checked via Fiat-Crypto LLVM IR and SSA taint analysis.

Author: Anonymous Author (Independent Systems Contributor).

Verification categories: formal proofs in Coq, Lean 4, ProVerif, Verus, Kani, and EasyCrypt are `Machine-Checked` under `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh`; `scripts/verify_llvm_ct_secret_taint.py` is a `Structural Audit`; finite-field error rates and Prange ISD work factors are `Analytic Bound`; and bare-metal Dudect 1M timing measurements (`bench/dudect_baremetal_1m.c`) are `Hardware-Pending`.

## Mersenne 61 Arithmetic and Three-Party RSS MPC

1. Base field and quadratic extension: `P61 = 2^61 - 1 = 2,305,843,009,213,693,951` and `Fp61Ext2 = Fp61[i] / (i^2 + 1)` provide native 64-bit arithmetic with `122`-bit active authentication security.
2. Executable verification: `crates/pm-mpc-rss/proofs/verus_mpc_rss_fp61_mul.rs` proves exact Mersenne-61 folding bounds (`P <= (2^61 - 2)^2`, `p_hi <= 2^61 - 4`, `s0 <= 2^62 - 5`, `s1 <= P61`, `canon(s1) == (a * b) mod P61`), Karatsuba `Fp61Ext2` multiplication, commutativity, and SPDZ forgery detection; `crates/pm-mpc-rss/proofs/kani_mpc_rss_invariants.rs` checks linear, signed canonical, zero-sharing, replication tamper, and wire codec bounds.
3. Locked F08 soundness precision (`Analytic Bound`): Freivalds matrix audit soundness error equals `-101.9972` bits (`2^-101.9972`); LogUp activation lookup soundness error equals `-100.4262` bits (`2^-100.4262`), both strictly stronger than `-100.0` bits.

## Dishonest-Majority N-Party MPC via Dual-LPN PCG and FSS

1. Dual-LPN PCG-MPC (`crates/pm-mpc-pcg`), modeled in `specs/coq/DualLpnPcgTriples.v`, `specs/proverif/dishonest_majority_n_minus_1_secrecy.pv`, `crates/pm-mpc-pcg/proofs/kani_pcg_ggm_bounds.rs`, and `specs/easycrypt/DualLpnPcgAndDpfInd.ec`:
   - Locked parameters over `Fp61`: compression factor `c = 2.0`, `t = 192` regular blocks, block size `B_blk = 16,384 = 2^14` (GGM depth `d = 14`), noise length `L_e = 3,145,728`, output correlations `N_out = 1,572,864`, Expand-Accumulate row weight `d_ea = 8`, and Prange ISD security `>= 192` bits.
   - Seed streaming: `192` punctured BLAKE3-128 GGM keys of `234` bytes each (`14 * 16 + 10`) total `44,928` bytes, streaming in `41` wire chunks (`kind = 14, sub_kind = 0x04, <= 1,120` B) and expanding silently offline to `37,748,736` bytes (`36.00` MiB, `840.21x` compression).
   - Active SPDZ security: supports `n in [3, 16]` tolerating `t = n - 1` colluding malicious browsers with 1-RTT online Beaver multiplication, Commit-then-Open batch MAC verification over `Fp61Ext2` (`<= 1/P61^2 < 2^-121` single check, `<= 2/P61^2 < 2^-120` ZK batch), identifiable abort, and immediate `Delta` zeroization.
2. Function Secret Sharing and dealerless silent OT (`crates/pm-mpc-fss`): depth-`14` Distributed Comparison Functions (domain `16,384`), silent OT without trusted offline dealers (`kind = 14, sub_kind = 0x08`), and 1-RTT nonlinear splines (SiLU, RSQRT, EXP, Top-K) formalized in `specs/coq/FssDcfSplineCorrectness.v`, `specs/proverif/dealerless_silent_ot_uc_secrecy.pv`, `crates/pm-mpc-fss/proofs/verus_dcf_interval_sum.rs`, and `crates/pm-mpc-fss/proofs/kani_fss_dcf_bounds.rs`.

## HyperNova 4-Ary CCS, WHIR, and 16-Ary LatticeFold+ PCD

1. 4-ary HyperNova CCS (`crates/pm-pcd-hypernova`), formalized in `specs/lean4/PlanetaryMesh/Verify/WhirRateShrinkingSoundness.lean` and `crates/pm-pcd-hypernova/proofs/kani_pcd_wire_and_ccs.rs`: folds MoE routing, DAG-BFT quorum, OPFS PoSt, and parent epoch simultaneously (`K_ARY = 4`, `NU_PCD = 10`, `N = 1024`, `DEG_CCS = 3`, soundness error `44 / P61^2 = 2^-116.54`).
2. 3-round WHIR 4-to-1 geometric rate-shrinking with 20-bit single-block BLAKE3 PoW grinding:
   - Round 0: `rho0 = 1/16`, `D0 = 16,384` (`4,096` cosets, `h = 12`), `q0 = 40` (`2^20 * 4^40 = 2^100`).
   - Round 1: `rho1 = 1/32`, `D1 = 8,192` (`2,048` cosets, `h = 11`), `q1 = 32` (`2^20 * 32^16 = 2^100`).
   - Round 2: `rho2 = 1/64`, `D2 = 4,096` (`1,024` cosets, `h = 10`), `q2 = 28` (`2^20 * 64^14 = 2^104`).
   - Final polynomial: degree `< 16` (`16` coefficients over `Fp61Ext2`).
   - Deduplicated BLAKE3 Merkle multi-proofs with 3-sibling coset compression cap `N = 1024` proofs at `<= 26,000` bytes (`~23,515` B average) and `N = 256` proofs at `<= 19,500` bytes.
3. 16-ary LatticeFold+ PCD (`crates/pm-lattice-pcd`): folds `16` instances per step over `q = 3,329, n = 256` with `4 x 8` Ajtai module commitments and centered infinity-norm bound `<= 1,664` (`specs/coq/AjtaiModuleHomomorphism.v`, `specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean`).

## Post-Quantum Transport, Signatures, Privacy, and Constant-Time Gates

1. Freestanding Zig `0.15.2` ML-KEM-768 (`crypto-zig/src/kem/ml_kem_768_fips203.zig`): implements `q = 3329`, `n = 256`, `k = 3`, `zeta = 17`, Barrett `v = 20159`, Montgomery `q_inv = -3327`, freestanding Keccak-f[1600], CBD `eta = 2`, division-free constant-time compression (`ek = 1,184` B, `dk = 2,400` B, `ct = 1,088` B, `ss = 32` B), implicit rejection, and C-ABI exports `pm_mlkem768_keygen`, `pm_mlkem768_encaps`, and `pm_mlkem768_decaps` (proved in `specs/coq/MlKem768NttCorrectness.v`).
2. Hybrid PQ ratchet and 3-hop Sphinx onion (`crates/pm-pq-onion`): combines ML-KEM-768 and X25519 in one `1,112`-byte datagram (`<= 1,120` B) with BLAKE3 forward-secure ratcheting, wrapping up to `40` MPC shares inside a `128`-byte 3-hop Sphinx header (`1,112` B total; `specs/proverif/hybrid_mlkem768_onion_unlinkability.pv`).
3. Consensus signatures, Loopix mixnet, ZK-RLN, and private RAG: `pm-pq-sig-mixnet` pairs ML-DSA-65 (`q = 8,380,417`) and SLH-DSA-128s (`n = 16, h = 63, d = 7`) with fixed `1,088`-byte Loopix Poisson frames; `pm-rln-dht` enforces epoch double-signaling secret recovery and `256`-bit PQ-Kademlia routing; `pm-lora-pir-rag` enforces rank-16 LoRA Byzantine clipping and two-party OPFS DPF-PIR retrieval.
4. Constant-time assurance (`27` `.zig` + `4` `.ll` = `31` files under `crypto-zig/`, `28` `.zig` repo-wide including root `build.zig`): `scripts/verify_llvm_ct_secret_taint.py` (`Structural Audit`) verifies all `4` Fiat-Crypto LLVM IR `.ll` files (`10` functions) and `23` CT `.zig` files with `0` taint or variable-time division violations (public-CRT modules `dyadic_phi_rotate61.zig:29` and `garner_mrc_signed.zig:65` are outside the CT key-handling scan list and use `@mod`). Bare-metal Dudect (`bench/dudect_baremetal_1m.c`, `N = 10^6`, `|t| < 4.5`) is `Hardware-Pending`.
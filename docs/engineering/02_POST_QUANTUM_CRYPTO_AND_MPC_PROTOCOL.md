# Post-Quantum Cryptography, MPC, Signatures, and Mixnet Protocols

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: Freestanding kernels under `crypto-zig/src/` total `27` `.zig` source files plus `4` `.ll` Fiat-Crypto LLVM IR files (`28` `.zig` under `crypto-zig/` including `crypto-zig/build.zig`, `29` `.zig` files repo-wide including root `build.zig`). All `42/42` Zig `0.15.2` tests, `3x` Dudect `< 4.500`, `zig_live_pass`, and `4/4` Fiat `.ll` files pass live verification. Formal cryptographic proofs across Coq (`16/16`, including `DpfDcfAndDualLpnAlgebra.v`), Lean 4 (`33/33`), ProVerif (`16/16`, including `pq_epoch_ratchet_pcs.pv`), Verus (`23/23`, `496` verified items), and Kani (`23/23` files, `104/104` harnesses) are `Machine-Checked`; EasyCrypt spec `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`) is `Structural Audit` only pending an opam EasyCrypt solver host; `scripts/verify_llvm_ct_secret_taint.py` and `scripts/verify_aeneas_refinement_manifest.py` are `Structural Audit` checks; soundness errors and Prange ISD work factors are `Analytic Bound`; and bare-metal Dudect 1M runs on an isolated physical CPU core (`bench/dudect_baremetal_1m.c`, verified under Clang `-O2` and GCC UBSan with `0` UB traps) are `Hardware-Pending`.

## Mersenne 61 Arithmetic and Three-Party RSS MPC

1. Field parameters: `P61 = 2^61 - 1 = 2,305,843,009,213,693,951` and quadratic extension `Fp61Ext2 = Fp61[i] / (i^2 + 1)`.
2. Three-party Replicated Secret Sharing (`crates/pm-mpc-rss`): provides honest-majority secret sharing with Karatsuba multiplication over `Fp61Ext2`, SPDZ MAC verification, and canonical reduction formalized in `verus_mpc_rss_fp61_mul.rs` and `kani_mpc_rss_invariants.rs`.
3. Audit soundness precision (`Analytic Bound`, locked F08): two-sided bilinear Freivalds soundness error is `-101.9972` bits (`2^-101.9972`), and LogUp activation lookup soundness error is `-100.4262` bits (`2^-100.4262`).

## Dishonest-Majority N-Party MPC via Dual-LPN PCG

Implemented in `crates/pm-mpc-pcg` and modeled in `specs/coq/DualLpnPcgTriples.v`, `specs/coq/DpfDcfAndDualLpnAlgebra.v`, `specs/proverif/dishonest_majority_n_minus_1_secrecy.pv`, `crates/pm-mpc-pcg/proofs/kani_pcg_ggm_bounds.rs`, and EasyCrypt game-hopping specification `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (structural audit only pending opam EasyCrypt solver host).

1. Parameters: `n in [3, 16]` browsers tolerating up to `t = n - 1` malicious colluders, `192` regular Dual-LPN blocks, block size `B_blk = 16,384 = 2^14` (GGM depth `14`), noise length `L_e = 3,145,728`, output correlations `N_out = 1,572,864`, Expand-Accumulate row weight `8`, and Prange ISD security `>= 192` bits.
2. Seed streaming: `192` punctured BLAKE3-128 GGM keys x `234` bytes = `44,928` bytes, transported in `41` wire chunks (`kind = 14, subkind = 0x04`) and expanded locally to `37,748,736` bytes (`36.00` MiB, `840.21x` expansion).
3. Active authentication: Commit-then-Open batch SPDZ MAC verification over `Fp61Ext2` (`<= 1 / P61^2 < 2^-121` single check, `<= 2 / P61^2 < 2^-120` batch check) with identifiable abort and immediate `Delta` zeroization.

## Function Secret Sharing, Dealerless Silent OT, and 1-RTT Splines

Implemented in `crates/pm-mpc-fss` and formalized in `specs/coq/FssDcfSplineCorrectness.v`, `specs/coq/DpfDcfAndDualLpnAlgebra.v` (DPF/DCF XOR shares and Dual-LPN linearity), `specs/proverif/dealerless_silent_ot_uc_secrecy.pv`, `crates/pm-mpc-fss/proofs/verus_dcf_interval_sum.rs`, and `crates/pm-mpc-fss/proofs/kani_fss_dcf_bounds.rs`.

1. Distributed Comparison Functions (`dcf_comparison_tree.rs`): binary prefix tree of depth `DCF_DEPTH = 14` (`DCF_DOMAIN_SIZE = 16,384`) outputting additive `Fp61` shares that reconstruct identically to the target interval indicator without leaking comparison operands.
2. Dealerless Silent OT (`dealerless_silent_ot.rs`): removes any trusted offline dealer assumption via silent correlation expansion framed on `kind = 14, subkind = 0x08` with a `48`-byte subheader strictly under `1,120` bytes per payload.
3. Nonlinear 1-RTT splines (`nonlinear_spline_1rtt.rs`): evaluates SiLU, RSQRT, EXP, and Top-K intervals in `1` online round-trip time with SPDZ MAC checking over `Fp61`.

## Post-Quantum Key Exchange, Epoch Ratchet, Signatures, and Sphinx Routing

1. Hybrid key exchange (`crypto-zig/src/kem/ml_kem_768_fips203.zig` and `crates/pm-pq-onion`): NIST FIPS 203 ML-KEM-768 (`q = 3329`, `n = 256`, `k = 3`, `zeta = 17`, Barrett `v = 20159`, Montgomery `q_inv = -3327`, division-free compression multiplier `10321340`) paired with constant-time X25519 in a single `1,112`-byte datagram (`24`-byte subheader + `1,088`-byte ciphertext).
2. Constant-time Dual-PRF ML-KEM-768 epoch ratchet (`crypto-zig/src/kem/pq_epoch_ratchet.zig`, mirrored in `crates/pm-pq-onion`, proved symbolically in `specs/proverif/pq_epoch_ratchet_pcs.pv`):
   - Payload layout: `1,120` bytes (`8` B epoch + `16` B nonce + `1,088` B ML-KEM-768 ciphertext + `8` B header-binding tag), framing to `32 + 1,120 = 1,152` bytes strictly below the `1,280`-byte IPv6 minimum MTU.
   - Domain-separated Keccak-f[1600] transcript, KDF, and tag labels (`PM-PQRATCHET-TR-v1.2`, `PM-PQRATCHET-KDF-v1.2`, `PM-PQRATCHET-TAG-v1.2`).
   - Constant-time barriers: `asm volatile` value barriers (`valueBarrierU8`, `valueBarrierU16`, `valueBarrierI16`, `valueBarrierU32`) in `crypto-zig/src/constant_time.zig`, implicit rejection on malformed ciphertexts, volatile `defer` secret zeroization, monotonic epoch enforcement, and bounded 1-epoch reorder rejection.
3. 3-hop Sphinx onion routing (`crates/pm-pq-onion`): encapsulates up to `40` authenticated MPC shares inside a `128`-byte fixed Sphinx header (`1,112` bytes total) with forward-secure BLAKE3 ratcheting.
4. Post-quantum consensus signatures (`crates/pm-pq-sig-mixnet/src/pq_consensus_sig.rs`):
   - ML-DSA-65 (FIPS 204): `q = 8,380,417`, `zeta = 1,753`, `qinv_mod_2_32 = 58,728,449`, public key `1,952` bytes, secret key `4,032` bytes, signature `3,309` bytes.
   - SLH-DSA-128s (FIPS 205): stateless hash-based fallback with `n = 16`, `h = 63`, `d = 7`, `hp = 9`, `a = 12`, `k = 14`.
   - Dual-PQ quorum commits require valid domain-separated signatures from distinct validators with duplicate vote rejection.
5. Loopix Poisson Mixnet (`crates/pm-pq-sig-mixnet/src/loopix_poisson_mix.rs`): emits fixed-size `1,088`-byte wire frames (`32` wire header + `32` cell header + `1,024` body, cell tag `0x20`) containing real traffic, drop chaff, and loop chaff delayed using integer Q24 negative-logarithm exponential sampling (`Q24_ONE = 2^24`, `LN2_Q24 = 11,629,080`), with trickle-attack detection when return loops stall.

## ZK-RLN Slashing Receipts, PQ-Kademlia DHT, and Federated LoRA PIR

1. ZK-RLN Slashing (`crates/pm-rln-dht/src/zk_rln_nullifier.rs`, `crates/pm-rln-dht/src/lib.rs`, and `crates/pm-consensus-dag/src/lib.rs`): associates every peer identity commitment and epoch with a deterministic polynomial share over `Fp61`. Submitting two distinct signals in the same epoch triggers branchless Fermat addition-chain `fp61_inv_ct` Shamir secret extraction of `a0`, producing an exact `128`-byte `SlashingReceipt` (`PMSL` big-endian magic `0x504D_534C`, version flags `0x0001_0000`, FNV-1a 64-bit integrity digest) that `pm-consensus-dag` verifies before applying peer quarantine; identical replays are ignored without false slashing.
2. PQ-Kademlia Routing (`crates/pm-rln-dht/src/pq_kademlia_table.rs`): `256`-bit (`32`-byte) ML-DSA-bound node identifiers, bucket size `K = 20`, parallel lookup factor `alpha = 3`, removing central rendezvous single points of failure once bootstrapped.
3. Federated LoRA MPC Adapter and OPFS DPF-PIR RAG (`crates/pm-lora-pir-rag`): enforces rank-16 (`LORA_RANK = 16`) low-rank updates against an immutable frozen base-model digest, clips Byzantine outlier updates using Q8.24 L2 norm caps (`Q824_ONE = 2^24`), and serves private vector retrieval over up to `PIR_MAX_SHARDS = 64` shards (`PIR_VECTOR_DIM = 16`) via two-party DPF queries scanning every shard so storage servers remain blind to the queried index.

## Constant-Time Verification and LLVM Taint Analysis

1. Fiat-Crypto LLVM IR modules (`crypto-zig/src/fiat_generated/`): `fiat_curve25519.ll`, `fiat_gf256.ll`, `fiat_mersenne61.ll`, and `fiat_mersenne61_ext2.ll` (`4/4` files, `10` functions).
2. Automated SSA taint verification (`scripts/verify_llvm_ct_secret_taint.py`, `Structural Audit`): scans all `27` `.zig` source files under `crypto-zig/src/` (including `pq_epoch_ratchet.zig` and `constant_time.zig`) plus all `4` `.ll` files (`10` functions) for zero tainted `br i1`, zero tainted `switch`, zero `sdiv`/`udiv`/`srem`/`urem`, zero tainted `getelementptr` index operands, and zero variable-time Zig division builtins (`@divTrunc`, `@divFloor`, `@divExact`, `@rem`, `@mod`) on secret values. Verified `violations_count = 0` with `39` audited public-allowlist hits.
3. Public-CRT `@mod` allowlist note: `crypto-zig/src/fields/dyadic_phi_rotate61.zig:29` and `crypto-zig/src/fields/garner_mrc_signed.zig:65` invoke `@mod` strictly on publicly known compile-time CRT moduli or shift indices rather than secret key material or witness values.
4. Live Zig and C11 statistical timing checks: `42/42` Zig `0.15.2` tests pass with `3x` Dudect `< 4.500` (`zig_live_pass` in `scripts/verify_differential_oracle.py`). Bare-metal harness `bench/dudect_baremetal_1m.c` (`DUDECT_TOTAL_SAMPLES = 1,000,000`, Welch `|t| < 4.5`) passes cleanly under Clang `-O2` and GCC UBSan (`0` UB traps); execution on an isolated physical bare-metal CPU core remains `Hardware-Pending`.

# Frozen Binary SAB ABI and Wire Framing Specification

## SharedArrayBuffer Frozen Memory Map

PlanetaryMesh locks a deterministic, zero-copy SharedArrayBuffer (SAB) layout of exactly `5,115,904` bytes (`1,249` pages of `4,096` bytes = `1,278,976` `i32` words). Every telemetry cache line is strictly aligned to `128` bytes (`32` `i32` words) to guarantee zero false sharing between main-thread readers and WebWorker compute producers. Alignment, contiguity, pairwise disjointness, and magic injectivity are formalized in `crates/pm-abi/proofs/verus_sab_cl13_cl16_extension.rs`, `crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs`, and `specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean`.

Author: Anonymous Author (Independent Systems Contributor).

1. Baseline and Core Telemetry Cache Lines (`CL0..CL12`):
   - `CL0..CL4`: bytes `0..639`, `i32[0..159]`, magic `0x504D5342`.
   - `CL5..CL8`: bytes `640..1,151`, `i32[160..287]`, magic `0x504D4532`, feature mask `FEAT_ALL_EXT_CL5_CL8` (`crates/pm-abi/src/sab_ext_cl5_cl8.rs`).
   - `CL9..CL12`: bytes `1,152..1,663`, `i32[288..415]`, magic `0x504D4533` (`crates/pm-abi/src/sab_ext_cl9_cl12.rs`), carrying indirect queue and scheduling control words.
2. MPC, PCD, Ternary KV, and PQ Transport Cache Lines (`CL13..CL16`, `crates/pm-abi/src/sab_ext_cl13_cl16.rs`):
   - `CL13` (Dual-LPN PCG-MPC and SPDZ): bytes `1,664..1,791`, `i32[416..447]`, magic `0x504D4534`, version `1`. Exports `num_parties`, `dishonest_threshold`, `pcg_blocks` (192), `ggm_depth` (14), `seed_chunks_rx` (41), `ole_correlations_ready` (1,572,864), `triples_consumed`, `mac_checks_passed`, `aborts_triggered`, `culprit_party`, `delta_zeroized`, `prange_isd_bits` (192), `seed_bytes` (44,928), and `expanded_bytes` (37,748,736).
   - `CL14` (HyperNova 4-Ary CCS and WHIR PCD): bytes `1,792..1,919`, `i32[448..479]`, magic `0x504D484E`, version `1`. Exports `nu` (10 or 8), `k_ary` (4), `deg_ccs` (3), `pow_bits` (20), `dag_depth`, `covered_leaves_lo`, `proof_bytes`, `dedup_merkle_hashes`, `whir_rounds`, `folds_verified`, `tamper_rejects`, and `chunks_rx`.
   - `CL15` (1.58-Bit Ternary LUT, PagedKV 128K, and Subgroups): bytes `1,920..2,047`, `i32[480..511]`, magic `0x504D544B`, version `1`. Exports `trits_per_byte` (5), `lut4_entries` (81), `kv_block_tokens` (16), `total_kv_blocks`, `allocated_kv_blocks`, `active_sequences`, `weight_reduction_x100` (1000), `kv_reduction_x100` (800), `subgroups_enabled`, `active_barriers`, `active_shmem_elems`, and `aliasing_checks_passed`.
   - `CL16` (ML-KEM-768, PQ-KEM Epoch Ratchet, 3-Hop Sphinx Onion, and Joint FEC): bytes `2,048..2,175`, `i32[512..543]`, magic `0x504D5051`, version `1`. Exports `mlkem_handshakes_ok`, `ratchet_epochs`, `sphinx_hops` (3), `sphinx_packets_peeled`, `sphinx_mac_rejects`, `fec_k` (64), `fec_n` (128), `fec_burst_recoveries`, `wifi_path_rx`, and `cellular_5g_path_rx`.
3. Extended Subsystem Cache Lines (`CL17..CL24`, `crates/pm-abi/src/sab_ext_cl17_cl24.rs`, offsets `2,176..3,199`, `i32[544..799]`):
   - `CL17` (bytes `2,176..2,303`, magic `0x504D4D4C`, `PMML`): MLA Q2 latent KV, E8P 1-bit codec, and 2D Ring-Torus telemetry.
   - `CL18` (bytes `2,304..2,431`, magic `0x504D4750`, `PMGP`): WebGPU NTT, SumCheck degree-4, and batched BLAKE3 Merkle prover telemetry.
   - `CL19` (bytes `2,432..2,559`, magic `0x504D4547`, `PMEG`): EAGLE-3 tree speculative decoding and disaggregated prefill/decode router telemetry.
   - `CL20` (bytes `2,560..2,687`, magic `0x504D4653`, `PMFS`): MPC-FSS DCF, 1-RTT splines, and dealerless silent OT telemetry.
   - `CL21` (bytes `2,688..2,815`, magic `0x504D4453`, `PMDS`): ML-DSA-65, SLH-DSA-128s, and Loopix Poisson mixnet telemetry.
   - `CL22` (bytes `2,816..2,943`, magic `0x504D524C`, `PMRL`): PQ-Kademlia DHT and ZK-RLN slashing telemetry.
   - `CL23` (bytes `2,944..3,071`, magic `0x504D4C46`, `PMLF`): fused megakernel and 16-ary LatticeFold+ Ajtai PCD telemetry.
   - `CL24` (bytes `3,072..3,199`, magic `0x504D4C50`, `PMLP`): federated LoRA MPC adapter and OPFS DPF-PIR RAG telemetry.
   - Record integrity: `word[0]` stores magic, `word[1]` stores version `1`, `words[2..22]` carry `20` telemetry words, `word[22]` stores the little-endian FNV-1a 32-bit checksum over `words[0..22]` (offset basis `0x811C9DC5`, prime `0x01000193`), and `words[23..32]` are zero-padded. `packages/ui-cockpit/src/sab_cl17_cl24_reader.ts` marks snapshots valid only when magic, version, and FNV-1a match under zero-alloc `Atomics.load`.
4. Reserved Free Space (`CL25..CL31`): bytes `3,200..4,095`, `i32[800..1023]`, preserving exactly `896` bytes (`7` full `128`-byte cache lines) free for future ABI extensions.
5. SPSC Ring, Flight Recorder, and Triple Render Planes:
   - Lock-free SPSC control ring: bytes `4,096..135,167` (`131,072` bytes).
   - Time-Travel Flight Recorder: bytes `135,168..1,183,743` (`1,048,576` B = `16,384` records x `64` B = `273.07` s continuous telemetry at 60 Hz), read zero-alloc by `packages/ui-cockpit/src/flight_recorder_scrubber.ts` and `packages/ui-cockpit/src/forensic_replay_engine.ts`.
   - Triple Render Planes 0, 1, and 2: byte offsets `1,183,744`, `2,494,464`, and `3,805,184` (`1,310,720` B each).
   - Total partition closure: `4,096 + 131,072 + 1,048,576 + 3 * 1,310,720 = 5,115,904` bytes.

## IPv6 Safe Wire Framing and Multiplexing Table

Every datagram carries a `32`-byte big-endian transport header followed by a payload strictly bounded to `<= 1,120` bytes, guaranteeing total framed datagram sizes `<= 1,152` bytes strictly below the `1,280`-byte IPv6 minimum MTU without fragmentation.

1. Zero-Knowledge, PCD, and DHT Channel (`kind = 10`, multiplexed by `payload[0]`):
   - `0x01`: SumCheck proofs.
   - `0x02`: Recursive IVC folding proofs.
   - `0x03`: OPFS Proof-of-Spacetime audits.
   - `0x04`: HyperNova 4-ary CCS + WHIR geometric rate-shrinking PCD chunks (`16` B subheader + up to `1,104` B data; `<= 26,000` B total for `N = 1024`, `<= 19,500` B for `N = 256`).
   - `0x05`: 16-ary LatticeFold+ Ajtai PCD chunks (`pm-lattice-pcd`).
   - `0x06`: ZK-RLN epoch nullifier, PQ-Kademlia DHT frames, and `128`-byte `SlashingReceipt` (`PMSL` big-endian magic `0x504D_534C`, version flags `0x0001_0000`, FNV-1a 64-bit checksum; `pm-rln-dht` and `pm-consensus-dag`).
2. MPC, Scheduler, Inference, and Post-Quantum Transport Channel (`kind = 14`, multiplexed by `payload[0]`):
   - `0x01`: Speculative Decoding frames.
   - `0x02`: Sparse MoE routing frames.
   - `0x03`: Three-party RSS-MPC frames.
   - `0x04`: Dual-LPN PCG-MPC frames (`41`-chunk streaming of `44,928` B seed: `40` chunks x `1,104` B + final chunk `768` B, plus Beaver open and SPDZ Commit-then-Open frames).
   - `0x05`: Ring Attention KV handoff and predictive EWMA pre-migration frames (`24` B subheader + up to `1,096` B Q2/E8 KV payload).
   - `0x06`: Post-quantum ML-KEM-768 handshake (`24` B subheader + `1,088` B ciphertext = `1,112` B), Dual-PRF ML-KEM-768 epoch ratchet frame (`8` B epoch + `16` B nonce + `1,088` B ML-KEM-768 ciphertext + `8` B `header_bind_tag` = `1,120`-byte payload, `1,152` B framed strictly below `1,280`-byte IPv6 MTU), and 3-hop Sphinx onion packets (`24` B subheader + `128` B fixed Sphinx header + up to `960` B carrying `40` authenticated MPC shares = `1,112` B).
   - `0x07`: MLA Q2 latent Ring-Torus overlap frames (`pm-mla-latent`).
   - `0x08`: MPC-FSS DCF and dealerless silent OT frames (`pm-mpc-fss`).
   - `0x09`: ML-DSA-65, SLH-DSA-128s, and fixed `1,088`-byte Loopix mixnet frames (`pm-pq-sig-mixnet`: `32` B wire header + `32` B cell header + `1,024` B body).
   - `0x0A`: Federated LoRA MPC and OPFS DPF-PIR frames (`pm-lora-pir-rag`).

## WASM ThinLTO 73 Function Export C ABI Surface

`crates/pm-wasm-entry` exports exactly `73` zero-alloc `no_mangle` C-ABI functions, importing shared `env.memory`:

1. `lib.rs` (`11` exports): `5` baseline exports (`pm_abi_version`, `pm_sab_total_bytes`, `pm_sab_init`, `pm_sab_validate`, `pm_sab_get_plane_state`) plus `6` v1.2.0 live self-verify exports (`pm_wasm_zk_sumcheck_self_verify`, `pm_wasm_latticefold16_batch_verify`, `pm_wasm_pq_ratchet_step_verify`, `pm_wasm_rln_slash_extract_verify`, `pm_wasm_fec_ge_adapt_step`, `pm_wasm_roofline_select_tile`).
2. Worker entrypoints (`19` exports): `worker_codec_crypto_entry.rs` (`5`), `worker_compute_entry.rs` (`5`), `worker_network_entry.rs` (`4`), and `worker_render_entry.rs` (`5`).
3. `zk_and_transport_exports.rs` (`10` exports): zero-knowledge verification, recursive IVC, OPFS storage proofs, and transport helpers.
4. `mpc_and_routing_exports.rs` (`8` exports): three-party RSS-MPC, sparse MoE routing, speculative decoding, and scheduler hooks.
5. `inference_and_pcd_exports.rs` (`9` exports): `pm_mpc_pcg_params_check`, `pm_mpc_ggm_path_bit`, `pm_pcd_whir_next_coset`, `pm_ternary_encode_5trits`, `pm_ternary_lut4_dot_4`, `pm_sched_ring_overlap_check`, `pm_sched_tree_specdec_speedup_x100`, `pm_fec_gf256_inv_and_cl13_magic`, and `pm_ternary_paged_kv_block_count`.
6. `protocol_and_accounting_exports.rs` (`16` exports): MLA latent KV, E8P, EAGLE-3, MPC-FSS, PQ signatures/mixnet, ZK-RLN/DHT, 16-ary LatticeFold+, federated LoRA/PIR, `CL17..CL24` ABI validation, and Tit-for-Tat compute accounting.
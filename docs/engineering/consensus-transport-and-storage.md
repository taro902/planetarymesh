# Consensus, Ring Attention Scheduling, Multi-Path FEC Transport, and Storage

## Ring Attention 100 Percent Overlap Across 128K Contexts

Implemented in `crates/pm-scheduler/src/ring_attention_overlap.rs` and formalized in `specs/lean4/PlanetaryMesh/Scheduler/RingAttentionOverlapBounds.lean` and `specs/quint/ring_attention_kv_churn_handoff.qnt`:

Author: Anonymous Author (Independent Systems Contributor).

1. Partition geometry: `32` collaborating browsers each hold `B_c = 4,096` tokens, spanning an exact `131,072`-token (`128K`) context window (`32 * 4096 = 131072`).
2. Compute vs communication overlap (`Analytic Bound`): one 70B-class attention block (`H_q = 64, d = 128, B_c = 4096`) executes `549,755,813,888` FLOPs while transmitting `2,097,152` bytes (`2.00` MiB) of Q2/E8-compressed KV blocks (`H_kv = 8`). Exact integer timing guarantees `T_comm < T_comp` (100% communication hiding) across all three target classes:
   - Mobile 5G (`0.5` TFLOPS, `50` Mbps, `25` ms RTT): `T_comm = 360.54` ms `< T_comp = 1,099.51` ms (`3.05x` headroom).
   - Laptop Fiber (`1.0` TFLOPS, `100` Mbps, `15` ms RTT): `T_comm = 182.77` ms `< T_comp = 549.76` ms (`3.01x` headroom).
   - Desktop Fiber (`2.0` TFLOPS, `200` Mbps, `15` ms RTT): `T_comm = 98.89` ms `< T_comp = 274.88` ms (`2.78x` headroom).
3. 2D Ring-Torus and churn-safe handoff: `crates/pm-mla-latent/src/ring_torus_2d_overlap.rs` extends overlap planning to `1.0` TFLOPS MLA latent blocks (`1,099,511` us compute against `50` Mbps and `10` Mbps links); `ring_attention_kv_churn_handoff.qnt` models `invAll` (zero lost KV pages, zero duplicate ring positions, bounded 1-node churn with proactive ownership transfer).

## Speculative Decoding, Disaggregated Pools, Pre-Migration, and Accounting

1. Multi-Draft Tree SpecDec (`crates/pm-scheduler/src/tree_specdec_q824.rs`): verifies `M = 3` parallel draft branches at depth `gamma = 5` in exact Q8.24 fixed-point arithmetic using residual rejection sampling. At `alpha = 0.72` and draft cost `c = 0.05`, effective acceptance `1 - (1 - 0.72)^3 = 0.978048` yields `5.6802` expected tokens per step and `4.54x` net speedup (`TREE_SPECDEC_BASELINE_SPEEDUP_X100 = 454`, dominating single-chain `2.46x`).
2. EAGLE-3 and disaggregated serving (`crates/pm-eagle-disagg`): expands verification to `M = 4, gamma = 6` (`EAGLE3_ALPHA_Q24 = 14,092,861`, `EAGLE3_COST_C_Q24 = 671,089`, target `5.63x` speedup) while `DisaggregatedMeshRouter` isolates prefill, KV handoff, and decode pools for deterministic rerouting on worker failure.
3. Predictive EWMA Pre-Migration (`crates/pm-scheduler/src/predictive_premigration.rs`): filters thermal, battery drain, and RTT jitter telemetry via an integer EWMA slope estimator to evacuate MoE expert shards and PagedKV blocks whenever `T_migrate < T_warn`. Six safety invariants are modeled in `specs/tla/PredictivePreMigrationLiveness.tla`.
4. Tit-for-Tat compute accounting (`crates/pm-scheduler/src/tit_for_tat_accounting.rs`): enforces `TFT_MAX_PEERS = 64` fixed-storage integer ledger conservation and fails closed with `TitForTatError::DebtCapExceeded` when a free-rider breaches `max_debt_cap` (formalized in `TitForTatComputeAccounting.tla`, `tit_for_tat_accounting.qnt`, and `kani_tit_for_tat_accounting.rs`).

## OPFS LRC Storage, Dual-Path GF(256) Burst FEC, and Multi-ASN Edge Kit

1. Storage and consensus control: `crates/pm-opfs-dag` stores `280` KiB dual-aligned chunk DAGs with LRC `(8, 4, 2)` erasure coding and Proof-of-Spacetime challenges; `crates/pm-consensus-dag` drives DAG-BFT committee ordering; `crates/pm-fec-transport` provides banded RLNC over GF(256) with coupled OLIA congestion control.
2. Joint multipath striping (`crates/pm-pq-onion/src/multipath_joint_fec.rs`): stripes systematic Cauchy MDS shards over GF(256) polynomial `0x11D` (`K = 64` data shards, `N = 128` total shards, rate `R = 0.50`) across Wi-Fi WebTransport (even indices) and 5G WebRTC (odd indices).
3. Burst and blackout resilience (`Analytic Bound`): recovers 100% of original data shards under 30% contiguous burst packet loss (`39/128` lost, exact binomial failure probability `P_fail = 7.068e-7`) as well as 50% complete outage of one radio interface (`64/128` shards lost).
4. Multi-ASN deployment kit (`Hardware-Pending`): `deploy/2vps-multi-asn/Caddyfile` (HTTP/3 with COOP, COEP, CORP) and `deploy/2vps-multi-asn/edge-rendezvous.service` (hardened systemd unit with `DynamicUser=yes`, `MemoryDenyWriteExecute=yes`, and Dual-STUN 72-byte binding).
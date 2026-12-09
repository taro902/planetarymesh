#![no_std]

extern crate alloc;

pub mod asymmetric_collective_tree;
pub mod bilateral_job_relay_credits;
pub mod delegated_gossip_introducer;
pub mod disjoint_path_lookup;
pub mod flash_crowd_pow_dampener;
pub mod kleinberg_small_world_mesh;
pub mod lan_hairpin_bypass;
pub mod mesh_turn_relay_selector;
pub mod nat_classifier_dual_stun;
pub mod nat_state_machine;
pub mod skademlia_256bit_dht;
pub mod symmetric_port_predictor;
pub mod upload_proportional_slicer;
pub mod vivaldi_r4_height_coords;
pub mod weibull_churn_prober;
pub mod migration_0rtt_bgp_guard;
pub mod splitstream_disjoint_forest;

pub use asymmetric_collective_tree::{
    CollectiveNodeSpec, CollectiveTreeEdge, CollectiveTreeError, CollectiveTreePlan,
    TREE_MAX_NODES, build_asymmetric_collective_tree,
};
pub use bilateral_job_relay_credits::{
    BilateralCreditError, BilateralCreditLedger, CreditDecision, DEFAULT_MAX_DEBT_BYTES,
    LEDGER_MAX_PEERS, PeerCreditAccount,
};
pub use delegated_gossip_introducer::{
    GossipIntroError, IntroducerState, IntroductionTicket, MAX_INTRO_HOPS,
    MAX_PENDING_INTRODUCTIONS,
};
pub use disjoint_path_lookup::{
    DISJOINT_PATH_COUNT, DisjointLookupError, DisjointPathLookup, LookupPathCandidate,
    LOOKUP_MAX_NODES_PER_PATH,
};
pub use flash_crowd_pow_dampener::{
    BASE_POW_BITS, FlashCrowdPowDampener, MAX_POW_BITS, PowEscalationSnapshot,
};
pub use kleinberg_small_world_mesh::{
    KLEINBERG_LONG_DEGREE, KLEINBERG_SHORT_DEGREE, KleinbergMeshView, MeshCandidate,
    select_small_world_neighbors,
};
pub use lan_hairpin_bypass::{
    EndpointAddress, HairpinDecision, IpAddrFamily, evaluate_lan_hairpin_bypass,
    is_private_ipv4, is_private_ipv6,
};
pub use mesh_turn_relay_selector::{
    RelayCandidate, RelaySelectionError, RelaySelectionResult, RELAY_MIN_REPUTATION_Q8,
    select_best_mesh_turn_relay,
};
pub use nat_classifier_dual_stun::{
    DualStunProbeResult, NatBehaviorClass, TraversalStrategy, classify_nat_dual_stun,
    recommended_strategy,
};
pub use nat_state_machine::{
    MAX_PUNCH_RETRIES, MAX_RELAY_RETRIES, MAX_STUN_RETRIES, NatFsmConfig, NatFsmEvent,
    NatFsmState, NatStateMachine,
};
pub use skademlia_256bit_dht::{
    C1_STATIC_PUZZLE_BITS, C2_DYNAMIC_PUZZLE_BITS, DHT_K_BUCKET_SIZE, DHT_MAX_PEERS,
    DHT_MAX_PEERS_PER_ASN_BUCKET, DhtError, DhtPeer, NodeId256, SKademliaRoutingTable,
    count_leading_zero_bits, verify_skademlia_crypto_puzzle,
};
pub use symmetric_port_predictor::{
    MAX_PREDICTED_PORTS, PortPredictionError, PortPredictionPlan, predict_symmetric_ports,
};
pub use upload_proportional_slicer::{
    PeerUploadShare, SlicerError, UploadSliceAllocation, slice_payload_by_upload,
};
pub use vivaldi_r4_height_coords::{
    VIVALDI_CC, VIVALDI_CE, VIVALDI_DIM, VivaldiCoord, vivaldi_distance_ms,
};
pub use weibull_churn_prober::{
    WEIBULL_DEFAULT_LAMBDA_SECS, WEIBULL_DEFAULT_SHAPE_K, WEIBULL_MAX_PROBE_SECS,
    WEIBULL_MIN_PROBE_SECS, WeibullChurnProber, WeibullProbeDecision,
};

const _: () = {
    assert!(DISJOINT_PATH_COUNT == 4);
    assert!(VIVALDI_DIM == 4);
    assert!(KLEINBERG_SHORT_DEGREE == 8);
    assert!(KLEINBERG_LONG_DEGREE == 4);
    assert!(MAX_INTRO_HOPS == 3);
    assert!(BASE_POW_BITS <= MAX_POW_BITS);
};
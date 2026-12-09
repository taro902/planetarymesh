#![no_std]

extern crate alloc;

pub mod arc_value_evictor;
pub mod blake3_arity64_dag;
pub mod chunk_280kib_aligner;
pub mod reed_solomon_4_2_parity;
pub mod safari_itp_heal_client;
pub mod sync_access_page_io;
pub mod lrc_8_4_2_opfs;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_chunk_280kib_dual_alignment.rs"]
mod kani_chunk_280kib_dual_alignment;

pub use arc_value_evictor::{
    ARC_MAX_ENTRIES, ArcCacheEntry, ArcError, ArcStats, ArcValueEvictor,
};
pub use blake3_arity64_dag::{
    BLAKE3_DIGEST_BYTES, DAG_ARITY, DAG_INTERNAL_NODE_BYTES, DAG_NODE_MAGIC, DAG_NODE_VERSION,
    DagChildMeta, DagError, DagInclusionProof, DagInternalNode, blake3_hash_256,
    blake3_hash_leaf_chunk,
};
pub use chunk_280kib_aligner::{
    ChunkAlignError, ChunkPlan, ChunkSliceRange, OPFS_LEAF_BYTES, OPFS_LEAF_PAGES,
    OPFS_LEAF_WIRE_SYMBOLS, OPFS_PAGE_BYTES, OPFS_WIRE_PAYLOAD_BYTES, chunk_byte_offset,
    chunk_page_offset, chunk_symbol_range, page_range_in_chunk, plan_object_chunks,
    validate_leaf_dual_alignment,
};
pub use reed_solomon_4_2_parity::{
    RS_DATA_SHARDS, RS_PARITY_SHARDS, RS_TOTAL_SHARDS, RsError, gf256_inv, gf256_mul,
    rs_encode_4_2, rs_reconstruct_4_2, validate_asn_disjoint_peers,
};
pub use safari_itp_heal_client::{
    ITP_PROACTIVE_AUDIT_SECS, ITP_SAFARI_TTL_SECS, ItpHealthState, ItpHealPlan, ItpHealStatus,
    SafariItpHealClient,
};
pub use sync_access_page_io::{
    InMemoryPageStore, PageIoError, PageSuperblock, SUPERBLOCK_MAGIC, SyncPageBackend,
    SyncPageIoManager,
};

const _: () = {
    assert!(OPFS_PAGE_BYTES == pm_abi::SAB_PAGE_SIZE);
    assert!(OPFS_WIRE_PAYLOAD_BYTES == pm_abi::WIRE_MAX_PAYLOAD_BYTES);
    assert!(OPFS_LEAF_BYTES == 286_720);
    assert!(OPFS_LEAF_BYTES == OPFS_LEAF_PAGES * OPFS_PAGE_BYTES);
    assert!(OPFS_LEAF_BYTES == OPFS_LEAF_WIRE_SYMBOLS * OPFS_WIRE_PAYLOAD_BYTES);
    assert!(DAG_ARITY == 64);
    assert!(DAG_INTERNAL_NODE_BYTES == 4_096);
    assert!(RS_DATA_SHARDS == 4);
    assert!(RS_PARITY_SHARDS == 2);
    assert!(RS_TOTAL_SHARDS == 6);
};

#[cfg(kani)]
#[path = "../proofs/kani_lrc_8_4_2_and_wire_15.rs"]
mod kani_lrc_8_4_2_and_wire_15;
pub mod opfs_post_vrf;

use pm_consensus_dag::bullshark_mysticeti_orderer::DagBftOrderer;
use pm_consensus_dag::dag_vertex_store::{DagVertex, DagVertexStore, InsertVertexResult};

#[test]
fn fmea_p6_dag_bft_33pct_byzantine_equivocation_slashed_with_honest_agreement() {
    let Some(mut store_node1) = DagVertexStore::new(12, 4) else {
        assert!(core::hint::black_box(false));
        return;
    };
    let Some(mut store_node2) = DagVertexStore::new(12, 4) else {
        assert!(core::hint::black_box(false));
        return;
    };
    let quorum_bm = [0b0000_0111, 0, 0, 0, 0, 0, 0, 0];
    let mut r0_digests = Vec::new();
    for author in 0u16..4 {
        let v = DagVertex::new(12, 0, author, Vec::new(), vec![[author as u8 + 1; 32]], [0u8; 64], quorum_bm);
        r0_digests.push(v.digest);
        assert!(matches!(store_node1.insert(v.clone()), InsertVertexResult::Inserted(_)));
        assert!(matches!(store_node2.insert(v), InsertVertexResult::Inserted(_)));
    }

    let equivocating = DagVertex::new(12, 0, 3, Vec::new(), vec![[0xEE; 32]], [0u8; 64], quorum_bm);
    assert!(matches!(
        store_node1.insert(equivocating.clone()),
        InsertVertexResult::EquivocationDetected(_)
    ));
    assert!(matches!(
        store_node2.insert(equivocating),
        InsertVertexResult::EquivocationDetected(_)
    ));
    assert!(store_node1.slashed_authors.contains(&3));
    assert!(store_node2.slashed_authors.contains(&3));

    for author in 0u16..3 {
        let v1 = DagVertex::new(12, 1, author, r0_digests.clone(), Vec::new(), [0u8; 64], quorum_bm);
        assert!(matches!(store_node1.insert(v1.clone()), InsertVertexResult::Inserted(_)));
        assert!(matches!(store_node2.insert(v1), InsertVertexResult::Inserted(_)));
    }

    let mut ord1 = DagBftOrderer::new();
    let mut ord2 = DagBftOrderer::new();
    let w1 = ord1.try_commit_up_to_wave(&store_node1, 0);
    let w2 = ord2.try_commit_up_to_wave(&store_node2, 0);
    assert_eq!(w1.len(), 1);
    assert_eq!(w1, w2);
    assert_eq!(ord1.committed_log, ord2.committed_log);
}
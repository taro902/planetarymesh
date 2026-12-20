module federated_lora_mpc_epoch_sync {
  pure val PEERS: Set[int] = Set(1, 2, 3)
  pure val MAX_EPOCH: int = 3
  pure val LORA_RANK: int = 16
  pure val NORM_CAP: int = 100
  pure val BASE_DIGEST_REF: int = 47001
  pure val CANDIDATE_NORMS: Set[int] = Set(25, 60, 100, 180, 450)

  var epoch: int
  var adapterRank: int
  var frozenBaseIntact: bool
  var frozenBaseDigest: int
  var peerEpoch: int -> int
  var submittedPeers: Set[int]
  var clippedPeers: Set[int]
  var acceptedNorm: int -> int

  action init = all {
    epoch' = 1,
    adapterRank' = LORA_RANK,
    frozenBaseIntact' = true,
    frozenBaseDigest' = BASE_DIGEST_REF,
    peerEpoch' = PEERS.mapBy(p => 1),
    submittedPeers' = Set(),
    clippedPeers' = Set(),
    acceptedNorm' = PEERS.mapBy(p => 0),
  }

  action submitBenignShare(p: int, rawNorm: int): bool = all {
    PEERS.contains(p),
    peerEpoch.get(p) == epoch,
    not(submittedPeers.contains(p)),
    rawNorm >= 0,
    rawNorm <= NORM_CAP,
    epoch' = epoch,
    adapterRank' = adapterRank,
    frozenBaseIntact' = frozenBaseIntact,
    frozenBaseDigest' = frozenBaseDigest,
    peerEpoch' = peerEpoch,
    submittedPeers' = submittedPeers.union(Set(p)),
    clippedPeers' = clippedPeers,
    acceptedNorm' = acceptedNorm.set(p, rawNorm),
  }

  action submitByzantineOutlierClipped(p: int, rawNorm: int): bool = all {
    PEERS.contains(p),
    peerEpoch.get(p) == epoch,
    not(submittedPeers.contains(p)),
    rawNorm > NORM_CAP,
    epoch' = epoch,
    adapterRank' = adapterRank,
    frozenBaseIntact' = frozenBaseIntact,
    frozenBaseDigest' = frozenBaseDigest,
    peerEpoch' = peerEpoch,
    submittedPeers' = submittedPeers.union(Set(p)),
    clippedPeers' = clippedPeers.union(Set(p)),
    acceptedNorm' = acceptedNorm.set(p, NORM_CAP),
  }

  action syncPeerToEpoch(p: int): bool = all {
    PEERS.contains(p),
    peerEpoch.get(p) == epoch - 1,
    not(submittedPeers.contains(p)),
    epoch' = epoch,
    adapterRank' = adapterRank,
    frozenBaseIntact' = frozenBaseIntact,
    frozenBaseDigest' = frozenBaseDigest,
    peerEpoch' = peerEpoch.set(p, epoch),
    submittedPeers' = submittedPeers,
    clippedPeers' = clippedPeers,
    acceptedNorm' = acceptedNorm,
  }

  action commitAndAdvanceEpoch: bool = all {
    epoch < MAX_EPOCH,
    submittedPeers == PEERS,
    PEERS.forall(p => peerEpoch.get(p) == epoch),
    PEERS.forall(p => acceptedNorm.get(p) <= NORM_CAP),
    frozenBaseIntact,
    frozenBaseDigest == BASE_DIGEST_REF,
    epoch' = epoch + 1,
    adapterRank' = LORA_RANK,
    frozenBaseIntact' = true,
    frozenBaseDigest' = frozenBaseDigest,
    peerEpoch' = PEERS.mapBy(p => epoch),
    submittedPeers' = Set(),
    clippedPeers' = Set(),
    acceptedNorm' = PEERS.mapBy(p => 0),
  }

  action stutter: bool = all {
    epoch' = epoch,
    adapterRank' = adapterRank,
    frozenBaseIntact' = frozenBaseIntact,
    frozenBaseDigest' = frozenBaseDigest,
    peerEpoch' = peerEpoch,
    submittedPeers' = submittedPeers,
    clippedPeers' = clippedPeers,
    acceptedNorm' = acceptedNorm,
  }

  action step = {
    nondet p = PEERS.oneOf()
    nondet rawNorm = CANDIDATE_NORMS.oneOf()
    any {
      submitBenignShare(p, rawNorm),
      submitByzantineOutlierClipped(p, rawNorm),
      syncPeerToEpoch(p),
      commitAndAdvanceEpoch,
      stutter,
    }
  }

  val invEpochBounds: bool =
    (epoch >= 1) and (epoch <= MAX_EPOCH)

  val invRank16: bool =
    (adapterRank == LORA_RANK) and (LORA_RANK == 16)

  val invByzantineClipRejection: bool =
    PEERS.forall(p =>
      (acceptedNorm.get(p) >= 0) and (acceptedNorm.get(p) <= NORM_CAP)
    )

  val invFrozenBaseInvariance: bool =
    frozenBaseIntact and (frozenBaseDigest == BASE_DIGEST_REF)

  val invPeerSyncConsistency: bool =
    submittedPeers.subseteq(PEERS)
      and clippedPeers.subseteq(submittedPeers)
      and PEERS.forall(p =>
        (peerEpoch.get(p) == epoch) or (peerEpoch.get(p) == epoch - 1)
      )
      and PEERS.forall(p =>
        if (submittedPeers.contains(p)) (peerEpoch.get(p) == epoch) else (acceptedNorm.get(p) == 0)
      )

  val invAll: bool = and {
    invEpochBounds,
    invRank16,
    invByzantineClipRejection,
    invFrozenBaseInvariance,
    invPeerSyncConsistency,
  }
}

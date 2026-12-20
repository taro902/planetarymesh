module pq_kademlia_sybil_resilience {
  pure val PEERS: Set[int] = Set(1, 2, 3)
  pure val BUCKET_CAP: int = 2
  pure val MAX_EPOCH: int = 2

  var epoch: int
  var routingTable: Set[int]
  var slashed: Set[int]
  var signalCount: int -> int
  var secretExtracted: Set[int]

  action init = all {
    epoch' = 1,
    routingTable' = Set(),
    slashed' = Set(),
    signalCount' = PEERS.mapBy(p => 0),
    secretExtracted' = Set(),
  }

  action admitAuthenticatedPeer = {
    nondet p = oneOf(PEERS)
    all {
      not(routingTable.contains(p)),
      not(slashed.contains(p)),
      not(secretExtracted.contains(p)),
      routingTable.size() < BUCKET_CAP,
      epoch' = epoch,
      routingTable' = routingTable.union(Set(p)),
      slashed' = slashed,
      signalCount' = signalCount,
      secretExtracted' = secretExtracted,
    }
  }

  action evictLruPeer = {
    nondet p = oneOf(PEERS)
    all {
      routingTable.contains(p),
      epoch' = epoch,
      routingTable' = routingTable.exclude(Set(p)),
      slashed' = slashed,
      signalCount' = signalCount,
      secretExtracted' = secretExtracted,
    }
  }

  action sendFirstAnonymousSignal = {
    nondet p = oneOf(PEERS)
    all {
      routingTable.contains(p),
      signalCount.get(p) == 0,
      epoch' = epoch,
      routingTable' = routingTable,
      slashed' = slashed,
      signalCount' = signalCount.set(p, 1),
      secretExtracted' = secretExtracted,
    }
  }

  action doubleSignalSlashAndPrune = {
    nondet p = oneOf(PEERS)
    all {
      routingTable.contains(p),
      signalCount.get(p) == 1,
      epoch' = epoch,
      routingTable' = routingTable.exclude(Set(p)),
      slashed' = slashed.union(Set(p)),
      signalCount' = signalCount.set(p, 2),
      secretExtracted' = secretExtracted.union(Set(p)),
    }
  }

  action advanceEpoch = all {
    epoch < MAX_EPOCH,
    epoch' = epoch + 1,
    routingTable' = routingTable,
    slashed' = slashed,
    signalCount' = PEERS.mapBy(p => 0),
    secretExtracted' = secretExtracted,
  }

  action idleStep = all {
    epoch' = epoch,
    routingTable' = routingTable,
    slashed' = slashed,
    signalCount' = signalCount,
    secretExtracted' = secretExtracted,
  }

  action step = any {
    admitAuthenticatedPeer,
    evictLruPeer,
    sendFirstAnonymousSignal,
    doubleSignalSlashAndPrune,
    advanceEpoch,
    idleStep,
  }

  val invEpochValid: bool =
    (epoch >= 1) and (epoch <= MAX_EPOCH)

  val invBucketCapacityBounded: bool =
    routingTable.size() <= BUCKET_CAP

  val invNoSlashedInRoutingTable: bool =
    routingTable.intersect(slashed) == Set()

  val invSlashRequiresExtraction: bool =
    slashed.subseteq(secretExtracted)

  val invDoubleSignalTriggersExtraction: bool =
    PEERS.forall(p =>
      if (signalCount.get(p) >= 2) secretExtracted.contains(p) else true
    )

  val invSignalCountBounds: bool =
    PEERS.forall(p => (signalCount.get(p) >= 0) and (signalCount.get(p) <= 2))

  val invAll: bool = and {
    invEpochValid,
    invBucketCapacityBounded,
    invNoSlashedInRoutingTable,
    invSlashRequiresExtraction,
    invDoubleSignalTriggersExtraction,
    invSignalCountBounds,
  }
}   
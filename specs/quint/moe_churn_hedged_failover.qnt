module moe_churn_hedged_failover {
  pure val TOKENS: Set[int] = Set(0, 1, 2, 3)
  pure val REPLICAS: Set[int] = Set(0, 1, 2)
  pure val MAX_PEER_CAP: int = 4
  pure val BURST_ALLOWANCE: int = 10

  var tokenState: int -> str
  var inflight: int -> Set[int]
  var commitCount: int -> int
  var byzAccepted: int -> bool
  var activePeers: Set[int]
  var slashedPeers: Set[int]
  var peerLoad: int -> int
  var totalDispatches: int
  var hedgedDispatches: int

  action init = all {
    tokenState' = TOKENS.mapBy(t => "Idle"),
    inflight' = TOKENS.mapBy(t => Set()),
    commitCount' = TOKENS.mapBy(t => 0),
    byzAccepted' = TOKENS.mapBy(t => false),
    activePeers' = REPLICAS,
    slashedPeers' = Set(),
    peerLoad' = REPLICAS.mapBy(r => 0),
    totalDispatches' = 0,
    hedgedDispatches' = 0,
  }

  action dispatchPrimary(t: int, r: int): bool = all {
    tokenState.get(t) == "Idle",
    r.in(activePeers),
    not(r.in(slashedPeers)),
    peerLoad.get(r) < MAX_PEER_CAP,
    tokenState' = tokenState.set(t, "Primary"),
    inflight' = inflight.set(t, Set(r)),
    commitCount' = commitCount,
    byzAccepted' = byzAccepted,
    activePeers' = activePeers,
    slashedPeers' = slashedPeers,
    peerLoad' = peerLoad.set(r, peerLoad.get(r) + 1),
    totalDispatches' = totalDispatches + 1,
    hedgedDispatches' = hedgedDispatches,
  }

  action triggerHedge(t: int, r: int): bool = all {
    tokenState.get(t) == "Primary",
    r.in(activePeers),
    not(r.in(slashedPeers)),
    not(r.in(inflight.get(t))),
    peerLoad.get(r) < MAX_PEER_CAP,
    (hedgedDispatches + 1) * 10 <= totalDispatches + BURST_ALLOWANCE,
    tokenState' = tokenState.set(t, "Hedged"),
    inflight' = inflight.set(t, inflight.get(t).union(Set(r))),
    commitCount' = commitCount,
    byzAccepted' = byzAccepted,
    activePeers' = activePeers,
    slashedPeers' = slashedPeers,
    peerLoad' = peerLoad.set(r, peerLoad.get(r) + 1),
    totalDispatches' = totalDispatches + 1,
    hedgedDispatches' = hedgedDispatches + 1,
  }

  action deliverHonest(t: int, r: int): bool = all {
    tokenState.get(t).in(Set("Primary", "Hedged")),
    r.in(inflight.get(t)),
    r.in(activePeers),
    not(r.in(slashedPeers)),
    tokenState' = tokenState.set(t, "Completed"),
    inflight' = inflight.set(t, inflight.get(t).exclude(Set(r))),
    commitCount' = commitCount.set(t, commitCount.get(t) + 1),
    byzAccepted' = byzAccepted,
    activePeers' = activePeers,
    slashedPeers' = slashedPeers,
    peerLoad' = peerLoad.set(r, peerLoad.get(r) - 1),
    totalDispatches' = totalDispatches,
    hedgedDispatches' = hedgedDispatches,
  }

  action deliverLateDuplicate(t: int, r: int): bool = all {
    tokenState.get(t) == "Completed",
    r.in(inflight.get(t)),
    tokenState' = tokenState,
    inflight' = inflight.set(t, inflight.get(t).exclude(Set(r))),
    commitCount' = commitCount,
    byzAccepted' = byzAccepted,
    activePeers' = activePeers,
    slashedPeers' = slashedPeers,
    peerLoad' = peerLoad.set(r, peerLoad.get(r) - 1),
    totalDispatches' = totalDispatches,
    hedgedDispatches' = hedgedDispatches,
  }

  action deliverByzantineAndSlash(t: int, r: int): bool = {
    val remaining = inflight.get(t).exclude(Set(r))
    val nextState =
      if (tokenState.get(t) == "Completed") "Completed"
      else if (remaining.size() == 0) "Idle"
      else "Primary"
    all {
      r.in(inflight.get(t)),
      not(r.in(slashedPeers)),
      activePeers.exclude(Set(r)).size() >= 1,
      tokenState' = tokenState.set(t, nextState),
      inflight' = inflight.set(t, remaining),
      commitCount' = commitCount,
      byzAccepted' = byzAccepted,
      activePeers' = activePeers.exclude(Set(r)),
      slashedPeers' = slashedPeers.union(Set(r)),
      peerLoad' = peerLoad.set(r, peerLoad.get(r) - 1),
      totalDispatches' = totalDispatches,
      hedgedDispatches' = hedgedDispatches,
    }
  }

  action peerChurnFailover(r: int): bool = {
    val canDrop = r.in(activePeers) and activePeers.size() > 1
    val nextInflight = TOKENS.mapBy(t => inflight.get(t).exclude(Set(r)))
    val nextTokenState = TOKENS.mapBy(t =>
      if (tokenState.get(t) == "Completed") "Completed"
      else if (nextInflight.get(t).size() == 0) "Idle"
      else "Primary"
    )
    all {
      canDrop,
      activePeers' = activePeers.exclude(Set(r)),
      slashedPeers' = slashedPeers,
      inflight' = nextInflight,
      tokenState' = nextTokenState,
      commitCount' = commitCount,
      byzAccepted' = byzAccepted,
      peerLoad' = peerLoad.set(r, 0),
      totalDispatches' = totalDispatches,
      hedgedDispatches' = hedgedDispatches,
    }
  }

  action step = any {
    nondet t = oneOf(TOKENS)
    nondet r = oneOf(REPLICAS)
    dispatchPrimary(t, r),

    nondet t = oneOf(TOKENS)
    nondet r = oneOf(REPLICAS)
    triggerHedge(t, r),

    nondet t = oneOf(TOKENS)
    nondet r = oneOf(REPLICAS)
    deliverHonest(t, r),

    nondet t = oneOf(TOKENS)
    nondet r = oneOf(REPLICAS)
    deliverLateDuplicate(t, r),

    nondet t = oneOf(TOKENS)
    nondet r = oneOf(REPLICAS)
    deliverByzantineAndSlash(t, r),

    nondet r = oneOf(REPLICAS)
    peerChurnFailover(r),
  }

  val invNoDoubleCommit: bool =
    TOKENS.forall(t =>
      commitCount.get(t) <= 1 and
      (tokenState.get(t) == "Completed" iff commitCount.get(t) == 1)
    )

  val invNoByzantineAccepted: bool =
    TOKENS.forall(t => not(byzAccepted.get(t)))

  val invSlashedExcluded: bool =
    slashedPeers.forall(r => not(r.in(activePeers)))

  val invCapacityConserved: bool =
    REPLICAS.forall(r => peerLoad.get(r) >= 0 and peerLoad.get(r) <= MAX_PEER_CAP)

  val invHedgeBudgetBounded: bool =
    hedgedDispatches * 10 <= totalDispatches + BURST_ALLOWANCE

  val invHealthyReplicaRemains: bool =
    activePeers.size() >= 1

  val invAll: bool = and {
    invNoDoubleCommit,
    invNoByzantineAccepted,
    invSlashedExcluded,
    invCapacityConserved,
    invHedgeBudgetBounded,
    invHealthyReplicaRemains,
  }
}
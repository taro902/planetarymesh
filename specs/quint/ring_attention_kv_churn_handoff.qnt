module ring_attention_kv_churn_handoff {
  pure val NODES: Set[int] = Set(0, 1, 2, 3)
  pure val PAGES: Set[int] = Set(0, 1, 2, 3)

  var nodeAlive: int -> bool
  var pageOwner: int -> int
  var inFlightPage: int
  var inFlightTarget: int
  var ringStagesDone: int -> Set[int]
  var ringStageCount: int

  action init = all {
    nodeAlive' = NODES.mapBy(n => true),
    pageOwner' = PAGES.mapBy(p => p),
    inFlightPage' = -1,
    inFlightTarget' = -1,
    ringStagesDone' = NODES.mapBy(n => Set()),
    ringStageCount' = 0,
  }

  action processRingStage(n: int, p: int): bool = all {
    nodeAlive.get(n),
    nodeAlive.get(pageOwner.get(p)),
    not(ringStagesDone.get(n).contains(p)),
    nodeAlive' = nodeAlive,
    pageOwner' = pageOwner,
    inFlightPage' = inFlightPage,
    inFlightTarget' = inFlightTarget,
    ringStagesDone' = ringStagesDone.set(n, ringStagesDone.get(n).union(Set(p))),
    ringStageCount' = ringStageCount + 1,
  }

  action startHandoff(p: int, dst: int): bool = all {
    inFlightPage == -1,
    inFlightTarget == -1,
    nodeAlive.get(dst),
    dst != pageOwner.get(p),
    nodeAlive' = nodeAlive,
    pageOwner' = pageOwner,
    inFlightPage' = p,
    inFlightTarget' = dst,
    ringStagesDone' = ringStagesDone,
    ringStageCount' = ringStageCount,
  }

  action commitHandoff: bool = all {
    inFlightPage != -1,
    inFlightTarget != -1,
    nodeAlive.get(inFlightTarget),
    nodeAlive' = nodeAlive,
    pageOwner' = pageOwner.set(inFlightPage, inFlightTarget),
    inFlightPage' = -1,
    inFlightTarget' = -1,
    ringStagesDone' = ringStagesDone,
    ringStageCount' = ringStageCount,
  }

  action churnNode(n: int): bool = all {
    NODES.filter(x => not(nodeAlive.get(x))).size() == 0,
    nodeAlive.get(n),
    PAGES.forall(p => pageOwner.get(p) != n),
    inFlightTarget != n,
    nodeAlive' = nodeAlive.set(n, false),
    pageOwner' = pageOwner,
    inFlightPage' = inFlightPage,
    inFlightTarget' = inFlightTarget,
    ringStagesDone' = ringStagesDone,
    ringStageCount' = ringStageCount,
  }

  action recoverNode(n: int): bool = all {
    not(nodeAlive.get(n)),
    nodeAlive' = nodeAlive.set(n, true),
    pageOwner' = pageOwner,
    inFlightPage' = inFlightPage,
    inFlightTarget' = inFlightTarget,
    ringStagesDone' = ringStagesDone,
    ringStageCount' = ringStageCount,
  }

  action stutter: bool = all {
    nodeAlive' = nodeAlive,
    pageOwner' = pageOwner,
    inFlightPage' = inFlightPage,
    inFlightTarget' = inFlightTarget,
    ringStagesDone' = ringStagesDone,
    ringStageCount' = ringStageCount,
  }

  action step = {
    nondet n = NODES.oneOf()
    nondet p = PAGES.oneOf()
    nondet dst = NODES.oneOf()
    any {
      processRingStage(n, p),
      startHandoff(p, dst),
      commitHandoff,
      churnNode(n),
      recoverNode(n),
      stutter,
    }
  }

  val invNoLostPages =
    PAGES.forall(p =>
      pageOwner.keys().contains(p)
        and NODES.contains(pageOwner.get(p))
        and nodeAlive.get(pageOwner.get(p))
    )

  val invNoDuplicateRingStage =
    NODES.forall(n => ringStagesDone.get(n).subseteq(PAGES))
      and ringStageCount == NODES.fold(0, (acc, n) => acc + ringStagesDone.get(n).size())

  val invSafeChurnBound =
    NODES.filter(n => not(nodeAlive.get(n))).size() <= 1

  val invInFlightValid =
    (inFlightPage == -1 and inFlightTarget == -1)
      or (
        PAGES.contains(inFlightPage)
          and NODES.contains(inFlightTarget)
          and nodeAlive.get(inFlightTarget)
          and inFlightTarget != pageOwner.get(inFlightPage)
      )

  val invAll =
    invNoLostPages
      and invNoDuplicateRingStage
      and invSafeChurnBound
      and invInFlightValid
}
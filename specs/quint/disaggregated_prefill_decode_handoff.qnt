module disaggregated_prefill_decode_handoff {
  pure val SESSIONS: Set[int] = Set(1, 2)
  pure val PNODES: Set[int] = Set(1, 2)
  pure val DNODES: Set[int] = Set(1, 2)
  pure val TOTAL_PAGES: int = 2
  pure val MAX_POOL_PAGES: int = 4
  pure val VALID_PHASES: Set[str] = Set("IDLE", "PREFILLING", "HANDOFF", "DECODING", "DONE")

  var phase: int -> str
  var pOwner: int -> int
  var dOwner: int -> int
  var pPages: int -> int
  var dPages: int -> int
  var inFlight: int -> int
  var pAlive: Set[int]
  var dAlive: Set[int]

  action init = all {
    phase' = SESSIONS.mapBy(s => "IDLE"),
    pOwner' = SESSIONS.mapBy(s => 0),
    dOwner' = SESSIONS.mapBy(s => 0),
    pPages' = SESSIONS.mapBy(s => 0),
    dPages' = SESSIONS.mapBy(s => 0),
    inFlight' = SESSIONS.mapBy(s => 0),
    pAlive' = PNODES,
    dAlive' = DNODES,
  }

  action startPrefill = {
    nondet s = oneOf(SESSIONS)
    nondet p = oneOf(PNODES)
    all {
      phase.get(s) == "IDLE",
      pAlive.contains(p),
      phase' = phase.set(s, "PREFILLING"),
      pOwner' = pOwner.set(s, p),
      dOwner' = dOwner,
      pPages' = pPages.set(s, 0),
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action prefillProducePage = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "PREFILLING",
      pAlive.contains(pOwner.get(s)),
      pPages.get(s) < TOTAL_PAGES,
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages.set(s, pPages.get(s) + 1),
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action beginHandoff = {
    nondet s = oneOf(SESSIONS)
    nondet d = oneOf(DNODES)
    all {
      phase.get(s) == "PREFILLING",
      pAlive.contains(pOwner.get(s)),
      pPages.get(s) == TOTAL_PAGES,
      dAlive.contains(d),
      phase' = phase.set(s, "HANDOFF"),
      pOwner' = pOwner,
      dOwner' = dOwner.set(s, d),
      pPages' = pPages,
      dPages' = dPages.set(s, 0),
      inFlight' = inFlight.set(s, 0),
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action sendKvChunk = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "HANDOFF",
      pAlive.contains(pOwner.get(s)),
      dAlive.contains(dOwner.get(s)),
      dPages.get(s) + inFlight.get(s) < TOTAL_PAGES,
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight.set(s, inFlight.get(s) + 1),
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action ackKvChunk = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "HANDOFF",
      dAlive.contains(dOwner.get(s)),
      inFlight.get(s) > 0,
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages.set(s, dPages.get(s) + 1),
      inFlight' = inFlight.set(s, inFlight.get(s) - 1),
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action commitHandoff = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "HANDOFF",
      dAlive.contains(dOwner.get(s)),
      dPages.get(s) == TOTAL_PAGES,
      inFlight.get(s) == 0,
      phase' = phase.set(s, "DECODING"),
      pOwner' = pOwner.set(s, 0),
      dOwner' = dOwner,
      pPages' = pPages.set(s, 0),
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action rerouteHandoff = {
    nondet s = oneOf(SESSIONS)
    nondet d2 = oneOf(DNODES)
    all {
      phase.get(s) == "HANDOFF",
      pAlive.contains(pOwner.get(s)),
      not(dAlive.contains(dOwner.get(s))),
      dAlive.contains(d2),
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner.set(s, d2),
      pPages' = pPages,
      dPages' = dPages.set(s, 0),
      inFlight' = inFlight.set(s, 0),
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action finishDecode = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "DECODING",
      dAlive.contains(dOwner.get(s)),
      phase' = phase.set(s, "DONE"),
      pOwner' = pOwner,
      dOwner' = dOwner.set(s, 0),
      pPages' = pPages,
      dPages' = dPages.set(s, 0),
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action recycleSession = {
    nondet s = oneOf(SESSIONS)
    all {
      phase.get(s) == "DONE",
      phase' = phase.set(s, "IDLE"),
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action abortFailedSession = {
    nondet s = oneOf(SESSIONS)
    all {
      or {
        and { phase.get(s) == "PREFILLING", not(pAlive.contains(pOwner.get(s))) },
        and { phase.get(s) == "HANDOFF", not(pAlive.contains(pOwner.get(s))), dPages.get(s) < TOTAL_PAGES },
        and { phase.get(s) == "DECODING", not(dAlive.contains(dOwner.get(s))) },
      },
      phase' = phase.set(s, "IDLE"),
      pOwner' = pOwner.set(s, 0),
      dOwner' = dOwner.set(s, 0),
      pPages' = pPages.set(s, 0),
      dPages' = dPages.set(s, 0),
      inFlight' = inFlight.set(s, 0),
      pAlive' = pAlive,
      dAlive' = dAlive,
    }
  }

  action crashPrefill = {
    nondet p = oneOf(PNODES)
    all {
      pAlive.contains(p),
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive.exclude(Set(p)),
      dAlive' = dAlive,
    }
  }

  action crashDecode = {
    nondet d = oneOf(DNODES)
    all {
      dAlive.contains(d),
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive.exclude(Set(d)),
    }
  }

  action recoverPrefill = {
    nondet p = oneOf(PNODES)
    all {
      not(pAlive.contains(p)),
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive.union(Set(p)),
      dAlive' = dAlive,
    }
  }

  action recoverDecode = {
    nondet d = oneOf(DNODES)
    all {
      not(dAlive.contains(d)),
      phase' = phase,
      pOwner' = pOwner,
      dOwner' = dOwner,
      pPages' = pPages,
      dPages' = dPages,
      inFlight' = inFlight,
      pAlive' = pAlive,
      dAlive' = dAlive.union(Set(d)),
    }
  }

  action idleStep = all {
    phase' = phase,
    pOwner' = pOwner,
    dOwner' = dOwner,
    pPages' = pPages,
    dPages' = dPages,
    inFlight' = inFlight,
    pAlive' = pAlive,
    dAlive' = dAlive,
  }

  action step = any {
    startPrefill,
    prefillProducePage,
    beginHandoff,
    sendKvChunk,
    ackKvChunk,
    commitHandoff,
    rerouteHandoff,
    finishDecode,
    recycleSession,
    abortFailedSession,
    crashPrefill,
    crashDecode,
    recoverPrefill,
    recoverDecode,
    idleStep,
  }

  pure def sumPoolPages(owners: int -> int, pages: int -> int, nodeId: int): int =
    SESSIONS.fold(0, (acc, s) => if (owners.get(s) == nodeId) acc + pages.get(s) else acc)

  val invPhaseDomain: bool =
    SESSIONS.forall(s => VALID_PHASES.contains(phase.get(s)))

  val invNoOrphanSession: bool =
    SESSIONS.forall(s =>
      if ((phase.get(s) == "IDLE") or (phase.get(s) == "DONE"))
        pOwner.get(s) == 0 and dOwner.get(s) == 0 and pPages.get(s) == 0 and dPages.get(s) == 0 and inFlight.get(s) == 0
      else if (phase.get(s) == "PREFILLING")
        PNODES.contains(pOwner.get(s))
      else if (phase.get(s) == "HANDOFF")
        PNODES.contains(pOwner.get(s)) and DNODES.contains(dOwner.get(s))
      else
        DNODES.contains(dOwner.get(s))
    )

  val invZeroKvPageLoss: bool =
    SESSIONS.forall(s =>
      if (phase.get(s) == "HANDOFF")
        pPages.get(s) == TOTAL_PAGES and dPages.get(s) <= TOTAL_PAGES
      else if (phase.get(s) == "DECODING")
        dPages.get(s) == TOTAL_PAGES
      else
        true
    )

  val invSingleActiveOwner: bool =
    SESSIONS.forall(s =>
      if (phase.get(s) == "PREFILLING")
        dOwner.get(s) == 0 and dPages.get(s) == 0 and inFlight.get(s) == 0
      else if (phase.get(s) == "DECODING")
        pOwner.get(s) == 0 and pPages.get(s) == 0 and inFlight.get(s) == 0
      else
        true
    )

  val invWireChunkConservation: bool =
    SESSIONS.forall(s =>
      inFlight.get(s) >= 0 and dPages.get(s) >= 0 and pPages.get(s) >= 0 and
      (if (phase.get(s) == "HANDOFF") dPages.get(s) + inFlight.get(s) <= TOTAL_PAGES else inFlight.get(s) == 0)
    )

  val invPoolCapacityBounded: bool =
    and {
      PNODES.forall(p => sumPoolPages(pOwner, pPages, p) <= MAX_POOL_PAGES),
      DNODES.forall(d => sumPoolPages(dOwner, dPages, d) <= MAX_POOL_PAGES),
    }

  val invAll: bool = and {
    invPhaseDomain,
    invNoOrphanSession,
    invZeroKvPageLoss,
    invSingleActiveOwner,
    invWireChunkConservation,
    invPoolCapacityBounded,
  }
}
module rln_slashing_and_fec_bounds {
  pure val ALL_PEERS: Set[str] = Set("p1", "p2", "p3")
  pure val HONEST_PEERS: Set[str] = Set("p1", "p2")
  pure val EQUIVOCATOR: str = "p3"
  pure val GE_FIXED_K: int = 64
  pure val GE_MIN_R: int = 4
  pure val GE_MAX_R: int = 64
  pure val GE_BPS_SCALE: int = 10000
  pure val GE_MIN_P_BG_BPS: int = 500
  pure val EWMA_ALPHA_BPS: int = 2500
  pure val MAX_EPOCH: int = 100

  var equivocated: Set[str]
  var quarantined: Set[str]
  var prevQuarantined: Set[str]
  var pGbBps: int
  var pBgBps: int
  var parity: int
  var epoch: int

  pure def clampInt(x: int, lo: int, hi: int): int =
    if (x < lo) lo else if (x > hi) hi else x

  pure def clampGb(gb: int): int =
    clampInt(gb, 0, GE_BPS_SCALE)

  pure def clampBg(bg: int): int =
    clampInt(bg, GE_MIN_P_BG_BPS, GE_BPS_SCALE)

  pure def isqrtStep(n: int, acc: int): int =
    if (acc <= 1) 1 else (acc + n / acc) / 2

  pure def isqrtApprox(n: int): int =
    if (n <= 0) 0
    else 0.to(24).fold(n / 2 + 1, (acc, _) => isqrtStep(n, acc))

  pure def stationaryBadBps(gb: int, bg: int): int =
    (gb * GE_BPS_SCALE) / (gb + bg)

  pure def geVarianceScaled(gb: int, bg: int): int =
    (GE_FIXED_K * stationaryBadBps(gb, bg) * (GE_BPS_SCALE - stationaryBadBps(gb, bg)) * (2 * GE_BPS_SCALE - (gb + bg))) / (gb + bg)

  pure def parityForRates(gbRaw: int, bgRaw: int): int =
    clampInt(
      (stationaryBadBps(clampGb(gbRaw), clampBg(bgRaw)) * GE_FIXED_K
        + 4 * isqrtApprox(geVarianceScaled(clampGb(gbRaw), clampBg(bgRaw)))
        + (GE_BPS_SCALE - 1)) / GE_BPS_SCALE,
      GE_MIN_R,
      GE_MAX_R
    )

  action init = all {
    equivocated' = Set(),
    quarantined' = Set(),
    prevQuarantined' = Set(),
    pGbBps' = 0,
    pBgBps' = 5000,
    parity' = parityForRates(0, 5000),
    epoch' = 0,
  }

  action equivocate = all {
    epoch < MAX_EPOCH,
    not(quarantined.contains(EQUIVOCATOR)),
    not(equivocated.contains(EQUIVOCATOR)),
    equivocated' = equivocated.union(Set(EQUIVOCATOR)),
    quarantined' = quarantined,
    prevQuarantined' = quarantined,
    pGbBps' = pGbBps,
    pBgBps' = pBgBps,
    parity' = parity,
    epoch' = epoch,
  }

  action slashEquivocator = {
    nondet p = ALL_PEERS.oneOf()
    all {
      equivocated.contains(p),
      not(quarantined.contains(p)),
      equivocated' = equivocated,
      quarantined' = quarantined.union(Set(p)),
      prevQuarantined' = quarantined,
      pGbBps' = pGbBps,
      pBgBps' = pBgBps,
      parity' = parity,
      epoch' = epoch,
    }
  }

  action observeLossTransition = {
    nondet prevLost = Set(false, true).oneOf()
    nondet curLost = Set(false, true).oneOf()
    val sample = if (prevLost) (if (curLost) 0 else GE_BPS_SCALE) else (if (curLost) GE_BPS_SCALE else 0)
    val nextGb = if (prevLost) pGbBps else clampGb(((GE_BPS_SCALE - EWMA_ALPHA_BPS) * pGbBps + EWMA_ALPHA_BPS * sample) / GE_BPS_SCALE)
    val nextBg = if (prevLost) clampBg(((GE_BPS_SCALE - EWMA_ALPHA_BPS) * pBgBps + EWMA_ALPHA_BPS * sample) / GE_BPS_SCALE) else pBgBps
    all {
      epoch < MAX_EPOCH,
      equivocated' = equivocated,
      quarantined' = quarantined,
      prevQuarantined' = quarantined,
      pGbBps' = nextGb,
      pBgBps' = nextBg,
      parity' = parityForRates(nextGb, nextBg),
      epoch' = epoch,
    }
  }

  action stressFecRates = {
    nondet gbRaw = Set(0, 500, 2500, 5000, 9000, 10000, 12000).oneOf()
    nondet bgRaw = Set(0, 500, 2000, 5000, 10000, 15000).oneOf()
    val nextGb = clampGb(gbRaw)
    val nextBg = clampBg(bgRaw)
    all {
      equivocated' = equivocated,
      quarantined' = quarantined,
      prevQuarantined' = quarantined,
      pGbBps' = nextGb,
      pBgBps' = nextBg,
      parity' = parityForRates(nextGb, nextBg),
      epoch' = epoch,
    }
  }

  action advanceEpoch = all {
    epoch < MAX_EPOCH,
    equivocated' = equivocated,
    quarantined' = quarantined,
    prevQuarantined' = quarantined,
    pGbBps' = pGbBps,
    pBgBps' = pBgBps,
    parity' = parity,
    epoch' = epoch + 1,
  }

  action stutter = all {
    equivocated' = equivocated,
    quarantined' = quarantined,
    prevQuarantined' = prevQuarantined,
    pGbBps' = pGbBps,
    pBgBps' = pBgBps,
    parity' = parity,
    epoch' = epoch,
  }

  action step = any {
    equivocate,
    slashEquivocator,
    observeLossTransition,
    stressFecRates,
    advanceEpoch,
    stutter,
  }

  val noFalseSlashing: bool =
    quarantined.subseteq(equivocated) and HONEST_PEERS.forall(p => not(quarantined.contains(p)))

  val quarantineMonotonic: bool =
    prevQuarantined.subseteq(quarantined)

  val fecParityInBounds: bool =
    4 <= parity and parity <= 64
      and 0 <= pGbBps and pGbBps <= GE_BPS_SCALE
      and GE_MIN_P_BG_BPS <= pBgBps and pBgBps <= GE_BPS_SCALE
      and parity == parityForRates(pGbBps, pBgBps)

  val invAll: bool =
    noFalseSlashing and quarantineMonotonic and fecParityInBounds
}

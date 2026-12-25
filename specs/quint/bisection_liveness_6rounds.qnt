module bisection_liveness_6rounds {
  pure val TOTAL_OPS: int = 16777216
  pure val BRANCH_FACTOR: int = 16
  pure val MAX_ROUNDS: int = 6

  var phase: str
  var roundIdx: int
  var rangeLow: int
  var rangeHigh: int
  var verdict: str

  action init = all {
    phase' = "BISECT_MACRO_TILE",
    roundIdx' = 0,
    rangeLow' = 0,
    rangeHigh' = TOTAL_OPS,
    verdict' = "PENDING",
  }

  action bisectStep = {
    val width = rangeHigh - rangeLow
    val stride = width / BRANCH_FACTOR
    nondet pick = 0.to(BRANCH_FACTOR - 1).oneOf()
    val nextLow = rangeLow + pick * stride
    val nextHigh = nextLow + stride
    val nextRound = roundIdx + 1
    all {
      (phase == "BISECT_MACRO_TILE" or phase == "BISECT_MICRO_OP"),
      roundIdx < MAX_ROUNDS,
      width >= BRANCH_FACTOR,
      rangeLow' = nextLow,
      rangeHigh' = nextHigh,
      roundIdx' = nextRound,
      phase' = if (nextRound < 3) "BISECT_MACRO_TILE"
               else if (nextRound < MAX_ROUNDS) "BISECT_MICRO_OP"
               else "WAIT_BASE_WITNESS",
      verdict' = verdict,
    }
  }

  action adjudicateBase = {
    nondet proverHonest = Set(true, false).oneOf()
    all {
      phase == "WAIT_BASE_WITNESS",
      rangeHigh - rangeLow == 1,
      phase' = "FINALIZED",
      verdict' = if (proverHonest) "CHALLENGER_SLASHED" else "PROVER_SLASHED",
      roundIdx' = roundIdx,
      rangeLow' = rangeLow,
      rangeHigh' = rangeHigh,
    }
  }

  action timeoutSlash = {
    nondet proverTimedOut = Set(true, false).oneOf()
    all {
      phase != "FINALIZED",
      phase' = "FINALIZED",
      verdict' = if (proverTimedOut) "PROVER_SLASHED" else "CHALLENGER_SLASHED",
      roundIdx' = roundIdx,
      rangeLow' = rangeLow,
      rangeHigh' = rangeHigh,
    }
  }

  action stutter = all {
    phase == "FINALIZED",
    phase' = phase,
    roundIdx' = roundIdx,
    rangeLow' = rangeLow,
    rangeHigh' = rangeHigh,
    verdict' = verdict,
  }

  action step = any {
    bisectStep,
    adjudicateBase,
    timeoutSlash,
    stutter,
  }

  val inv_bounds =
    0 <= rangeLow and rangeLow < rangeHigh and rangeHigh <= TOTAL_OPS

  val inv_round_cap =
    0 <= roundIdx and roundIdx <= MAX_ROUNDS

  val inv_single_op_at_round_6 =
    (roundIdx == MAX_ROUNDS) implies (rangeHigh - rangeLow == 1)

  val inv_finalized_has_verdict =
    (phase == "FINALIZED") implies (verdict == "PROVER_SLASHED" or verdict == "CHALLENGER_SLASHED")

  val invAll =
    inv_bounds
      and inv_round_cap
      and inv_single_op_at_round_6
      and inv_finalized_has_verdict
}
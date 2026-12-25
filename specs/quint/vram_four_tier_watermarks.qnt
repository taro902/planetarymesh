module vram_four_tier_watermarks {
  pure val SAFE_CAP_MIB: int = 320
  pure val QUANTUM_MIB: int = 16

  var allocatedMib: int
  var watermark: str
  var prefetchEnabled: bool
  var speculativeAllowed: bool
  var jetsamBreached: bool

  pure def classifyWatermark(used: int): str =
    if (used * 100 < 70 * SAFE_CAP_MIB) "GREEN"
    else if (used * 100 < 85 * SAFE_CAP_MIB) "AMBER"
    else if (used * 100 <= 92 * SAFE_CAP_MIB) "RED"
    else "EMERGENCY"

  action init = all {
    allocatedMib' = 48,
    watermark' = "GREEN",
    prefetchEnabled' = true,
    speculativeAllowed' = true,
    jetsamBreached' = false,
  }

  action growSlab = {
    val nextMib = allocatedMib + QUANTUM_MIB
    val nextWm = classifyWatermark(nextMib)
    all {
      nextMib <= SAFE_CAP_MIB,
      watermark != "EMERGENCY",
      allocatedMib' = nextMib,
      watermark' = nextWm,
      prefetchEnabled' = (nextWm == "GREEN"),
      speculativeAllowed' = (nextWm == "GREEN" or nextWm == "AMBER"),
      jetsamBreached' = (nextMib > SAFE_CAP_MIB),
    }
  }

  action evictColdOrAbort = {
    val drop = if (watermark == "EMERGENCY") 48 else QUANTUM_MIB
    val nextMib = if (allocatedMib - drop < 48) 48 else allocatedMib - drop
    val nextWm = classifyWatermark(nextMib)
    all {
      allocatedMib > 48,
      allocatedMib' = nextMib,
      watermark' = nextWm,
      prefetchEnabled' = (nextWm == "GREEN"),
      speculativeAllowed' = (nextWm == "GREEN" or nextWm == "AMBER"),
      jetsamBreached' = false,
    }
  }

  action step = any {
    growSlab,
    evictColdOrAbort,
  }

  val inv_never_exceeds_safe_cap =
    allocatedMib <= SAFE_CAP_MIB and not(jetsamBreached)

  val inv_no_prefetch_above_green =
    (watermark != "GREEN") implies not(prefetchEnabled)

  val inv_no_speculation_at_red_or_emergency =
    (watermark == "RED" or watermark == "EMERGENCY") implies not(speculativeAllowed)

  val inv_quantum_aligned =
    allocatedMib % QUANTUM_MIB == 0

  val invAll =
    inv_never_exceeds_safe_cap
      and inv_no_prefetch_above_green
      and inv_no_speculation_at_red_or_emergency
      and inv_quantum_aligned
}
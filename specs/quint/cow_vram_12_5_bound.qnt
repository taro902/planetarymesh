module cow_vram_12_5_bound {
  pure val NUM_GROUPS: int = 8
  pure val WEIGHT_PER_GROUP_MIB: int = 160
  pure val TOTAL_WEIGHTS_MIB: int = 1280
  pure val COW_RESERVE_MIB: int = 160

  var frozenGroup: int
  var cowShadowUsedMib: int
  var completedGroups: Set[int]
  var vramWatermarkPct: int

  action init = all {
    frozenGroup' = -1,
    cowShadowUsedMib' = 0,
    completedGroups' = Set(),
    vramWatermarkPct' = 65,
  }

  action freezeNextGroup = {
    nondet g = 0.to(NUM_GROUPS - 1).oneOf()
    all {
      frozenGroup == -1,
      not(completedGroups.contains(g)),
      vramWatermarkPct <= 85,
      frozenGroup' = g,
      cowShadowUsedMib' = 0,
      completedGroups' = completedGroups,
      vramWatermarkPct' = vramWatermarkPct,
    }
  }

  action mutateFrozenGroupShadow = {
    nondet delta = Set(16, 32, 64).oneOf()
    val nextUsed = if (cowShadowUsedMib + delta > WEIGHT_PER_GROUP_MIB)
                     WEIGHT_PER_GROUP_MIB
                   else
                     cowShadowUsedMib + delta
    all {
      frozenGroup != -1,
      cowShadowUsedMib < WEIGHT_PER_GROUP_MIB,
      frozenGroup' = frozenGroup,
      cowShadowUsedMib' = nextUsed,
      completedGroups' = completedGroups,
      vramWatermarkPct' = vramWatermarkPct,
    }
  }

  action completeDmaFlushAndRelease = all {
    frozenGroup != -1,
    completedGroups' = completedGroups.union(Set(frozenGroup)),
    frozenGroup' = -1,
    cowShadowUsedMib' = 0,
    vramWatermarkPct' = vramWatermarkPct,
  }

  action resetEpoch = all {
    frozenGroup == -1,
    completedGroups.size() == NUM_GROUPS,
    completedGroups' = Set(),
    frozenGroup' = -1,
    cowShadowUsedMib' = 0,
    vramWatermarkPct' = vramWatermarkPct,
  }

  action updateWatermark = {
    nondet wm = Set(60, 72, 84, 88, 93).oneOf()
    all {
      vramWatermarkPct' = wm,
      frozenGroup' = frozenGroup,
      cowShadowUsedMib' = cowShadowUsedMib,
      completedGroups' = completedGroups,
    }
  }

  action step = any {
    freezeNextGroup,
    mutateFrozenGroupShadow,
    completeDmaFlushAndRelease,
    resetEpoch,
    updateWatermark,
  }

  val inv_cow_ceiling_12_5_pct =
    cowShadowUsedMib * 8 <= TOTAL_WEIGHTS_MIB and cowShadowUsedMib <= COW_RESERVE_MIB

  val inv_single_group_frozen =
    (frozenGroup == -1) implies (cowShadowUsedMib == 0)

  val inv_valid_group_index =
    frozenGroup >= -1 and frozenGroup < NUM_GROUPS

  val invAll =
    inv_cow_ceiling_12_5_pct
      and inv_single_group_frozen
      and inv_valid_group_index
}
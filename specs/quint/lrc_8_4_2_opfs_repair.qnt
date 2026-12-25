module lrc_8_4_2_opfs_repair {
  pure val N_CHUNKS: int = 8
  pure val MAX_ERASURES: int = 3
  pure val LOCAL_READS: int = 2

  var alive: Set[int]
  var lastRepairReads: int

  val ALL_CHUNKS: Set[int] = Set(0, 1, 2, 3, 4, 5, 6, 7)
  val GROUP0: Set[int] = Set(0, 1, 4)
  val GROUP1: Set[int] = Set(2, 3, 5)

  action init = all {
    alive' = ALL_CHUNKS,
    lastRepairReads' = 0,
  }

  action churnErase = {
    nondet target = oneOf(alive)
    all {
      alive.size() > N_CHUNKS - MAX_ERASURES,
      alive' = alive.exclude(Set(target)),
      lastRepairReads' = lastRepairReads,
    }
  }

  action localRepairGroup0 = {
    nondet missing = oneOf(GROUP0.exclude(alive))
    all {
      GROUP0.intersect(alive).size() == 2,
      alive' = alive.union(Set(missing)),
      lastRepairReads' = LOCAL_READS,
    }
  }

  action localRepairGroup1 = {
    nondet missing = oneOf(GROUP1.exclude(alive))
    all {
      GROUP1.intersect(alive).size() == 2,
      alive' = alive.union(Set(missing)),
      lastRepairReads' = LOCAL_READS,
    }
  }

  action globalReconstructAll = all {
    alive.size() >= N_CHUNKS - MAX_ERASURES,
    alive.size() < N_CHUNKS,
    alive' = ALL_CHUNKS,
    lastRepairReads' = 4,
  }

  action stutterHealthy = all {
    alive == ALL_CHUNKS,
    alive' = alive,
    lastRepairReads' = lastRepairReads,
  }

  action step = any {
    churnErase,
    localRepairGroup0,
    localRepairGroup1,
    globalReconstructAll,
    stutterHealthy,
  }

  val alwaysRecoverableInv = alive.size() >= 5 and alive.subseteq(ALL_CHUNKS)
  val repairReadBoundInv = lastRepairReads == 0 or lastRepairReads == 2 or lastRepairReads == 4
  val allInvariants = alwaysRecoverableInv and repairReadBoundInv
  val invAll = allInvariants
}
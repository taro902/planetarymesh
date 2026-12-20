module tit_for_tat_accounting {
  pure val PEERS: Set[int] = Set(1, 2, 3)
  pure val MAX_CREDIT: int = 4
  pure val MAX_DEBT: int = 2
  pure val MAX_EPOCH: int = 2
  pure val MAX_TOTAL_ISSUED: int = 6
  pure val MAX_THROTTLED: int = 4
  pure val WORK_UNITS: Set[int] = Set(1, 2)

  var credit: int -> int
  var debt: int -> int
  var contributed: int -> int
  var consumed: int -> int
  var epoch: int
  var totalIssued: int
  var totalRedeemed: int
  var totalDecayed: int
  var totalRepaid: int
  var totalCapped: int
  var throttledCount: int

  pure def minInt(a: int, b: int): int =
    if (a < b) a else b

  pure def decayOf(c: int): int =
    c / 2

  pure def sumMap(m: int -> int): int =
    PEERS.fold(0, (acc, p) => acc + m.get(p))

  pure def sumDecay(m: int -> int): int =
    PEERS.fold(0, (acc, p) => acc + decayOf(m.get(p)))

  action init = all {
    credit' = PEERS.mapBy(p => 0),
    debt' = PEERS.mapBy(p => 0),
    contributed' = PEERS.mapBy(p => 0),
    consumed' = PEERS.mapBy(p => 0),
    epoch' = 0,
    totalIssued' = 0,
    totalRedeemed' = 0,
    totalDecayed' = 0,
    totalRepaid' = 0,
    totalCapped' = 0,
    throttledCount' = 0,
  }

  action contributeWork(p: int, w: int): bool = {
    val debtRepaid = minInt(debt.get(p), w)
    val afterDebt = w - debtRepaid
    val creditRoom = MAX_CREDIT - credit.get(p)
    val addedCredit = minInt(creditRoom, afterDebt)
    val capped = afterDebt - addedCredit
    all {
      PEERS.contains(p),
      WORK_UNITS.contains(w),
      totalIssued + w <= MAX_TOTAL_ISSUED,
      credit' = credit.set(p, credit.get(p) + addedCredit),
      debt' = debt.set(p, debt.get(p) - debtRepaid),
      contributed' = contributed.set(p, contributed.get(p) + w),
      consumed' = consumed,
      epoch' = epoch,
      totalIssued' = totalIssued + w,
      totalRedeemed' = totalRedeemed,
      totalDecayed' = totalDecayed,
      totalRepaid' = totalRepaid + debtRepaid,
      totalCapped' = totalCapped + capped,
      throttledCount' = throttledCount,
    }
  }

  action consumeWork(p: int, w: int): bool = {
    val fromCredit = minInt(credit.get(p), w)
    val needDebt = w - fromCredit
    all {
      PEERS.contains(p),
      WORK_UNITS.contains(w),
      debt.get(p) + needDebt <= MAX_DEBT,
      credit' = credit.set(p, credit.get(p) - fromCredit),
      debt' = debt.set(p, debt.get(p) + needDebt),
      contributed' = contributed,
      consumed' = consumed.set(p, consumed.get(p) + w),
      epoch' = epoch,
      totalIssued' = totalIssued,
      totalRedeemed' = totalRedeemed + fromCredit,
      totalDecayed' = totalDecayed,
      totalRepaid' = totalRepaid,
      totalCapped' = totalCapped,
      throttledCount' = throttledCount,
    }
  }

  action rejectOverDebt(p: int, w: int): bool = {
    val fromCredit = minInt(credit.get(p), w)
    val needDebt = w - fromCredit
    all {
      PEERS.contains(p),
      WORK_UNITS.contains(w),
      debt.get(p) + needDebt > MAX_DEBT,
      throttledCount < MAX_THROTTLED,
      credit' = credit,
      debt' = debt,
      contributed' = contributed,
      consumed' = consumed,
      epoch' = epoch,
      totalIssued' = totalIssued,
      totalRedeemed' = totalRedeemed,
      totalDecayed' = totalDecayed,
      totalRepaid' = totalRepaid,
      totalCapped' = totalCapped,
      throttledCount' = throttledCount + 1,
    }
  }

  action epochDecay: bool = {
    val decSum = sumDecay(credit)
    all {
      epoch < MAX_EPOCH,
      credit' = PEERS.mapBy(p => credit.get(p) - decayOf(credit.get(p))),
      debt' = debt,
      contributed' = contributed,
      consumed' = consumed,
      epoch' = epoch + 1,
      totalIssued' = totalIssued,
      totalRedeemed' = totalRedeemed,
      totalDecayed' = totalDecayed + decSum,
      totalRepaid' = totalRepaid,
      totalCapped' = totalCapped,
      throttledCount' = throttledCount,
    }
  }

  action stutter: bool = all {
    credit' = credit,
    debt' = debt,
    contributed' = contributed,
    consumed' = consumed,
    epoch' = epoch,
    totalIssued' = totalIssued,
    totalRedeemed' = totalRedeemed,
    totalDecayed' = totalDecayed,
    totalRepaid' = totalRepaid,
    totalCapped' = totalCapped,
    throttledCount' = throttledCount,
  }

  action step = {
    nondet p = PEERS.oneOf()
    nondet w = WORK_UNITS.oneOf()
    any {
      contributeWork(p, w),
      consumeWork(p, w),
      rejectOverDebt(p, w),
      epochDecay,
      stutter,
    }
  }

  val invTypeOK: bool = and {
    epoch >= 0,
    epoch <= MAX_EPOCH,
    totalIssued >= 0,
    totalIssued <= MAX_TOTAL_ISSUED,
    totalRedeemed >= 0,
    totalRedeemed <= MAX_TOTAL_ISSUED,
    totalDecayed >= 0,
    totalDecayed <= MAX_TOTAL_ISSUED,
    totalRepaid >= 0,
    totalRepaid <= MAX_TOTAL_ISSUED,
    totalCapped >= 0,
    totalCapped <= MAX_TOTAL_ISSUED,
    throttledCount >= 0,
    throttledCount <= MAX_THROTTLED,
    PEERS.forall(p => credit.get(p) >= 0 and credit.get(p) <= MAX_CREDIT),
    PEERS.forall(p => debt.get(p) >= 0 and debt.get(p) <= MAX_DEBT),
    PEERS.forall(p => contributed.get(p) >= 0 and contributed.get(p) <= MAX_TOTAL_ISSUED),
    PEERS.forall(p => consumed.get(p) >= 0 and consumed.get(p) <= MAX_TOTAL_ISSUED + MAX_DEBT),
  }

  val invCreditConservation: bool = and {
    sumMap(credit) + totalRedeemed + totalDecayed + totalRepaid + totalCapped == totalIssued,
    sumMap(contributed) == totalIssued,
    totalIssued <= MAX_TOTAL_ISSUED,
  }

  val invDebtBounded: bool =
    PEERS.forall(p => debt.get(p) <= MAX_DEBT and credit.get(p) <= MAX_CREDIT)

  val invThrottleSoundness: bool =
    PEERS.forall(p => and {
      (credit.get(p) == 0) or (debt.get(p) == 0),
      if (contributed.get(p) == 0)
        (credit.get(p) == 0) and (consumed.get(p) == debt.get(p))
      else
        true,
      if (debt.get(p) == MAX_DEBT)
        credit.get(p) == 0
      else
        true,
      consumed.get(p) <= contributed.get(p) + MAX_DEBT,
    })

  val invAll: bool = and {
    invTypeOK,
    invCreditConservation,
    invDebtBounded,
    invThrottleSoundness,
  }
}

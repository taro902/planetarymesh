module sleeper_cohort_25pct_cap {
  pure val COMMITTEE_SIZE: int = 12
  pure val MAX_PER_COHORT: int = 3
  pure val MAX_PER_ASN: int = 2
  pure val COHORTS: Set[int] = 0.to(5)
  pure val ASNS: Set[int] = 100.to(109)
  pure val SUBNETS: Set[int] = 1.to(20)

  type Candidate = { id: int, cohort: int, asn: int, subnet24: int, repMilli: int }

  var selected: Set[Candidate]
  var usedSubnets: Set[int]
  var cohortCounts: int -> int
  var asnCounts: int -> int

  action init = all {
    selected' = Set(),
    usedSubnets' = Set(),
    cohortCounts' = COHORTS.mapBy(_ => 0),
    asnCounts' = ASNS.mapBy(_ => 0),
  }

  action admitCandidate = {
    nondet cid = 1.to(40).oneOf()
    nondet coh = COHORTS.oneOf()
    nondet asn = ASNS.oneOf()
    nondet sub = SUBNETS.oneOf()
    nondet rep = Set(700, 750, 850, 950).oneOf()
    val cand: Candidate = { id: cid, cohort: coh, asn: asn, subnet24: sub, repMilli: rep }
    all {
      selected.size() < COMMITTEE_SIZE,
      rep >= 700,
      not(selected.exists(x => x.id == cid)),
      not(usedSubnets.contains(sub)),
      cohortCounts.get(coh) < MAX_PER_COHORT,
      asnCounts.get(asn) < MAX_PER_ASN,
      selected' = selected.union(Set(cand)),
      usedSubnets' = usedSubnets.union(Set(sub)),
      cohortCounts' = cohortCounts.setBy(coh, curr => curr + 1),
      asnCounts' = asnCounts.setBy(asn, curr => curr + 1),
    }
  }

  action resetCommittee = all {
    selected.size() == COMMITTEE_SIZE,
    selected' = Set(),
    usedSubnets' = Set(),
    cohortCounts' = COHORTS.mapBy(_ => 0),
    asnCounts' = ASNS.mapBy(_ => 0),
  }

  action step = any {
    admitCandidate,
    resetCommittee,
  }

  val inv_cohort_cap_25pct =
    COHORTS.forall(c => cohortCounts.get(c) * 4 <= COMMITTEE_SIZE)

  val inv_asn_cap_2 =
    ASNS.forall(a => asnCounts.get(a) <= MAX_PER_ASN)

  val inv_subnet_unique =
    selected.size() == usedSubnets.size()

  val inv_all_committee_eligible =
    selected.forall(x => x.repMilli >= 700)

  val invAll =
    inv_cohort_cap_25pct
      and inv_asn_cap_2
      and inv_subnet_unique
      and inv_all_committee_eligible
}
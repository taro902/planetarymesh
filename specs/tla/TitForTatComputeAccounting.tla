---- MODULE TitForTatComputeAccounting ----
EXTENDS Naturals, FiniteSets

CONSTANTS Peers, MaxCredit, MaxDebt, MaxEpoch, MaxTotalIssued

VARIABLES
    credit,
    debt,
    contributed,
    consumed,
    epoch,
    totalIssued,
    totalRedeemed,
    totalDecayed,
    totalRepaid,
    totalCapped

vars == <<credit, debt, contributed, consumed, epoch, totalIssued, totalRedeemed, totalDecayed, totalRepaid, totalCapped>>

WorkUnit == 2

Min(a, b) == IF a < b THEN a ELSE b

DecayOf(c) == c \div 2

RECURSIVE SumMap(_, _)
SumMap(S, f) ==
    IF S = {} THEN 0
    ELSE LET x == CHOOSE y \in S : TRUE
         IN f[x] + SumMap(S \ {x}, f)

RECURSIVE SumDecay(_, _)
SumDecay(S, f) ==
    IF S = {} THEN 0
    ELSE LET x == CHOOSE y \in S : TRUE
         IN DecayOf(f[x]) + SumDecay(S \ {x}, f)

Init ==
    /\ credit = [p \in Peers |-> 0]
    /\ debt = [p \in Peers |-> 0]
    /\ contributed = [p \in Peers |-> 0]
    /\ consumed = [p \in Peers |-> 0]
    /\ epoch = 0
    /\ totalIssued = 0
    /\ totalRedeemed = 0
    /\ totalDecayed = 0
    /\ totalRepaid = 0
    /\ totalCapped = 0

ContributeWork(p) ==
    /\ p \in Peers
    /\ totalIssued + WorkUnit <= MaxTotalIssued
    /\ LET debtRepaid == Min(debt[p], WorkUnit)
           afterDebt == WorkUnit - debtRepaid
           creditRoom == MaxCredit - credit[p]
           addedCredit == Min(creditRoom, afterDebt)
           capped == afterDebt - addedCredit
       IN
       /\ credit' = [credit EXCEPT ![p] = @ + addedCredit]
       /\ debt' = [debt EXCEPT ![p] = @ - debtRepaid]
       /\ contributed' = [contributed EXCEPT ![p] = @ + WorkUnit]
       /\ totalIssued' = totalIssued + WorkUnit
       /\ totalRepaid' = totalRepaid + debtRepaid
       /\ totalCapped' = totalCapped + capped
       /\ UNCHANGED <<consumed, epoch, totalRedeemed, totalDecayed>>

ConsumeWork(p) ==
    /\ p \in Peers
    /\ LET fromCredit == Min(credit[p], WorkUnit)
           needDebt == WorkUnit - fromCredit
       IN
       /\ debt[p] + needDebt <= MaxDebt
       /\ credit' = [credit EXCEPT ![p] = @ - fromCredit]
       /\ debt' = [debt EXCEPT ![p] = @ + needDebt]
       /\ consumed' = [consumed EXCEPT ![p] = @ + WorkUnit]
       /\ totalRedeemed' = totalRedeemed + fromCredit
       /\ UNCHANGED <<contributed, epoch, totalIssued, totalDecayed, totalRepaid, totalCapped>>

EpochDecay ==
    /\ epoch < MaxEpoch
    /\ LET decSum == SumDecay(Peers, credit)
       IN
       /\ epoch' = epoch + 1
       /\ credit' = [p \in Peers |-> credit[p] - DecayOf(credit[p])]
       /\ totalDecayed' = totalDecayed + decSum
       /\ UNCHANGED <<debt, contributed, consumed, totalIssued, totalRedeemed, totalRepaid, totalCapped>>

IdleStep ==
    UNCHANGED vars

Next ==
    \/ \E p \in Peers : ContributeWork(p)
    \/ \E p \in Peers : ConsumeWork(p)
    \/ EpochDecay
    \/ IdleStep

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ credit \in [Peers -> 0..MaxCredit]
    /\ debt \in [Peers -> 0..MaxDebt]
    /\ contributed \in [Peers -> 0..MaxTotalIssued]
    /\ consumed \in [Peers -> 0..(MaxTotalIssued + MaxDebt)]
    /\ epoch \in 0..MaxEpoch
    /\ totalIssued \in 0..MaxTotalIssued
    /\ totalRedeemed \in 0..MaxTotalIssued
    /\ totalDecayed \in 0..MaxTotalIssued
    /\ totalRepaid \in 0..MaxTotalIssued
    /\ totalCapped \in 0..MaxTotalIssued

CreditConservation ==
    /\ SumMap(Peers, credit) + totalRedeemed + totalDecayed + totalRepaid + totalCapped = totalIssued
    /\ SumMap(Peers, contributed) = totalIssued
    /\ totalIssued <= MaxTotalIssued

DebtBounded ==
    \A p \in Peers : debt[p] <= MaxDebt /\ credit[p] <= MaxCredit

ThrottleSoundness ==
    \A p \in Peers :
        /\ (credit[p] = 0 \/ debt[p] = 0)
        /\ (contributed[p] = 0 => credit[p] = 0 /\ consumed[p] = debt[p] /\ debt[p] <= MaxDebt)
        /\ (debt[p] = MaxDebt => credit[p] = 0)
        /\ (consumed[p] <= contributed[p] + MaxDebt)

====

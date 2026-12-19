---- MODULE StaggeredEightGroupCowCheckpoint ----
EXTENDS Naturals, Integers, FiniteSets

CONSTANTS NumGroups, GroupWeightMib, AmberCeilingPct

ASSUME NumGroups = 8 /\ GroupWeightMib = 160 /\ AmberCeilingPct = 85

Groups == 0..(NumGroups - 1)
TotalWeightMib == NumGroups * GroupWeightMib

VARIABLES
  frozenGroup,
  cowAllocatedMib,
  flushedGroups,
  vramPct,
  epochCut

vars == <<frozenGroup, cowAllocatedMib, flushedGroups, vramPct, epochCut>>

TypeOK ==
  /\ frozenGroup \in (-1)..(NumGroups - 1)
  /\ cowAllocatedMib \in 0..TotalWeightMib
  /\ flushedGroups \subseteq Groups
  /\ vramPct \in {65, 80, 90}
  /\ epochCut \in 1..3

Init ==
  /\ frozenGroup = -1
  /\ cowAllocatedMib = 0
  /\ flushedGroups = {}
  /\ vramPct = 65
  /\ epochCut = 1

FreezeGroup(g) ==
  /\ frozenGroup = -1
  /\ g \in Groups \ flushedGroups
  /\ vramPct <= AmberCeilingPct
  /\ frozenGroup' = g
  /\ cowAllocatedMib' = 0
  /\ UNCHANGED <<flushedGroups, vramPct, epochCut>>

CopyOnWriteMutate ==
  /\ frozenGroup # -1
  /\ cowAllocatedMib < GroupWeightMib
  /\ cowAllocatedMib' = GroupWeightMib
  /\ UNCHANGED <<frozenGroup, flushedGroups, vramPct, epochCut>>

FinishDmaAndUnfreeze ==
  /\ frozenGroup # -1
  /\ flushedGroups' = flushedGroups \cup {frozenGroup}
  /\ frozenGroup' = -1
  /\ cowAllocatedMib' = 0
  /\ UNCHANGED <<vramPct, epochCut>>

FinalizeEpochSnapshot ==
  /\ frozenGroup = -1
  /\ flushedGroups = Groups
  /\ epochCut < 3
  /\ epochCut' = epochCut + 1
  /\ flushedGroups' = {}
  /\ UNCHANGED <<frozenGroup, cowAllocatedMib, vramPct>>

ChangePressure(p) ==
  /\ p \in {65, 80, 90}
  /\ vramPct' = p
  /\ UNCHANGED <<frozenGroup, cowAllocatedMib, flushedGroups, epochCut>>

Next ==
  \/ \E g \in Groups : FreezeGroup(g)
  \/ CopyOnWriteMutate
  \/ FinishDmaAndUnfreeze
  \/ FinalizeEpochSnapshot
  \/ \E p \in {65, 80, 90} : ChangePressure(p)
  \/ (frozenGroup = -1 /\ flushedGroups = Groups /\ epochCut = 3 /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

CowCeiling12_5Pct ==
  cowAllocatedMib * 8 <= TotalWeightMib

IdleHasZeroCow ==
  (frozenGroup = -1) => (cowAllocatedMib = 0)

====
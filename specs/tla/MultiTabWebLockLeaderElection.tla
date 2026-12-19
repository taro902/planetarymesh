---- MODULE MultiTabWebLockLeaderElection ----
EXTENDS Naturals, FiniteSets

CONSTANTS Tabs

ASSUME IsFiniteSet(Tabs) /\ Cardinality(Tabs) >= 2

TabRoles == {"CLOSED", "OBSERVER", "LEADER"}

VARIABLES
  role,
  opfsWriter,
  lockHolder

vars == <<role, opfsWriter, lockHolder>>

TypeOK ==
  /\ role \in [Tabs -> TabRoles]
  /\ opfsWriter \subseteq Tabs
  /\ lockHolder \subseteq Tabs

Init ==
  /\ role = [t \in Tabs |-> "CLOSED"]
  /\ opfsWriter = {}
  /\ lockHolder = {}

OpenTabAcquireLeader(t) ==
  /\ role[t] = "CLOSED"
  /\ lockHolder = {}
  /\ lockHolder' = {t}
  /\ opfsWriter' = {t}
  /\ role' = [role EXCEPT ![t] = "LEADER"]

OpenTabAsObserver(t) ==
  /\ role[t] = "CLOSED"
  /\ lockHolder # {}
  /\ role' = [role EXCEPT ![t] = "OBSERVER"]
  /\ UNCHANGED <<opfsWriter, lockHolder>>

CloseObserverTab(t) ==
  /\ role[t] = "OBSERVER"
  /\ role' = [role EXCEPT ![t] = "CLOSED"]
  /\ UNCHANGED <<opfsWriter, lockHolder>>

CloseLeaderTab(t) ==
  /\ role[t] = "LEADER"
  /\ lockHolder = {t}
  /\ lockHolder' = {}
  /\ opfsWriter' = {}
  /\ role' = [role EXCEPT ![t] = "CLOSED"]

PromoteObserver(t) ==
  /\ role[t] = "OBSERVER"
  /\ lockHolder = {}
  /\ lockHolder' = {t}
  /\ opfsWriter' = {t}
  /\ role' = [role EXCEPT ![t] = "LEADER"]

Next ==
  \/ \E t \in Tabs : OpenTabAcquireLeader(t)
  \/ \E t \in Tabs : OpenTabAsObserver(t)
  \/ \E t \in Tabs : CloseObserverTab(t)
  \/ \E t \in Tabs : CloseLeaderTab(t)
  \/ \E t \in Tabs : PromoteObserver(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(\E t \in Tabs : PromoteObserver(t))

AtMostOneLeader ==
  Cardinality({t \in Tabs : role[t] = "LEADER"}) <= 1

OpfsExclusiveWriter ==
  /\ Cardinality(opfsWriter) <= 1
  /\ opfsWriter = lockHolder
  /\ \A t \in opfsWriter : role[t] = "LEADER"

FailoverLiveness ==
  (\E t \in Tabs : role[t] = "OBSERVER") ~>
    ((\E l \in Tabs : role[l] = "LEADER") \/ (\A x \in Tabs : role[x] = "CLOSED"))

====
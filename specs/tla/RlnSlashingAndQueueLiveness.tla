---- MODULE RlnSlashingAndQueueLiveness ----
EXTENDS Naturals, FiniteSets

CONSTANTS Peers, MaxEpoch, MaxQueue

ASSUME IsFiniteSet(Peers) /\ Cardinality(Peers) >= 2 /\ MaxEpoch >= 1 /\ MaxQueue >= 1

VARIABLES epoch, signalCount, equivocated, quarantined, queueLen

vars == <<epoch, signalCount, equivocated, quarantined, queueLen>>

Equivocator == CHOOSE p \in Peers : TRUE

TypeOK ==
    /\ epoch \in 0..MaxEpoch
    /\ signalCount \in [Peers -> 0..2]
    /\ equivocated \subseteq Peers
    /\ quarantined \subseteq Peers
    /\ queueLen \in 0..MaxQueue

Init ==
    /\ epoch = 0
    /\ signalCount = [p \in Peers |-> 0]
    /\ equivocated = {}
    /\ quarantined = {}
    /\ queueLen = 0

HonestSubmit(p) ==
    /\ p \in Peers
    /\ p \notin quarantined
    /\ signalCount[p] = 0
    /\ queueLen < MaxQueue
    /\ signalCount' = [signalCount EXCEPT ![p] = 1]
    /\ queueLen' = queueLen + 1
    /\ UNCHANGED <<epoch, equivocated, quarantined>>

EquivocateSubmit(p) ==
    /\ p = Equivocator
    /\ p \notin quarantined
    /\ signalCount[p] = 1
    /\ signalCount' = [signalCount EXCEPT ![p] = 2]
    /\ equivocated' = equivocated \cup {p}
    /\ queueLen' = IF queueLen < MaxQueue THEN queueLen + 1 ELSE MaxQueue
    /\ UNCHANGED <<epoch, quarantined>>

ExtractAndQuarantine(p) ==
    /\ p \in Peers
    /\ p \in equivocated
    /\ p \notin quarantined
    /\ quarantined' = quarantined \cup {p}
    /\ UNCHANGED <<epoch, signalCount, equivocated, queueLen>>

SlashEquivocator ==
    \E p \in Peers : ExtractAndQuarantine(p)

ProcessQueue ==
    /\ queueLen > 0
    /\ queueLen' = queueLen - 1
    /\ UNCHANGED <<epoch, signalCount, equivocated, quarantined>>

AdvanceEpoch ==
    /\ epoch < MaxEpoch
    /\ epoch' = epoch + 1
    /\ signalCount' = [p \in Peers |-> 0]
    /\ UNCHANGED <<equivocated, quarantined, queueLen>>

DoneStutter ==
    /\ epoch = MaxEpoch
    /\ UNCHANGED vars

Next ==
    \/ \E p \in Peers : HonestSubmit(p)
    \/ \E p \in Peers : EquivocateSubmit(p)
    \/ SlashEquivocator
    \/ ProcessQueue
    \/ AdvanceEpoch
    \/ DoneStutter

Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ WF_vars(SlashEquivocator)
    /\ WF_vars(ProcessQueue)

NoFalseSlashing ==
    \A p \in Peers : p \in quarantined => p \in equivocated

QueueBounded ==
    queueLen >= 0 /\ queueLen <= MaxQueue

EquivocatorEventuallyQuarantined ==
    \A p \in Peers : (p \in equivocated) ~> (p \in quarantined)

QueueEventuallyDrains ==
    (queueLen > 0) ~> (queueLen = 0)

====

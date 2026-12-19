---- MODULE DisaggregatedPoolSafety ----
EXTENDS Naturals, FiniteSets

CONSTANTS Sessions, PrefillNodes, DecodeNodes, TotalPages, MaxPoolPages

VARIABLES phase, pOwner, dOwner, pPages, dPages, inFlight, pAlive, dAlive

vars == <<phase, pOwner, dOwner, pPages, dPages, inFlight, pAlive, dAlive>>

Phases == {"IDLE", "PREFILLING", "HANDOFF", "DECODING", "DONE"}

RECURSIVE SumForNode(_, _, _, _)
SumForNode(S, ownerMap, pageMap, node) ==
    IF S = {} THEN 0
    ELSE LET s == CHOOSE x \in S : TRUE
             contrib == IF ownerMap[s] = node THEN pageMap[s] ELSE 0
         IN contrib + SumForNode(S \ {s}, ownerMap, pageMap, node)

Init ==
    /\ phase = [s \in Sessions |-> "IDLE"]
    /\ pOwner = [s \in Sessions |-> 0]
    /\ dOwner = [s \in Sessions |-> 0]
    /\ pPages = [s \in Sessions |-> 0]
    /\ dPages = [s \in Sessions |-> 0]
    /\ inFlight = [s \in Sessions |-> 0]
    /\ pAlive = PrefillNodes
    /\ dAlive = DecodeNodes

StartPrefill(s, p) ==
    /\ phase[s] = "IDLE"
    /\ p \in pAlive
    /\ phase' = [phase EXCEPT ![s] = "PREFILLING"]
    /\ pOwner' = [pOwner EXCEPT ![s] = p]
    /\ pPages' = [pPages EXCEPT ![s] = 0]
    /\ UNCHANGED <<dOwner, dPages, inFlight, pAlive, dAlive>>

PrefillProducePage(s) ==
    /\ phase[s] = "PREFILLING"
    /\ pOwner[s] \in pAlive
    /\ pPages[s] < TotalPages
    /\ pPages' = [pPages EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<phase, pOwner, dOwner, dPages, inFlight, pAlive, dAlive>>

BeginHandoff(s, d) ==
    /\ phase[s] = "PREFILLING"
    /\ pOwner[s] \in pAlive
    /\ pPages[s] = TotalPages
    /\ d \in dAlive
    /\ phase' = [phase EXCEPT ![s] = "HANDOFF"]
    /\ dOwner' = [dOwner EXCEPT ![s] = d]
    /\ dPages' = [dPages EXCEPT ![s] = 0]
    /\ inFlight' = [inFlight EXCEPT ![s] = 0]
    /\ UNCHANGED <<pOwner, pPages, pAlive, dAlive>>

SendKvChunk(s) ==
    /\ phase[s] = "HANDOFF"
    /\ pOwner[s] \in pAlive
    /\ dOwner[s] \in dAlive
    /\ dPages[s] + inFlight[s] < TotalPages
    /\ inFlight' = [inFlight EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, dPages, pAlive, dAlive>>

AckKvChunk(s) ==
    /\ phase[s] = "HANDOFF"
    /\ dOwner[s] \in dAlive
    /\ inFlight[s] > 0
    /\ dPages' = [dPages EXCEPT ![s] = @ + 1]
    /\ inFlight' = [inFlight EXCEPT ![s] = @ - 1]
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, pAlive, dAlive>>

CommitHandoff(s) ==
    /\ phase[s] = "HANDOFF"
    /\ dOwner[s] \in dAlive
    /\ dPages[s] = TotalPages
    /\ inFlight[s] = 0
    /\ phase' = [phase EXCEPT ![s] = "DECODING"]
    /\ pOwner' = [pOwner EXCEPT ![s] = 0]
    /\ pPages' = [pPages EXCEPT ![s] = 0]
    /\ UNCHANGED <<dOwner, dPages, inFlight, pAlive, dAlive>>

RerouteHandoff(s, d2) ==
    /\ phase[s] = "HANDOFF"
    /\ pOwner[s] \in pAlive
    /\ dOwner[s] \notin dAlive
    /\ d2 \in dAlive
    /\ dOwner' = [dOwner EXCEPT ![s] = d2]
    /\ dPages' = [dPages EXCEPT ![s] = 0]
    /\ inFlight' = [inFlight EXCEPT ![s] = 0]
    /\ UNCHANGED <<phase, pOwner, pPages, pAlive, dAlive>>

FinishDecode(s) ==
    /\ phase[s] = "DECODING"
    /\ dOwner[s] \in dAlive
    /\ phase' = [phase EXCEPT ![s] = "DONE"]
    /\ dOwner' = [dOwner EXCEPT ![s] = 0]
    /\ dPages' = [dPages EXCEPT ![s] = 0]
    /\ UNCHANGED <<pOwner, pPages, inFlight, pAlive, dAlive>>

RecycleSession(s) ==
    /\ phase[s] = "DONE"
    /\ phase' = [phase EXCEPT ![s] = "IDLE"]
    /\ UNCHANGED <<pOwner, dOwner, pPages, dPages, inFlight, pAlive, dAlive>>

AbortFailedSession(s) ==
    /\ \/ (phase[s] = "PREFILLING" /\ pOwner[s] \notin pAlive)
       \/ (phase[s] = "HANDOFF" /\ pOwner[s] \notin pAlive /\ dPages[s] < TotalPages)
       \/ (phase[s] = "DECODING" /\ dOwner[s] \notin dAlive)
    /\ phase' = [phase EXCEPT ![s] = "IDLE"]
    /\ pOwner' = [pOwner EXCEPT ![s] = 0]
    /\ dOwner' = [dOwner EXCEPT ![s] = 0]
    /\ pPages' = [pPages EXCEPT ![s] = 0]
    /\ dPages' = [dPages EXCEPT ![s] = 0]
    /\ inFlight' = [inFlight EXCEPT ![s] = 0]
    /\ UNCHANGED <<pAlive, dAlive>>

CrashPrefill(p) ==
    /\ p \in pAlive
    /\ pAlive' = pAlive \ {p}
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, dPages, inFlight, dAlive>>

CrashDecode(d) ==
    /\ d \in dAlive
    /\ dAlive' = dAlive \ {d}
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, dPages, inFlight, pAlive>>

RecoverPrefill(p) ==
    /\ p \in PrefillNodes \ pAlive
    /\ pAlive' = pAlive \cup {p}
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, dPages, inFlight, dAlive>>

RecoverDecode(d) ==
    /\ d \in DecodeNodes \ dAlive
    /\ dAlive' = dAlive \cup {d}
    /\ UNCHANGED <<phase, pOwner, dOwner, pPages, dPages, inFlight, pAlive>>

IdleStep ==
    UNCHANGED vars

Next ==
    \/ \E s \in Sessions, p \in PrefillNodes : StartPrefill(s, p)
    \/ \E s \in Sessions : PrefillProducePage(s)
    \/ \E s \in Sessions, d \in DecodeNodes : BeginHandoff(s, d)
    \/ \E s \in Sessions : SendKvChunk(s)
    \/ \E s \in Sessions : AckKvChunk(s)
    \/ \E s \in Sessions : CommitHandoff(s)
    \/ \E s \in Sessions, d2 \in DecodeNodes : RerouteHandoff(s, d2)
    \/ \E s \in Sessions : FinishDecode(s)
    \/ \E s \in Sessions : RecycleSession(s)
    \/ \E s \in Sessions : AbortFailedSession(s)
    \/ \E p \in PrefillNodes : CrashPrefill(p)
    \/ \E d \in DecodeNodes : CrashDecode(d)
    \/ \E p \in PrefillNodes : RecoverPrefill(p)
    \/ \E d \in DecodeNodes : RecoverDecode(d)
    \/ IdleStep

Spec == Init /\ [][Next]_vars

InvTypeOK ==
    /\ phase \in [Sessions -> Phases]
    /\ pOwner \in [Sessions -> ({0} \cup PrefillNodes)]
    /\ dOwner \in [Sessions -> ({0} \cup DecodeNodes)]
    /\ pPages \in [Sessions -> 0..TotalPages]
    /\ dPages \in [Sessions -> 0..TotalPages]
    /\ inFlight \in [Sessions -> 0..TotalPages]
    /\ pAlive \subseteq PrefillNodes
    /\ dAlive \subseteq DecodeNodes

InvNoOrphanSession ==
    \A s \in Sessions :
        /\ (phase[s] \in {"IDLE", "DONE"} =>
                pOwner[s] = 0 /\ dOwner[s] = 0 /\ pPages[s] = 0 /\ dPages[s] = 0 /\ inFlight[s] = 0)
        /\ (phase[s] = "PREFILLING" => pOwner[s] \in PrefillNodes)
        /\ (phase[s] = "HANDOFF" => pOwner[s] \in PrefillNodes /\ dOwner[s] \in DecodeNodes)
        /\ (phase[s] = "DECODING" => dOwner[s] \in DecodeNodes)

InvZeroKvPageLoss ==
    \A s \in Sessions :
        /\ (phase[s] = "HANDOFF" => pPages[s] = TotalPages /\ dPages[s] <= TotalPages)
        /\ (phase[s] = "DECODING" => dPages[s] = TotalPages)

InvSingleActiveOwner ==
    \A s \in Sessions :
        /\ (phase[s] = "PREFILLING" => dOwner[s] = 0 /\ dPages[s] = 0 /\ inFlight[s] = 0)
        /\ (phase[s] = "DECODING" => pOwner[s] = 0 /\ pPages[s] = 0 /\ inFlight[s] = 0)

InvPoolCapacityBounded ==
    /\ \A p \in PrefillNodes : SumForNode(Sessions, pOwner, pPages, p) <= MaxPoolPages
    /\ \A d \in DecodeNodes : SumForNode(Sessions, dOwner, dPages, d) <= MaxPoolPages

InvHandoffMonotonicSafety ==
    \A s \in Sessions :
        /\ (phase[s] = "HANDOFF" => dPages[s] + inFlight[s] <= TotalPages /\ dPages[s] <= pPages[s])
        /\ (phase[s] /= "HANDOFF" => inFlight[s] = 0)

====
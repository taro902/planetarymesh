---- MODULE LoopixCoverTrafficLiveness ----
EXTENDS Naturals

CONSTANTS MaxQueue, MaxMixCap, MaxReal, MaxLoops

VARIABLES realQueue, mixReal, mixChaff, deliveredReal, loopsInFlight, loopsReturned, mixAlive

vars == <<realQueue, mixReal, mixChaff, deliveredReal, loopsInFlight, loopsReturned, mixAlive>>

Init ==
    /\ realQueue = 0
    /\ mixReal = 0
    /\ mixChaff = 0
    /\ deliveredReal = 0
    /\ loopsInFlight = 0
    /\ loopsReturned = 0
    /\ mixAlive = TRUE

EnqueueReal ==
    /\ realQueue + mixReal + deliveredReal < MaxReal
    /\ realQueue < MaxQueue
    /\ realQueue' = realQueue + 1
    /\ UNCHANGED <<mixReal, mixChaff, deliveredReal, loopsInFlight, loopsReturned, mixAlive>>

SendRealToMix ==
    /\ mixAlive = TRUE
    /\ realQueue > 0
    /\ mixReal + mixChaff < MaxMixCap
    /\ realQueue' = realQueue - 1
    /\ mixReal' = mixReal + 1
    /\ UNCHANGED <<mixChaff, deliveredReal, loopsInFlight, loopsReturned, mixAlive>>

SendLoopChaffToMix ==
    /\ mixAlive = TRUE
    /\ loopsInFlight + loopsReturned < MaxLoops
    /\ mixReal + mixChaff < MaxMixCap
    /\ mixChaff' = mixChaff + 1
    /\ loopsInFlight' = loopsInFlight + 1
    /\ UNCHANGED <<realQueue, mixReal, deliveredReal, loopsReturned, mixAlive>>

MixForwardReal ==
    /\ mixAlive = TRUE
    /\ mixReal > 0
    /\ deliveredReal < MaxReal
    /\ mixReal' = mixReal - 1
    /\ deliveredReal' = deliveredReal + 1
    /\ UNCHANGED <<realQueue, mixChaff, loopsInFlight, loopsReturned, mixAlive>>

MixForwardLoopChaff ==
    /\ mixAlive = TRUE
    /\ mixChaff > 0
    /\ loopsInFlight > 0
    /\ loopsReturned < MaxLoops
    /\ mixChaff' = mixChaff - 1
    /\ loopsInFlight' = loopsInFlight - 1
    /\ loopsReturned' = loopsReturned + 1
    /\ UNCHANGED <<realQueue, mixReal, deliveredReal, mixAlive>>

MixCrashAndDrainToRetry ==
    /\ mixAlive = TRUE
    /\ realQueue' = realQueue + mixReal
    /\ mixReal' = 0
    /\ mixChaff' = 0
    /\ loopsInFlight' = loopsInFlight - mixChaff
    /\ mixAlive' = FALSE
    /\ UNCHANGED <<deliveredReal, loopsReturned>>

MixRecover ==
    /\ mixAlive = FALSE
    /\ mixAlive' = TRUE
    /\ UNCHANGED <<realQueue, mixReal, mixChaff, deliveredReal, loopsInFlight, loopsReturned>>

ResetEpoch ==
    /\ mixAlive = TRUE
    /\ realQueue = 0
    /\ mixReal = 0
    /\ mixChaff = 0
    /\ (deliveredReal = MaxReal \/ loopsReturned = MaxLoops)
    /\ deliveredReal' = 0
    /\ loopsInFlight' = 0
    /\ loopsReturned' = 0
    /\ UNCHANGED <<realQueue, mixReal, mixChaff, mixAlive>>

IdleStep ==
    UNCHANGED vars

Next ==
    \/ EnqueueReal
    \/ SendRealToMix
    \/ SendLoopChaffToMix
    \/ MixForwardReal
    \/ MixForwardLoopChaff
    \/ MixCrashAndDrainToRetry
    \/ MixRecover
    \/ ResetEpoch
    \/ IdleStep

Spec == Init /\ [][Next]_vars

InvTypeOK ==
    /\ realQueue \in 0..MaxQueue
    /\ mixReal \in 0..MaxMixCap
    /\ mixChaff \in 0..MaxMixCap
    /\ deliveredReal \in 0..MaxReal
    /\ loopsInFlight \in 0..MaxLoops
    /\ loopsReturned \in 0..MaxLoops
    /\ mixAlive \in BOOLEAN

InvBufferCapacityBounded ==
    mixReal + mixChaff <= MaxMixCap

InvRealPacketConservation ==
    realQueue + mixReal + deliveredReal <= MaxReal

InvLoopCoverConservation ==
    loopsInFlight + loopsReturned <= MaxLoops

InvMixChaffMatchesLoops ==
    mixChaff <= loopsInFlight

====
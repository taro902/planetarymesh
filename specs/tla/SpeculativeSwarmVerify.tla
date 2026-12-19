---- MODULE SpeculativeSwarmVerify ----
EXTENDS Naturals

CONSTANTS MaxTokens, DraftK

VARIABLES committedLen, draftAlive, draftPending, fallbackSteps

vars == <<committedLen, draftAlive, draftPending, fallbackSteps>>

TypeOK ==
    /\ committedLen \in 0..MaxTokens
    /\ draftAlive \in BOOLEAN
    /\ draftPending \in 0..DraftK
    /\ fallbackSteps \in 0..MaxTokens

Init ==
    /\ committedLen = 0
    /\ draftAlive = TRUE
    /\ draftPending = 0
    /\ fallbackSteps = 0

EmitDraftBatch(k) ==
    /\ draftAlive = TRUE
    /\ draftPending = 0
    /\ committedLen < MaxTokens
    /\ k \in 1..DraftK
    /\ draftPending' = k
    /\ UNCHANGED <<committedLen, draftAlive, fallbackSteps>>

TargetVerifyBatch(accepted) ==
    /\ draftPending > 0
    /\ accepted \in 0..draftPending
    /\ LET gain == IF committedLen + accepted + 1 <= MaxTokens
                   THEN accepted + 1
                   ELSE MaxTokens - committedLen IN
       /\ committedLen' = committedLen + gain
       /\ draftPending' = 0
       /\ UNCHANGED <<draftAlive, fallbackSteps>>

WeibullDraftChurn ==
    /\ draftAlive = TRUE
    /\ committedLen < MaxTokens
    /\ draftAlive' = FALSE
    /\ draftPending' = 0
    /\ UNCHANGED <<committedLen, fallbackSteps>>

FallbackDirectTarget ==
    /\ draftAlive = FALSE
    /\ draftPending = 0
    /\ committedLen < MaxTokens
    /\ committedLen' = committedLen + 1
    /\ fallbackSteps' = fallbackSteps + 1
    /\ UNCHANGED <<draftAlive, draftPending>>

DoneStutter ==
    /\ committedLen = MaxTokens
    /\ draftPending = 0
    /\ UNCHANGED vars

Next ==
    \/ \E k \in 1..DraftK : EmitDraftBatch(k)
    \/ \E a \in 0..DraftK : TargetVerifyBatch(a)
    \/ WeibullDraftChurn
    \/ FallbackDirectTarget
    \/ DoneStutter

Spec == Init /\ [][Next]_vars

BoundsSafe ==
    committedLen <= MaxTokens /\ draftPending <= DraftK

ChurnFallbackSafe ==
    (~draftAlive) => (draftPending = 0)

====
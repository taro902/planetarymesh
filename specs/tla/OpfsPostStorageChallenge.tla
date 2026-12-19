---- MODULE OpfsPostStorageChallenge ----
EXTENDS Integers, FiniteSets

CONSTANTS PEERS, HONEST_PEER, LAZY_PEER, MAX_EPOCH

VARIABLES
    epoch,
    vrfIssued,
    peerStatus,
    reputation,
    verifiedEpochs,
    forgedAccepted,
    lrcRepairTriggered

vars == <<
    epoch,
    vrfIssued,
    peerStatus,
    reputation,
    verifiedEpochs,
    forgedAccepted,
    lrcRepairTriggered
>>

StatusSet == {"Idle", "Pending", "Verified", "Slashed"}

TypeOK ==
    /\ epoch \in 0..MAX_EPOCH
    /\ vrfIssued \in BOOLEAN
    /\ peerStatus \in [PEERS -> StatusSet]
    /\ reputation \in [PEERS -> 0..100]
    /\ verifiedEpochs \in [PEERS -> 0..MAX_EPOCH]
    /\ forgedAccepted \in BOOLEAN
    /\ lrcRepairTriggered \in BOOLEAN

Init ==
    /\ epoch = 0
    /\ vrfIssued = FALSE
    /\ peerStatus = [p \in PEERS |-> "Idle"]
    /\ reputation = [p \in PEERS |-> 75]
    /\ verifiedEpochs = [p \in PEERS |-> 0]
    /\ forgedAccepted = FALSE
    /\ lrcRepairTriggered = FALSE

IssueVrfChallenge ==
    /\ epoch < MAX_EPOCH
    /\ vrfIssued = FALSE
    /\ vrfIssued' = TRUE
    /\ peerStatus' = [p \in PEERS |->
        IF peerStatus[p] = "Slashed" THEN "Slashed" ELSE "Pending"]
    /\ UNCHANGED <<epoch, reputation, verifiedEpochs, forgedAccepted, lrcRepairTriggered>>

SubmitValidHonestPost(p) ==
    /\ vrfIssued = TRUE
    /\ p = HONEST_PEER
    /\ peerStatus[p] = "Pending"
    /\ peerStatus' = [peerStatus EXCEPT ![p] = "Verified"]
    /\ verifiedEpochs' = [verifiedEpochs EXCEPT ![p] = @ + 1]
    /\ reputation' = [reputation EXCEPT ![p] = IF @ < 100 THEN @ + 1 ELSE 100]
    /\ UNCHANGED <<epoch, vrfIssued, forgedAccepted, lrcRepairTriggered>>

SlashOnMissingOrTimeout(p) ==
    /\ vrfIssued = TRUE
    /\ peerStatus[p] = "Pending"
    /\ peerStatus' = [peerStatus EXCEPT ![p] = "Slashed"]
    /\ reputation' = [reputation EXCEPT ![p] = 0]
    /\ lrcRepairTriggered' = TRUE
    /\ UNCHANGED <<epoch, vrfIssued, verifiedEpochs, forgedAccepted>>

AdvanceEpoch ==
    /\ vrfIssued = TRUE
    /\ epoch < MAX_EPOCH
    /\ \A p \in PEERS : peerStatus[p] \in {"Verified", "Slashed"}
    /\ epoch' = epoch + 1
    /\ vrfIssued' = FALSE
    /\ peerStatus' = [p \in PEERS |->
        IF peerStatus[p] = "Slashed" THEN "Slashed" ELSE "Idle"]
    /\ UNCHANGED <<reputation, verifiedEpochs, forgedAccepted, lrcRepairTriggered>>

Terminated ==
    /\ epoch = MAX_EPOCH
    /\ UNCHANGED vars

Next ==
    \/ IssueVrfChallenge
    \/ \E p \in PEERS : SubmitValidHonestPost(p)
    \/ \E p \in PEERS : SlashOnMissingOrTimeout(p)
    \/ AdvanceEpoch
    \/ Terminated

Spec == Init /\ [][Next]_vars

InvNoForgedPostAccepted ==
    /\ forgedAccepted = FALSE
    /\ peerStatus[LAZY_PEER] # "Verified"

InvSlashedCannotBeVerified ==
    \A p \in PEERS : (reputation[p] = 0) => (peerStatus[p] = "Slashed")

InvSlashedTriggersLrcRepair ==
    (\E p \in PEERS : peerStatus[p] = "Slashed") => (lrcRepairTriggered = TRUE)

InvReputationCliffSlash ==
    \A p \in PEERS : (peerStatus[p] = "Slashed") => (reputation[p] = 0)

InvEpochBounded ==
    /\ epoch <= MAX_EPOCH
    /\ \A p \in PEERS : verifiedEpochs[p] <= MAX_EPOCH

====
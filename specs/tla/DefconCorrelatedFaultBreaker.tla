---- MODULE DefconCorrelatedFaultBreaker ----
EXTENDS Naturals

CONSTANTS ActivePeers

ASSUME ActivePeers = 100

VARIABLES
  failedAudits,
  defcon,
  auditRatePct,
  canaryRatePct,
  rolledBackCut

vars == <<failedAudits, defcon, auditRatePct, canaryRatePct, rolledBackCut>>

TypeOK ==
  /\ failedAudits \in 0..10
  /\ defcon \in {"NORMAL", "ELEVATED_AUDIT"}
  /\ auditRatePct \in {2, 25}
  /\ canaryRatePct \in {3, 10}
  /\ rolledBackCut \in BOOLEAN

Init ==
  /\ failedAudits = 0
  /\ defcon = "NORMAL"
  /\ auditRatePct = 2
  /\ canaryRatePct = 3
  /\ rolledBackCut = FALSE

ObserveAuditFailure ==
  /\ failedAudits < 10
  /\ LET nextFail == failedAudits + 1 IN
     /\ failedAudits' = nextFail
     /\ IF nextFail * 100 > 2 * ActivePeers
        THEN /\ defcon' = "ELEVATED_AUDIT"
             /\ auditRatePct' = 25
             /\ canaryRatePct' = 10
             /\ rolledBackCut' = TRUE
        ELSE /\ UNCHANGED <<defcon, auditRatePct, canaryRatePct, rolledBackCut>>

ClearWindowRecover ==
  /\ defcon = "ELEVATED_AUDIT"
  /\ failedAudits' = 0
  /\ defcon' = "NORMAL"
  /\ auditRatePct' = 2
  /\ canaryRatePct' = 3
  /\ rolledBackCut' = FALSE

Next ==
  \/ ObserveAuditFailure
  \/ ClearWindowRecover

Spec == Init /\ [][Next]_vars

BreakerTriggersAboveTwoPct ==
  (failedAudits * 100 > 2 * ActivePeers) =>
    (defcon = "ELEVATED_AUDIT" /\ auditRatePct = 25 /\ canaryRatePct = 10 /\ rolledBackCut = TRUE)

NormalRatesConsistent ==
  (defcon = "NORMAL") => (auditRatePct = 2 /\ canaryRatePct = 3)

====
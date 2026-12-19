---- MODULE NatTraversalEscalationMachine ----
EXTENDS Naturals

CONSTANTS NatPairTypes

NatStates == {
  "IDLE", "STUN_PROBE", "LAN_DIRECT", "DIRECT_PUNCH",
  "PORT_PREDICT", "RELAY_SELECT", "ACTIVE_DIRECT",
  "ACTIVE_RELAYED", "DEAD"
}

VARIABLES
  fsm,
  pairKind,
  samePublicIp,
  rlncEnabled

vars == <<fsm, pairKind, samePublicIp, rlncEnabled>>

TypeOK ==
  /\ fsm \in NatStates
  /\ pairKind \in NatPairTypes
  /\ samePublicIp \in BOOLEAN
  /\ rlncEnabled \in BOOLEAN

Init ==
  /\ fsm = "IDLE"
  /\ pairKind \in NatPairTypes
  /\ samePublicIp \in BOOLEAN
  /\ rlncEnabled = FALSE

StartStun ==
  /\ fsm = "IDLE"
  /\ fsm' = "STUN_PROBE"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

RouteLanHairpinBypass ==
  /\ fsm = "STUN_PROBE"
  /\ samePublicIp = TRUE
  /\ fsm' = "LAN_DIRECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

RouteDirectPunch ==
  /\ fsm = "STUN_PROBE"
  /\ samePublicIp = FALSE
  /\ pairKind \in {"CONE_CONE", "CONE_EDMLIN"}
  /\ fsm' = "DIRECT_PUNCH"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

BypassToRelay ==
  /\ fsm = "STUN_PROBE"
  /\ samePublicIp = FALSE
  /\ pairKind = "BOTH_CGNAT"
  /\ fsm' = "RELAY_SELECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

LanSuccess ==
  /\ fsm = "LAN_DIRECT"
  /\ fsm' = "ACTIVE_DIRECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

DirectPunchSuccess ==
  /\ fsm = "DIRECT_PUNCH"
  /\ fsm' = "ACTIVE_DIRECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

DirectPunchToPortPredict ==
  /\ fsm = "DIRECT_PUNCH"
  /\ pairKind = "CONE_EDMLIN"
  /\ fsm' = "PORT_PREDICT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

DirectPunchToRelay ==
  /\ fsm = "DIRECT_PUNCH"
  /\ fsm' = "RELAY_SELECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

PortPredictSuccess ==
  /\ fsm = "PORT_PREDICT"
  /\ fsm' = "ACTIVE_DIRECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

PortPredictTimeout ==
  /\ fsm = "PORT_PREDICT"
  /\ fsm' = "RELAY_SELECT"
  /\ UNCHANGED <<pairKind, samePublicIp, rlncEnabled>>

RelayEstablished ==
  /\ fsm = "RELAY_SELECT"
  /\ fsm' = "ACTIVE_RELAYED"
  /\ rlncEnabled' = TRUE
  /\ UNCHANGED <<pairKind, samePublicIp>>

HeartbeatLoss ==
  /\ fsm \in {"ACTIVE_DIRECT", "ACTIVE_RELAYED"}
  /\ fsm' = "DEAD"
  /\ rlncEnabled' = FALSE
  /\ UNCHANGED <<pairKind, samePublicIp>>

Next ==
  \/ StartStun
  \/ RouteLanHairpinBypass
  \/ RouteDirectPunch
  \/ BypassToRelay
  \/ LanSuccess
  \/ DirectPunchSuccess
  \/ DirectPunchToPortPredict
  \/ DirectPunchToRelay
  \/ PortPredictSuccess
  \/ PortPredictTimeout
  \/ RelayEstablished
  \/ HeartbeatLoss
  \/ (fsm = "DEAD" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

RelayedAlwaysUsesRlnc ==
  (fsm = "ACTIVE_RELAYED") => (rlncEnabled = TRUE)

NoDeadlockBeforeDeath ==
  (fsm # "DEAD") => ENABLED Next

EventuallyConnectedOrDead ==
  (fsm = "STUN_PROBE") ~> (fsm \in {"ACTIVE_DIRECT", "ACTIVE_RELAYED", "DEAD"})

====
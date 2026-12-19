---- MODULE LazyTwoLevelBisectionGame ----
EXTENDS Naturals

CONSTANTS MaxRounds

ASSUME MaxRounds = 6

States == {
  "COMMITTED", "DISPUTE_WINDOW", "BISECT_MACRO",
  "BISECT_MICRO", "WAIT_WITNESS", "ADJUDICATE",
  "PROVER_SLASHED", "CHALLENGER_SLASHED", "TIMEOUT_SLASH"
}

TerminalStates == {"PROVER_SLASHED", "CHALLENGER_SLASHED", "TIMEOUT_SLASH"}

VARIABLES
  state,
  round,
  spanWidth,
  happyPathHashes

vars == <<state, round, spanWidth, happyPathHashes>>

TypeOK ==
  /\ state \in States
  /\ round \in 0..MaxRounds
  /\ spanWidth \in {1, 16, 256, 4096, 65536, 1048576, 16777216}
  /\ happyPathHashes \in {0, 1}

Init ==
  /\ state = "COMMITTED"
  /\ round = 0
  /\ spanWidth = 16777216
  /\ happyPathHashes = 0

EnterDisputeWindow ==
  /\ state = "COMMITTED"
  /\ state' = "DISPUTE_WINDOW"
  /\ UNCHANGED <<round, spanWidth, happyPathHashes>>

OpenDispute ==
  /\ state = "DISPUTE_WINDOW"
  /\ state' = "BISECT_MACRO"
  /\ round' = 0
  /\ spanWidth' = 16777216
  /\ UNCHANGED happyPathHashes

StepMacroBisect ==
  /\ state = "BISECT_MACRO"
  /\ round < 3
  /\ spanWidth >= 16
  /\ round' = round + 1
  /\ spanWidth' = spanWidth \div 16
  /\ state' = IF round + 1 = 3 THEN "BISECT_MICRO" ELSE "BISECT_MACRO"
  /\ UNCHANGED happyPathHashes

StepMicroBisect ==
  /\ state = "BISECT_MICRO"
  /\ round >= 3 /\ round < MaxRounds
  /\ spanWidth >= 16
  /\ round' = round + 1
  /\ spanWidth' = spanWidth \div 16
  /\ state' = IF round + 1 = MaxRounds THEN "WAIT_WITNESS" ELSE "BISECT_MICRO"
  /\ UNCHANGED happyPathHashes

SubmitWitness ==
  /\ state = "WAIT_WITNESS"
  /\ spanWidth = 1
  /\ state' = "ADJUDICATE"
  /\ UNCHANGED <<round, spanWidth, happyPathHashes>>

AdjudicateProverFault ==
  /\ state = "ADJUDICATE"
  /\ state' = "PROVER_SLASHED"
  /\ UNCHANGED <<round, spanWidth, happyPathHashes>>

AdjudicateChallengerGrief ==
  /\ state = "ADJUDICATE"
  /\ state' = "CHALLENGER_SLASHED"
  /\ UNCHANGED <<round, spanWidth, happyPathHashes>>

TimeoutForfeit ==
  /\ state \in {"BISECT_MACRO", "BISECT_MICRO", "WAIT_WITNESS"}
  /\ state' = "TIMEOUT_SLASH"
  /\ UNCHANGED <<round, spanWidth, happyPathHashes>>

Next ==
  \/ EnterDisputeWindow
  \/ OpenDispute
  \/ StepMacroBisect
  \/ StepMicroBisect
  \/ SubmitWitness
  \/ AdjudicateProverFault
  \/ AdjudicateChallengerGrief
  \/ TimeoutForfeit
  \/ (state \in TerminalStates /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

ZeroHappyPathTraceOverhead ==
  (state \in {"COMMITTED", "DISPUTE_WINDOW"}) => (happyPathHashes = 0)

ExactSingleInstructionAtBase ==
  (state \in {"WAIT_WITNESS", "ADJUDICATE"}) => (spanWidth = 1 /\ round = MaxRounds)

EventualDisputeTermination ==
  (state = "BISECT_MACRO") ~> (state \in TerminalStates)

====
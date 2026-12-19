---- MODULE BftCommitteeControlPlane ----
EXTENDS Naturals, FiniteSets

CONSTANTS Nodes, Byzantine, Epochs, Values

ASSUME IsFiniteSet(Nodes) /\ Byzantine \subseteq Nodes
ASSUME 3 * Cardinality(Byzantine) < Cardinality(Nodes)

QuorumSize == (2 * Cardinality(Nodes)) \div 3 + 1
Honest == Nodes \ Byzantine

VARIABLES
  epoch,
  votes,
  committed,
  slashed

vars == <<epoch, votes, committed, slashed>>

TypeOK ==
  /\ epoch \in Epochs
  /\ votes \in [Epochs -> SUBSET (Nodes \X Values)]
  /\ committed \in [Epochs -> SUBSET Values]
  /\ slashed \subseteq Nodes

Init ==
  /\ epoch = 1
  /\ votes = [e \in Epochs |-> {}]
  /\ committed = [e \in Epochs |-> {}]
  /\ slashed = {}

HonestVote(n, v) ==
  /\ n \in Honest \ slashed
  /\ v \in Values
  /\ \A v2 \in Values : <<n, v2>> \notin votes[epoch]
  /\ votes' = [votes EXCEPT ![epoch] = @ \cup {<<n, v>>}]
  /\ UNCHANGED <<epoch, committed, slashed>>

ByzantineVote(n, v) ==
  /\ n \in Byzantine \ slashed
  /\ v \in Values
  /\ votes' = [votes EXCEPT ![epoch] = @ \cup {<<n, v>>}]
  /\ UNCHANGED <<epoch, committed, slashed>>

DetectEquivocation(n) ==
  /\ n \in Nodes \ slashed
  /\ \E v1, v2 \in Values : v1 # v2 /\ <<n, v1>> \in votes[epoch] /\ <<n, v2>> \in votes[epoch]
  /\ slashed' = slashed \cup {n}
  /\ UNCHANGED <<epoch, votes, committed>>

CommitValue(v) ==
  /\ v \in Values
  /\ Cardinality({n \in Nodes : <<n, v>> \in votes[epoch]}) >= QuorumSize
  /\ committed' = [committed EXCEPT ![epoch] = @ \cup {v}]
  /\ UNCHANGED <<epoch, votes, slashed>>

AdvanceEpoch ==
  /\ committed[epoch] # {}
  /\ epoch + 1 \in Epochs
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<votes, committed, slashed>>

Next ==
  \/ \E n \in Honest, v \in Values : HonestVote(n, v)
  \/ \E n \in Byzantine, v \in Values : ByzantineVote(n, v)
  \/ \E n \in Nodes : DetectEquivocation(n)
  \/ \E v \in Values : CommitValue(v)
  \/ AdvanceEpoch
  \/ (committed[epoch] # {} /\ epoch + 1 \notin Epochs /\ UNCHANGED vars)
  \/ (committed[epoch] = {} /\ (\A n \in Honest \ slashed : \E v \in Values : <<n, v>> \in votes[epoch]) /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

NoSplitBrainSafety ==
  \A e \in Epochs : Cardinality(committed[e]) <= 1

HonestNeverSlashed ==
  slashed \cap Honest = {}

====
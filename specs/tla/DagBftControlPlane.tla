---- MODULE DagBftControlPlane ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Nodes, Honest, Byzantine, Quorum, MaxWave

VARIABLES dag, committed, nextWave

vars == <<dag, committed, nextWave>>

LeaderOf(w) == (w % Cardinality(Nodes)) + 1

AnchorRound(w) == 2 * w

VoteRound(w) == 2 * w + 1

HasVertex(r, a) == \E v \in dag : v.round = r /\ v.author = a

AnchorVotes(w) ==
    {v.author : v \in {x \in dag : x.round = VoteRound(w) /\ x.votesAnchor = TRUE}}

IsPrefix(s1, s2) ==
    Len(s1) <= Len(s2) /\ \A i \in 1..Len(s1) : s1[i] = s2[i]

TypeOK ==
    /\ dag \subseteq [round : 0..(2 * MaxWave + 1), author : Nodes, votesAnchor : BOOLEAN]
    /\ committed \in [Honest -> Seq(0..MaxWave)]
    /\ nextWave \in [Honest -> 0..(MaxWave + 1)]

Init ==
    /\ dag = {}
    /\ committed = [n \in Honest |-> <<>>]
    /\ nextWave = [n \in Honest |-> 0]

HonestProposeAnchor(w) ==
    /\ w <= MaxWave
    /\ LeaderOf(w) \in Honest
    /\ ~HasVertex(AnchorRound(w), LeaderOf(w))
    /\ dag' = dag \cup {[round |-> AnchorRound(w), author |-> LeaderOf(w), votesAnchor |-> FALSE]}
    /\ UNCHANGED <<committed, nextWave>>

ByzantineProposeAnchor(w) ==
    /\ w <= MaxWave
    /\ LeaderOf(w) \in Byzantine
    /\ ~HasVertex(AnchorRound(w), LeaderOf(w))
    /\ dag' = dag \cup {[round |-> AnchorRound(w), author |-> LeaderOf(w), votesAnchor |-> FALSE]}
    /\ UNCHANGED <<committed, nextWave>>

CastVote(w, n, vote) ==
    /\ w <= MaxWave
    /\ n \in Nodes
    /\ ~HasVertex(VoteRound(w), n)
    /\ (vote = TRUE) => HasVertex(AnchorRound(w), LeaderOf(w))
    /\ dag' = dag \cup {[round |-> VoteRound(w), author |-> n, votesAnchor |-> vote]}
    /\ UNCHANGED <<committed, nextWave>>

HonestCommitWave(n) ==
    /\ n \in Honest
    /\ nextWave[n] <= MaxWave
    /\ LET w == nextWave[n] IN
       /\ HasVertex(AnchorRound(w), LeaderOf(w))
       /\ Cardinality(AnchorVotes(w)) >= Quorum
       /\ committed' = [committed EXCEPT ![n] = Append(@, w)]
       /\ nextWave' = [nextWave EXCEPT ![n] = w + 1]
       /\ UNCHANGED dag

HonestSkipWave(n) ==
    /\ n \in Honest
    /\ nextWave[n] <= MaxWave
    /\ LET w == nextWave[n] IN
       /\ \A m \in Nodes : HasVertex(VoteRound(w), m)
       /\ Cardinality(AnchorVotes(w)) < Quorum
       /\ nextWave' = [nextWave EXCEPT ![n] = w + 1]
       /\ UNCHANGED <<dag, committed>>

DoneStutter ==
    /\ \A n \in Honest : nextWave[n] > MaxWave
    /\ UNCHANGED vars

Next ==
    \/ \E w \in 0..MaxWave : HonestProposeAnchor(w)
    \/ \E w \in 0..MaxWave : ByzantineProposeAnchor(w)
    \/ \E w \in 0..MaxWave, n \in Nodes, b \in BOOLEAN : CastVote(w, n, b)
    \/ \E n \in Honest : HonestCommitWave(n)
    \/ \E n \in Honest : HonestSkipWave(n)
    \/ DoneStutter

Spec == Init /\ [][Next]_vars

Agreement ==
    \A n1, n2 \in Honest :
        IsPrefix(committed[n1], committed[n2]) \/ IsPrefix(committed[n2], committed[n1])

NoDoubleCommit ==
    \A n \in Honest :
        \A i, j \in 1..Len(committed[n]) : (i # j) => (committed[n][i] # committed[n][j])

====
---- MODULE StreamingFedNovaDiLoCo ----
EXTENDS Naturals, FiniteSets

CONSTANTS Clusters, MaxStaleness, NumShards, MaxOuterEpoch

ASSUME IsFiniteSet(Clusters) /\ MaxStaleness = 4 /\ NumShards = 8

Shards == 0..(NumShards - 1)

VARIABLES
  outerEpoch,
  clusterEpoch,
  localSteps,
  syncedShards,
  maxAcceptedLag,
  rejectedStale

vars == <<outerEpoch, clusterEpoch, localSteps, syncedShards, maxAcceptedLag, rejectedStale>>

TypeOK ==
  /\ outerEpoch \in 0..MaxOuterEpoch
  /\ clusterEpoch \in [Clusters -> 0..MaxOuterEpoch]
  /\ localSteps \in [Clusters -> 0..250]
  /\ syncedShards \subseteq Shards
  /\ maxAcceptedLag \in 0..MaxOuterEpoch
  /\ rejectedStale \in Nat

Init ==
  /\ outerEpoch = 0
  /\ clusterEpoch = [c \in Clusters |-> 0]
  /\ localSteps = [c \in Clusters |-> 0]
  /\ syncedShards = {}
  /\ maxAcceptedLag = 0
  /\ rejectedStale = 0

RunInnerStep(c, h) ==
  /\ c \in Clusters
  /\ h \in {40, 250}
  /\ localSteps[c] = 0
  /\ localSteps' = [localSteps EXCEPT ![c] = h]
  /\ UNCHANGED <<outerEpoch, clusterEpoch, syncedShards, maxAcceptedLag, rejectedStale>>

StreamAcceptShard(c, s) ==
  /\ c \in Clusters
  /\ s \in Shards \ syncedShards
  /\ localSteps[c] > 0
  /\ outerEpoch >= clusterEpoch[c]
  /\ LET lag == outerEpoch - clusterEpoch[c] IN
     /\ lag <= MaxStaleness
     /\ syncedShards' = syncedShards \cup {s}
     /\ maxAcceptedLag' = IF lag > maxAcceptedLag THEN lag ELSE maxAcceptedLag
  /\ UNCHANGED <<outerEpoch, clusterEpoch, localSteps, rejectedStale>>

SyncClusterWeights(c) ==
  /\ c \in Clusters
  /\ clusterEpoch[c] < outerEpoch
  /\ clusterEpoch' = [clusterEpoch EXCEPT ![c] = outerEpoch]
  /\ localSteps' = [localSteps EXCEPT ![c] = 0]
  /\ UNCHANGED <<outerEpoch, syncedShards, maxAcceptedLag, rejectedStale>>

RejectStaleCluster(c) ==
  /\ c \in Clusters
  /\ outerEpoch > clusterEpoch[c] + MaxStaleness
  /\ clusterEpoch' = [clusterEpoch EXCEPT ![c] = outerEpoch]
  /\ localSteps' = [localSteps EXCEPT ![c] = 0]
  /\ rejectedStale' = rejectedStale + 1
  /\ UNCHANGED <<outerEpoch, syncedShards, maxAcceptedLag>>

CommitOuterEpoch ==
  /\ syncedShards = Shards
  /\ outerEpoch < MaxOuterEpoch
  /\ outerEpoch' = outerEpoch + 1
  /\ syncedShards' = {}
  /\ localSteps' = [c \in Clusters |-> 0]
  /\ UNCHANGED <<clusterEpoch, maxAcceptedLag, rejectedStale>>

DoneOuter ==
  /\ syncedShards = Shards
  /\ outerEpoch = MaxOuterEpoch
  /\ UNCHANGED vars

Next ==
  \/ \E c \in Clusters, h \in {40, 250} : RunInnerStep(c, h)
  \/ \E c \in Clusters, s \in Shards : StreamAcceptShard(c, s)
  \/ \E c \in Clusters : SyncClusterWeights(c)
  \/ \E c \in Clusters : RejectStaleCluster(c)
  \/ CommitOuterEpoch
  \/ DoneOuter

Spec == Init /\ [][Next]_vars

ShardCountBounded ==
  Cardinality(syncedShards) <= NumShards

NoFutureClusterEpoch ==
  \A c \in Clusters : clusterEpoch[c] <= outerEpoch

StalenessBoundRespected ==
  maxAcceptedLag <= MaxStaleness

====
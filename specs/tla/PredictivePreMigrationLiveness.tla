---- MODULE PredictivePreMigrationLiveness ----
EXTENDS Integers, FiniteSets

CONSTANTS Nodes, Shards, MaxMigrations

VARIABLES
    nodeState,
    pressure,
    shardOwner,
    migTarget,
    tMigrate,
    tWarn,
    migratedTotal

vars == <<nodeState, pressure, shardOwner, migTarget, tMigrate, tWarn, migratedTotal>>

States == {"Healthy", "Warned", "Migrating", "Shutdown"}
PressureLevels == {30, 70, 90}

Init ==
    /\ nodeState = [n \in Nodes |-> "Healthy"]
    /\ pressure = [n \in Nodes |-> 30]
    /\ shardOwner = [s \in Shards |-> IF s = 0 THEN 0 ELSE 1]
    /\ migTarget = [s \in Shards |-> -1]
    /\ tMigrate = [s \in Shards |-> 0]
    /\ tWarn = [n \in Nodes |-> 3]
    /\ migratedTotal = 0

TriggerThermalWarning(n) ==
    /\ nodeState[n] = "Healthy"
    /\ \A s \in Shards : migTarget[s] # n
    /\ \E m \in Nodes : m # n /\ nodeState[m] = "Healthy"
    /\ nodeState' = [nodeState EXCEPT ![n] = "Warned"]
    /\ pressure' = [pressure EXCEPT ![n] = 70]
    /\ tWarn' = [tWarn EXCEPT ![n] = 3]
    /\ UNCHANGED <<shardOwner, migTarget, tMigrate, migratedTotal>>

StartPreMigration(s, dst) ==
    LET src == shardOwner[s] IN
    /\ nodeState[src] \in {"Warned", "Migrating"}
    /\ migTarget[s] = -1
    /\ tWarn[src] > 1
    /\ dst \in Nodes
    /\ dst # src
    /\ nodeState[dst] = "Healthy"
    /\ nodeState' = [nodeState EXCEPT ![src] = "Migrating"]
    /\ migTarget' = [migTarget EXCEPT ![s] = dst]
    /\ tMigrate' = [tMigrate EXCEPT ![s] = 1]
    /\ UNCHANGED <<pressure, shardOwner, tWarn, migratedTotal>>

CommitPreMigration(s) ==
    /\ migTarget[s] # -1
    /\ tMigrate[s] = 1
    /\ shardOwner' = [shardOwner EXCEPT ![s] = migTarget[s]]
    /\ migTarget' = [migTarget EXCEPT ![s] = -1]
    /\ tMigrate' = [tMigrate EXCEPT ![s] = 0]
    /\ migratedTotal' = IF migratedTotal < MaxMigrations THEN migratedTotal + 1 ELSE MaxMigrations
    /\ UNCHANGED <<nodeState, pressure, tWarn>>

ThermalShutdown(n) ==
    /\ nodeState[n] \in {"Warned", "Migrating"}
    /\ \A s \in Shards : shardOwner[s] # n /\ migTarget[s] # n
    /\ nodeState' = [nodeState EXCEPT ![n] = "Shutdown"]
    /\ pressure' = [pressure EXCEPT ![n] = 90]
    /\ tWarn' = [tWarn EXCEPT ![n] = 0]
    /\ UNCHANGED <<shardOwner, migTarget, tMigrate, migratedTotal>>

CooldownRecover(n) ==
    /\ nodeState[n] = "Shutdown"
    /\ nodeState' = [nodeState EXCEPT ![n] = "Healthy"]
    /\ pressure' = [pressure EXCEPT ![n] = 30]
    /\ tWarn' = [tWarn EXCEPT ![n] = 3]
    /\ UNCHANGED <<shardOwner, migTarget, tMigrate, migratedTotal>>

IdleStep ==
    UNCHANGED vars

Next ==
    \/ \E n \in Nodes : TriggerThermalWarning(n)
    \/ \E s \in Shards, dst \in Nodes : StartPreMigration(s, dst)
    \/ \E s \in Shards : CommitPreMigration(s)
    \/ \E n \in Nodes : ThermalShutdown(n)
    \/ \E n \in Nodes : CooldownRecover(n)
    \/ IdleStep

Spec == Init /\ [][Next]_vars

InvTypeOK ==
    /\ nodeState \in [Nodes -> States]
    /\ pressure \in [Nodes -> PressureLevels]
    /\ shardOwner \in [Shards -> Nodes]
    /\ migTarget \in [Shards -> Nodes \cup {-1}]
    /\ tMigrate \in [Shards -> {0, 1, 2}]
    /\ tWarn \in [Nodes -> {0, 1, 2, 3}]
    /\ migratedTotal \in 0..MaxMigrations

InvNoShardOnShutdownNode ==
    \A s \in Shards : nodeState[shardOwner[s]] # "Shutdown"

InvMigrationTargetHealthy ==
    \A s \in Shards :
        migTarget[s] # -1 => (nodeState[migTarget[s]] = "Healthy" /\ migTarget[s] # shardOwner[s])

InvMigrateBeforeShutdown ==
    \A s \in Shards :
        migTarget[s] # -1 => tMigrate[s] < tWarn[shardOwner[s]]

InvAtLeastOneHealthyNode ==
    \E n \in Nodes : nodeState[n] = "Healthy"

InvTotalShardConservation ==
    DOMAIN shardOwner = Shards /\ \A s \in Shards : shardOwner[s] \in Nodes

====
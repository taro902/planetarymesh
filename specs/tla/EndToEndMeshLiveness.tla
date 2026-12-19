---- MODULE EndToEndMeshLiveness ----
EXTENDS Naturals

CONSTANTS Jobs, MaxFrames

VARIABLES stage, slashed, proofReady, sabCommitted, forensicFrames, clMask

vars == <<stage, slashed, proofReady, sabCommitted, forensicFrames, clMask>>

Stages == {
    "IDLE",
    "RLN_ADMITTED",
    "MLA_EAGLE_DECODED",
    "MEGAKERNEL_EXEC",
    "LATTICEFOLD_PROVED",
    "LORA_PIR_UPDATED",
    "SAB_COMMITTED",
    "FORENSIC_RECORDED",
    "SLASHED"
}

StageRank(s) ==
    IF s = "IDLE" THEN 0
    ELSE IF s = "SLASHED" THEN 0
    ELSE IF s = "RLN_ADMITTED" THEN 1
    ELSE IF s = "MLA_EAGLE_DECODED" THEN 2
    ELSE IF s = "MEGAKERNEL_EXEC" THEN 3
    ELSE IF s = "LATTICEFOLD_PROVED" THEN 4
    ELSE IF s = "LORA_PIR_UPDATED" THEN 5
    ELSE IF s = "SAB_COMMITTED" THEN 6
    ELSE 7

Init ==
    /\ stage = [j \in Jobs |-> "IDLE"]
    /\ slashed = [j \in Jobs |-> FALSE]
    /\ proofReady = [j \in Jobs |-> FALSE]
    /\ sabCommitted = [j \in Jobs |-> FALSE]
    /\ forensicFrames = 0
    /\ clMask = [j \in Jobs |-> 0]

AdmitRln(j) ==
    /\ stage[j] = "IDLE"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "RLN_ADMITTED"]
    /\ clMask' = [clMask EXCEPT ![j] = 1]
    /\ UNCHANGED <<slashed, proofReady, sabCommitted, forensicFrames>>

DecodeMlaEagle(j) ==
    /\ stage[j] = "RLN_ADMITTED"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "MLA_EAGLE_DECODED"]
    /\ clMask' = [clMask EXCEPT ![j] = 3]
    /\ UNCHANGED <<slashed, proofReady, sabCommitted, forensicFrames>>

SlashAtRln(j) ==
    /\ stage[j] = "RLN_ADMITTED"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "SLASHED"]
    /\ slashed' = [slashed EXCEPT ![j] = TRUE]
    /\ proofReady' = [proofReady EXCEPT ![j] = FALSE]
    /\ sabCommitted' = [sabCommitted EXCEPT ![j] = FALSE]
    /\ clMask' = [clMask EXCEPT ![j] = 0]
    /\ UNCHANGED forensicFrames

SlashAtDecode(j) ==
    /\ stage[j] = "MLA_EAGLE_DECODED"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "SLASHED"]
    /\ slashed' = [slashed EXCEPT ![j] = TRUE]
    /\ proofReady' = [proofReady EXCEPT ![j] = FALSE]
    /\ sabCommitted' = [sabCommitted EXCEPT ![j] = FALSE]
    /\ clMask' = [clMask EXCEPT ![j] = 0]
    /\ UNCHANGED forensicFrames

ExecMegakernel(j) ==
    /\ stage[j] = "MLA_EAGLE_DECODED"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "MEGAKERNEL_EXEC"]
    /\ clMask' = [clMask EXCEPT ![j] = 5]
    /\ UNCHANGED <<slashed, proofReady, sabCommitted, forensicFrames>>

ProveLatticeFold(j) ==
    /\ stage[j] = "MEGAKERNEL_EXEC"
    /\ slashed[j] = FALSE
    /\ stage' = [stage EXCEPT ![j] = "LATTICEFOLD_PROVED"]
    /\ proofReady' = [proofReady EXCEPT ![j] = TRUE]
    /\ clMask' = [clMask EXCEPT ![j] = 6]
    /\ UNCHANGED <<slashed, sabCommitted, forensicFrames>>

UpdateLoraPir(j) ==
    /\ stage[j] = "LATTICEFOLD_PROVED"
    /\ slashed[j] = FALSE
    /\ proofReady[j] = TRUE
    /\ stage' = [stage EXCEPT ![j] = "LORA_PIR_UPDATED"]
    /\ clMask' = [clMask EXCEPT ![j] = 7]
    /\ UNCHANGED <<slashed, proofReady, sabCommitted, forensicFrames>>

CommitSab(j) ==
    /\ stage[j] = "LORA_PIR_UPDATED"
    /\ slashed[j] = FALSE
    /\ proofReady[j] = TRUE
    /\ stage' = [stage EXCEPT ![j] = "SAB_COMMITTED"]
    /\ sabCommitted' = [sabCommitted EXCEPT ![j] = TRUE]
    /\ clMask' = [clMask EXCEPT ![j] = 8]
    /\ UNCHANGED <<slashed, proofReady, forensicFrames>>

RecordForensic(j) ==
    /\ stage[j] = "SAB_COMMITTED"
    /\ slashed[j] = FALSE
    /\ sabCommitted[j] = TRUE
    /\ forensicFrames < MaxFrames
    /\ stage' = [stage EXCEPT ![j] = "FORENSIC_RECORDED"]
    /\ forensicFrames' = forensicFrames + 1
    /\ UNCHANGED <<slashed, proofReady, sabCommitted, clMask>>

RecycleCompleted(j) ==
    /\ stage[j] = "FORENSIC_RECORDED"
    /\ stage' = [stage EXCEPT ![j] = "IDLE"]
    /\ slashed' = [slashed EXCEPT ![j] = FALSE]
    /\ proofReady' = [proofReady EXCEPT ![j] = FALSE]
    /\ sabCommitted' = [sabCommitted EXCEPT ![j] = FALSE]
    /\ clMask' = [clMask EXCEPT ![j] = 0]
    /\ UNCHANGED forensicFrames

RecycleSlashed(j) ==
    /\ stage[j] = "SLASHED"
    /\ slashed[j] = TRUE
    /\ stage' = [stage EXCEPT ![j] = "IDLE"]
    /\ slashed' = [slashed EXCEPT ![j] = FALSE]
    /\ proofReady' = [proofReady EXCEPT ![j] = FALSE]
    /\ sabCommitted' = [sabCommitted EXCEPT ![j] = FALSE]
    /\ clMask' = [clMask EXCEPT ![j] = 0]
    /\ UNCHANGED forensicFrames

IdleStep ==
    UNCHANGED vars

Next ==
    \/ \E j \in Jobs : AdmitRln(j)
    \/ \E j \in Jobs : DecodeMlaEagle(j)
    \/ \E j \in Jobs : SlashAtRln(j)
    \/ \E j \in Jobs : SlashAtDecode(j)
    \/ \E j \in Jobs : ExecMegakernel(j)
    \/ \E j \in Jobs : ProveLatticeFold(j)
    \/ \E j \in Jobs : UpdateLoraPir(j)
    \/ \E j \in Jobs : CommitSab(j)
    \/ \E j \in Jobs : RecordForensic(j)
    \/ \E j \in Jobs : RecycleCompleted(j)
    \/ \E j \in Jobs : RecycleSlashed(j)
    \/ IdleStep

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stage \in [Jobs -> Stages]
    /\ slashed \in [Jobs -> BOOLEAN]
    /\ proofReady \in [Jobs -> BOOLEAN]
    /\ sabCommitted \in [Jobs -> BOOLEAN]
    /\ forensicFrames \in 0..MaxFrames
    /\ clMask \in [Jobs -> 0..8]

MonotonicPipelineOrder ==
    \A j \in Jobs :
        /\ (proofReady[j] = TRUE => StageRank(stage[j]) >= 4)
        /\ (StageRank(stage[j]) >= 4 => proofReady[j] = TRUE)
        /\ (sabCommitted[j] = TRUE => StageRank(stage[j]) >= 6 /\ proofReady[j] = TRUE /\ clMask[j] = 8)
        /\ (StageRank(stage[j]) >= 6 => sabCommitted[j] = TRUE /\ clMask[j] = 8)
        /\ (stage[j] = "IDLE" => slashed[j] = FALSE /\ proofReady[j] = FALSE /\ sabCommitted[j] = FALSE /\ clMask[j] = 0)
        /\ (stage[j] = "RLN_ADMITTED" => slashed[j] = FALSE /\ proofReady[j] = FALSE /\ sabCommitted[j] = FALSE /\ clMask[j] = 1)
        /\ (stage[j] = "MLA_EAGLE_DECODED" => slashed[j] = FALSE /\ proofReady[j] = FALSE /\ sabCommitted[j] = FALSE /\ clMask[j] = 3)
        /\ (stage[j] = "MEGAKERNEL_EXEC" => slashed[j] = FALSE /\ proofReady[j] = FALSE /\ sabCommitted[j] = FALSE /\ clMask[j] = 5)
        /\ (stage[j] = "LATTICEFOLD_PROVED" => slashed[j] = FALSE /\ proofReady[j] = TRUE /\ sabCommitted[j] = FALSE /\ clMask[j] = 6)
        /\ (stage[j] = "LORA_PIR_UPDATED" => slashed[j] = FALSE /\ proofReady[j] = TRUE /\ sabCommitted[j] = FALSE /\ clMask[j] = 7)

NoUnprovedSabCommit ==
    \A j \in Jobs :
        sabCommitted[j] = TRUE =>
            proofReady[j] = TRUE /\ stage[j] \in {"SAB_COMMITTED", "FORENSIC_RECORDED"}

ForensicCountBounded ==
    forensicFrames <= MaxFrames

SlashedNeverExecutes ==
    \A j \in Jobs :
        slashed[j] = TRUE =>
            stage[j] = "SLASHED"
            /\ proofReady[j] = FALSE
            /\ sabCommitted[j] = FALSE
            /\ clMask[j] = 0

====

namespace PlanetaryMesh.Verify.LogUpLookupSoundness

def p61 : Nat := 2305843009213693951
def ext2Card : Nat := p61 * p61
def maxQueriesEpoch : Nat := 2 ^ 21
def maxLayersBatch : Nat := 1024
def varsPerLayer : Nat := 24
def maxRoundDegree : Nat := 3

def combinedSoundnessNumerator (numQueries numLayers : Nat) : Nat :=
  numQueries + numLayers * varsPerLayer * maxRoundDegree

theorem logup_epoch_soundness_lt_2_neg100 :
    combinedSoundnessNumerator maxQueriesEpoch maxLayersBatch * (2 ^ 100) < ext2Card := by
  decide

theorem logup_any_bounded_batch_soundness_lt_2_neg100
    (numQueries numLayers : Nat)
    (hq : numQueries <= maxQueriesEpoch)
    (hl : numLayers <= maxLayersBatch) :
    combinedSoundnessNumerator numQueries numLayers * (2 ^ 100) < ext2Card := by
  have hnum :
      combinedSoundnessNumerator numQueries numLayers <=
      combinedSoundnessNumerator maxQueriesEpoch maxLayersBatch := by
    unfold combinedSoundnessNumerator varsPerLayer maxRoundDegree
    omega
  have hmul :
      combinedSoundnessNumerator numQueries numLayers * (2 ^ 100) <=
      combinedSoundnessNumerator maxQueriesEpoch maxLayersBatch * (2 ^ 100) :=
    Nat.mul_le_mul_right (2 ^ 100) hnum
  exact Nat.lt_of_le_of_lt hmul logup_epoch_soundness_lt_2_neg100

def countOcc (target : Int) : List Int -> Nat
  | [] => 0
  | h :: t => (if h == target then 1 else 0) + countOcc target t

def sumWeighted (vals : List Int) (weights : List Nat) (f : Int -> Int) : Int :=
  match vals, weights with
  | [], _ => 0
  | _, [] => 0
  | v :: vt, w :: wt => (Int.ofNat w) * f v + sumWeighted vt wt f

def sumDirect (xs : List Int) (f : Int -> Int) : Int :=
  match xs with
  | [] => 0
  | h :: t => f h + sumDirect t f

theorem sumDirect_append (xs ys : List Int) (f : Int -> Int) :
    sumDirect (xs ++ ys) f = sumDirect xs f + sumDirect ys f := by
  induction xs with
  | nil =>
      simp [sumDirect]
  | cons h t ih =>
      simp [sumDirect, ih]
      omega

theorem logup_zero_multiplicity_drops (v : Int) (vt : List Int) (wt : List Nat) (f : Int -> Int) :
    sumWeighted (v :: vt) (0 :: wt) f = sumWeighted vt wt f := by
  simp [sumWeighted]

theorem logup_single_entry_identity (v : Int) (w : Nat) (f : Int -> Int) :
    sumWeighted [v] [w] f = (Int.ofNat w) * f v := by
  simp [sumWeighted]

end PlanetaryMesh.Verify.LogUpLookupSoundness
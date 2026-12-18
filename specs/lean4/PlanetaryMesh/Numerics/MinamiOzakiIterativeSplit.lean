namespace PlanetaryMesh.Numerics

def kTileOzaki : Nat := 256
def maxOzakiCoeff : Nat := 127

theorem minami_ozaki_fma_bound_exact :
    kTileOzaki * maxOzakiCoeff * maxOzakiCoeff = 4129024 ∧
    4129024 < 2 ^ 22 ∧
    2 ^ 22 < 2 ^ 24 := by
  decide

def extractCoeff (r : Int) (delta : Nat) : Int :=
  r.tdiv (Int.ofNat delta)

def residualAfterSlice (r : Int) (delta : Nat) : Int :=
  r - extractCoeff r delta * Int.ofNat delta

theorem minami_ozaki_exact_reconstruction (r : Int) (delta : Nat) :
    extractCoeff r delta * Int.ofNat delta + residualAfterSlice r delta = r := by
  unfold residualAfterSlice
  omega

theorem minami_ozaki_small_element_untouched (r : Int) (delta : Nat)
    (hpos : 0 < delta) (hsmall : r.natAbs < delta) :
    extractCoeff r delta = 0 ∧ residualAfterSlice r delta = r := by
  unfold residualAfterSlice extractCoeff
  have hdiv : r.tdiv (Int.ofNat delta) = 0 := by
    cases r with
    | ofNat n =>
        simp only [Int.natAbs] at hsmall
        have : Int.ofNat n = (n : Int) := rfl
        rw [Int.tdiv]
        simp [Nat.div_eq_of_lt hsmall]
    | negSucc n =>
        simp only [Int.natAbs] at hsmall
        rw [Int.tdiv]
        simp [Nat.div_eq_of_lt hsmall]
  rw [hdiv]
  simp

theorem minami_ozaki_coeff_bounded (r : Int) (delta : Nat)
    (hpos : 0 < delta) (hbound : r.natAbs < 128 * delta) :
    (extractCoeff r delta).natAbs ≤ maxOzakiCoeff := by
  unfold extractCoeff maxOzakiCoeff
  cases r with
  | ofNat n =>
      simp only [Int.natAbs] at hbound
      rw [Int.tdiv]
      simp only [Int.natAbs]
      have : n / delta < 128 := Nat.div_lt_of_lt_mul (by rw [Nat.mul_comm]; exact hbound)
      omega
  | negSucc n =>
      simp only [Int.natAbs] at hbound
      rw [Int.tdiv]
      rw [Int.natAbs_neg]; simp only [Int.natAbs]
      have : n.succ / delta < 128 := Nat.div_lt_of_lt_mul (by rw [Nat.mul_comm]; exact hbound)
      omega

end PlanetaryMesh.Numerics
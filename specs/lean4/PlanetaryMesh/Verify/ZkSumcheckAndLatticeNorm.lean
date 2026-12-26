namespace PlanetaryMesh.Verify.ZkSumcheckAndLatticeNorm

def p61 : Nat := 2305843009213693951
def inv2M61 : Nat := 1152921504606846976
def foldArity16 : Nat := 16
def challengeL1Max : Nat := 16
def balancedDigitMax : Nat := 8
def rawNormSlack : Nat := 2048
def hardNormCap : Nat := 16383

theorem zk_mask_add_mod_p61 (p0 p1 g0 g1 rho : Nat) :
    ((p0 + rho * g0) + (p1 + rho * g1)) % p61 =
      ((p0 + p1) + rho * (g0 + g1)) % p61 := by
  let h : (p0 + rho * g0) + (p1 + rho * g1) = (p0 + p1) + rho * (g0 + g1) := by
    rw [Nat.mul_add]
    calc
      (p0 + rho * g0) + (p1 + rho * g1)
          = p0 + (rho * g0 + (p1 + rho * g1)) := by
              rw [Nat.add_assoc p0 (rho * g0) (p1 + rho * g1)]
      _   = p0 + (p1 + (rho * g0 + rho * g1)) := by
              rw [Nat.add_left_comm (rho * g0) p1 (rho * g1)]
      _   = (p0 + p1) + (rho * g0 + rho * g1) := by
              rw [(Nat.add_assoc p0 p1 (rho * g0 + rho * g1)).symm]
  rw [h]

theorem zk_mask_scale_mod_p61 (c p g rho : Nat) :
    (c * (p + rho * g)) % p61 = (c * p + rho * (c * g)) % p61 := by
  rw [Nat.mul_add c p (rho * g), Nat.mul_left_comm c rho g]

theorem zk_soundness_budget_v20 : (1 + 3 * 20) * (2 ^ 100) < p61 * p61 := by
  let h61Lt64 : 1 + 3 * 20 < 2 ^ 6 := by decide
  let hPos : 0 < 2 ^ 100 := Nat.pow_pos (by decide : 0 < 2)
  let hLhsLt : (1 + 3 * 20) * (2 ^ 100) < (2 ^ 6) * (2 ^ 100) :=
    Nat.mul_lt_mul_of_pos_right h61Lt64 hPos
  let hExp : 6 + 100 = 53 + 53 := by decide
  let h106 : (2 ^ 6) * (2 ^ 100) = (2 ^ 53) * (2 ^ 53) := by
    calc
      (2 ^ 6) * (2 ^ 100) = 2 ^ (6 + 100) := (Nat.pow_add 2 6 100).symm
      _ = 2 ^ (53 + 53) := by rw [hExp]
      _ = (2 ^ 53) * (2 ^ 53) := Nat.pow_add 2 53 53
  let h53Le : 2 ^ 53 <= p61 := by decide
  let hSqLe : (2 ^ 53) * (2 ^ 53) <= p61 * p61 :=
    Nat.mul_le_mul h53Le h53Le
  rw [h106] at hLhsLt
  exact Nat.lt_of_lt_of_le hLhsLt hSqLe

theorem zk_soundness_budget_all_v (v : Nat) (hLo : 1 <= v) (hHi : v <= 20) :
    (1 + 3 * v) * (2 ^ 100) < p61 * p61 := by
  let hCap : 1 + 3 * v <= 1 + 3 * 20 := by omega
  let hMul : (1 + 3 * v) * (2 ^ 100) <= (1 + 3 * 20) * (2 ^ 100) :=
    Nat.mul_le_mul_right (2 ^ 100) hCap
  exact Nat.lt_of_le_of_lt hMul zk_soundness_budget_v20

theorem p61_odd : p61 % 2 = 1 := by
  decide

theorem two_mul_inv2_mod_p61 : (2 * inv2M61) % p61 = 1 := by
  decide

theorem pow2_mul_inv2_pow_mod_p61 (k : Nat) :
    ((2 ^ k) * (inv2M61 ^ k)) % p61 = 1 := by
  induction k with
  | zero =>
      decide
  | succ n ih =>
      let hRearr : (2 ^ n * 2) * (inv2M61 ^ n * inv2M61) =
          (2 ^ n * inv2M61 ^ n) * (2 * inv2M61) := by
        calc
          (2 ^ n * 2) * (inv2M61 ^ n * inv2M61)
              = 2 ^ n * (2 * (inv2M61 ^ n * inv2M61)) := by
                  rw [Nat.mul_assoc (2 ^ n) 2 (inv2M61 ^ n * inv2M61)]
          _   = 2 ^ n * (inv2M61 ^ n * (2 * inv2M61)) := by
                  rw [Nat.mul_left_comm 2 (inv2M61 ^ n) inv2M61]
          _   = (2 ^ n * inv2M61 ^ n) * (2 * inv2M61) := by
                  rw [(Nat.mul_assoc (2 ^ n) (inv2M61 ^ n) (2 * inv2M61)).symm]
      rw [Nat.pow_succ 2 n, Nat.pow_succ inv2M61 n, hRearr]
      rw [Nat.mul_mod, ih, two_mul_inv2_mod_p61, Nat.one_mul]
      exact Nat.mod_eq_of_lt (by decide)

theorem pow2_mod_p61_ne_zero (k : Nat) : Not ((2 ^ k) % p61 = 0) := by
  intro hZero
  let hInv : ((2 ^ k) * (inv2M61 ^ k)) % p61 = 1 := pow2_mul_inv2_pow_mod_p61 k
  rw [Nat.mul_mod, hZero, Nat.zero_mul, Nat.zero_mod] at hInv
  omega

theorem pow2_coprime_p61 (k : Nat) : Nat.gcd (2 ^ k) p61 = 1 := by
  generalize hd : Nat.gcd (2 ^ k) p61 = d
  let hdL := Nat.gcd_dvd_left (2 ^ k) p61
  let hdR := Nat.gcd_dvd_right (2 ^ k) p61
  rw [hd] at hdL hdR
  cases hdL with
  | intro a ha =>
      cases hdR with
      | intro b hb =>
          let hInv : ((2 ^ k) * (inv2M61 ^ k)) % p61 = 1 := pow2_mul_inv2_pow_mod_p61 k
          let q : Nat := ((2 ^ k) * (inv2M61 ^ k)) / p61
          let hDivMod : p61 * q + ((2 ^ k) * (inv2M61 ^ k)) % p61 = (2 ^ k) * (inv2M61 ^ k) :=
            Nat.div_add_mod ((2 ^ k) * (inv2M61 ^ k)) p61
          rw [hInv, ha, hb] at hDivMod
          rw [Nat.mul_assoc d b q, Nat.mul_assoc d a (inv2M61 ^ k)] at hDivMod
          let hLt : b * q < a * inv2M61 ^ k := by
            cases Nat.lt_or_ge (b * q) (a * inv2M61 ^ k) with
            | inl h => exact h
            | inr h =>
                let hMulGe : d * (a * inv2M61 ^ k) <= d * (b * q) :=
                  Nat.mul_le_mul_left d h
                omega
          let hStep : d * (b * q + 1) <= d * (a * inv2M61 ^ k) :=
            Nat.mul_le_mul_left d hLt
          rw [Nat.mul_add d (b * q) 1, Nat.mul_one d, hDivMod.symm] at hStep
          let hLe1 : d <= 1 := Nat.le_of_add_le_add_left hStep
          cases d with
          | zero =>
              rw [Nat.zero_mul, Nat.zero_mul] at hDivMod
              omega
          | succ m =>
              omega

theorem balanced_base16_raw_norm_bound :
    And (foldArity16 * challengeL1Max * balancedDigitMax = rawNormSlack)
      (rawNormSlack < hardNormCap) := by
  decide

theorem folded_16ary_balanced_norm_step (cNorm wNorm : Nat)
    (hc : cNorm <= challengeL1Max) (hw : wNorm <= balancedDigitMax) :
    And (foldArity16 * (cNorm * wNorm) <= rawNormSlack)
      (foldArity16 * (cNorm * wNorm) < hardNormCap) := by
  let hProd : cNorm * wNorm <= challengeL1Max * balancedDigitMax :=
    Nat.mul_le_mul hc hw
  let hFold : foldArity16 * (cNorm * wNorm) <=
      foldArity16 * (challengeL1Max * balancedDigitMax) :=
    Nat.mul_le_mul_left foldArity16 hProd
  let hEq : foldArity16 * (challengeL1Max * balancedDigitMax) = rawNormSlack := by decide
  rw [hEq] at hFold
  let hCap : rawNormSlack < hardNormCap := by decide
  exact And.intro hFold (Nat.lt_of_le_of_lt hFold hCap)

def levelNormBound : Nat -> Nat
  | 0 => balancedDigitMax
  | n + 1 =>
      if foldArity16 * challengeL1Max * levelNormBound n < hardNormCap
      then balancedDigitMax
      else foldArity16 * challengeL1Max * levelNormBound n

theorem depth_norm_always_reset (d : Nat) : levelNormBound d = balancedDigitMax := by
  induction d with
  | zero =>
      rfl
  | succ n ih =>
      dsimp only [levelNormBound]
      rw [ih]
      decide

theorem depth5_norm_reset_bounded (d : Nat) (hd : d <= 5) :
    And (levelNormBound d = balancedDigitMax) (levelNormBound d < hardNormCap) := by
  let hEq : levelNormBound d = balancedDigitMax := depth_norm_always_reset d
  rw [hEq]
  exact And.intro rfl (by decide)

theorem depth5_leaves_eq_1048576 : foldArity16 ^ 5 = 1048576 := by
  decide

def recomposeBalanced4 (d0 d1 d2 d3 : Int) : Int :=
  d0 + 16 * d1 + 256 * d2 + 4096 * d3

def balancedDigit (d : Nat) : Int :=
  if d < 8 then (d : Int) else (d : Int) - 16

def balancedCarry (d : Nat) : Int :=
  if d < 8 then 0 else 1

theorem balanced_digit_in_neg8_to_7 (d : Nat) (hd : d < 16) :
    And (-8 <= balancedDigit d) (balancedDigit d <= 7) := by
  unfold balancedDigit
  split <;> (try split) <;> exact And.intro (by omega) (by omega)

theorem balanced_digit_abs_le_8 (d : Nat) (hd : d < 16) :
    And (-8 <= balancedDigit d) (balancedDigit d <= 8) := by
  unfold balancedDigit
  split <;> (try split) <;> exact And.intro (by omega) (by omega)

theorem balanced_digit_eq_sub_carry (d : Nat) :
    balancedDigit d = (d : Int) - 16 * balancedCarry d := by
  unfold balancedDigit balancedCarry
  split <;> (try split) <;> omega

theorem balanced_base16_4digit_recompose (d0 d1 d2 d3 : Nat) :
    recomposeBalanced4 (balancedDigit d0) (balancedDigit d1)
      (balancedDigit d2) (balancedDigit d3) =
      recomposeBalanced4 (d0 : Int) (d1 : Int) (d2 : Int) (d3 : Int)
      - 16 * balancedCarry d0
      - 256 * balancedCarry d1
      - 4096 * balancedCarry d2
      - 65536 * balancedCarry d3 := by
  unfold recomposeBalanced4
  rw [balanced_digit_eq_sub_carry d0, balanced_digit_eq_sub_carry d1,
      balanced_digit_eq_sub_carry d2, balanced_digit_eq_sub_carry d3]
  omega

end PlanetaryMesh.Verify.ZkSumcheckAndLatticeNorm

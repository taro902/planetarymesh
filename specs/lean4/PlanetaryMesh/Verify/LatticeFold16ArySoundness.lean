namespace PlanetaryMesh.Verify.LatticeFold16ArySoundness

def ringQ : Nat := 3329
def ringN : Nat := 256
def decompBasisB : Nat := 16
def decompDigits : Nat := 3
def foldArity16 : Nat := 16
def foldArity4 : Nat := 4
def leavesDepth4 : Nat := 65536
def leavesDepth5 : Nat := 1048576
def gainVs4AryD4 : Nat := 256
def gainVs4AryD5 : Nat := 1024

def leaves16 : Nat -> Nat
  | 0 => 1
  | d + 1 => 16 * leaves16 d

def leaves4 : Nat -> Nat
  | 0 => 1
  | d + 1 => 4 * leaves4 d

def decompD0 (c : Nat) : Nat := c % 16
def decompD1 (c : Nat) : Nat := (c / 16) % 16
def decompD2 (c : Nat) : Nat := c / 256

def recomposeBase16 (d0 d1 d2 : Nat) : Nat :=
  d0 + 16 * d1 + 256 * d2

def sumList : List Nat -> Nat
  | [] => 0
  | x :: xs => x + sumList xs

def listLen : List Nat -> Nat
  | [] => 0
  | _ :: xs => 1 + listLen xs

def allLe (cap : Nat) : List Nat -> Prop
  | [] => True
  | x :: xs => And (x <= cap) (allLe cap xs)

theorem leaves16_eq_pow16 (d : Nat) : leaves16 d = 16 ^ d := by
  induction d with
  | zero =>
      rfl
  | succ k ih =>
      unfold leaves16
      rw [ih, Nat.pow_succ, Nat.mul_comm]

theorem leaves4_eq_pow4 (d : Nat) : leaves4 d = 4 ^ d := by
  induction d with
  | zero =>
      rfl
  | succ k ih =>
      unfold leaves4
      rw [ih, Nat.pow_succ, Nat.mul_comm]

theorem leaves16_eq_pow4_mul_leaves4 (d : Nat) :
    leaves16 d = (4 ^ d) * leaves4 d := by
  induction d with
  | zero =>
      rfl
  | succ k ih =>
      unfold leaves16 leaves4
      rw [ih, Nat.pow_succ]
      calc
        16 * (4 ^ k * leaves4 k)
            = (4 * 4) * (4 ^ k * leaves4 k) := by rfl
        _   = 4 * (4 * (4 ^ k * leaves4 k)) := by
                rw [Nat.mul_assoc 4 4 (4 ^ k * leaves4 k)]
        _   = 4 * (4 ^ k * (4 * leaves4 k)) := by
                rw [Nat.mul_left_comm 4 (4 ^ k) (leaves4 k)]
        _   = (4 * 4 ^ k) * (4 * leaves4 k) := by
                rw [(Nat.mul_assoc 4 (4 ^ k) (4 * leaves4 k)).symm]
        _   = (4 ^ k * 4) * (4 * leaves4 k) := by
                rw [Nat.mul_comm 4 (4 ^ k)]

theorem leaves16_depth4_eq_65536_gain256 :
    And (leaves16 4 = 65536)
      (And (leaves16 4 = leavesDepth4)
        (And (leaves16 4 = 256 * (4 ^ 4))
          (leaves16 4 = gainVs4AryD4 * leaves4 4))) := by
  decide

theorem leaves16_depth5_eq_1048576_gain1024 :
    And (leaves16 5 = 1048576)
      (And (leaves16 5 = leavesDepth5)
        (And (leaves16 5 = 1024 * (4 ^ 5))
          (leaves16 5 = gainVs4AryD5 * leaves4 5))) := by
  decide

theorem base16_3digit_roundtrip_and_bounds
    (c : Nat) (hLt : c < ringQ) :
    And (decompD0 c < 16)
      (And (decompD1 c < 16)
        (And (decompD2 c < 16)
          (recomposeBase16 (decompD0 c) (decompD1 c) (decompD2 c) = c))) := by
  let h0 : decompD0 c < 16 := by
    unfold decompD0
    omega
  let h1 : decompD1 c < 16 := by
    unfold decompD1
    omega
  let h2 : decompD2 c < 16 := by
    unfold decompD2
    unfold ringQ at hLt
    omega
  let h3 : recomposeBase16 (decompD0 c) (decompD1 c) (decompD2 c) = c := by
    unfold recomposeBase16 decompD0 decompD1 decompD2
    unfold ringQ at hLt
    omega
  exact And.intro h0 (And.intro h1 (And.intro h2 h3))

theorem centered_coeff_norm_le_1664
    (c : Nat) (hLt : c < ringQ) :
    (if c <= 1664 then c else ringQ - c) <= 1664 := by
  unfold ringQ at *
  split <;> omega

theorem sumList_le_listLen_mul_cap
    (cap : Nat) (xs : List Nat) (hAll : allLe cap xs) :
    sumList xs <= listLen xs * cap := by
  induction xs with
  | nil =>
      unfold sumList listLen
      rw [Nat.zero_mul]
      exact Nat.le_refl 0
  | cons x rest ih =>
      unfold sumList listLen
      let hx : x <= cap := hAll.left
      let hrest : allLe cap rest := hAll.right
      let hrec : sumList rest <= listLen rest * cap := ih hrest
      calc
        x + sumList rest
            <= cap + listLen rest * cap := Nat.add_le_add hx hrec
        _   = 1 * cap + listLen rest * cap := by rw [Nat.one_mul]
        _   = (1 + listLen rest) * cap := by rw [Nat.add_mul]

theorem folded_16ary_linear_norm_bound
    (chMax betaChild : Nat)
    (terms : List Nat)
    (hLen : listLen terms = foldArity16)
    (hBeta : betaChild < decompBasisB)
    (hAll : allLe (chMax * betaChild) terms) :
    And (sumList terms <= foldArity16 * (chMax * betaChild))
      (sumList terms <= 16 * (chMax * 15)) := by
  let hSum : sumList terms <= listLen terms * (chMax * betaChild) :=
    sumList_le_listLen_mul_cap (chMax * betaChild) terms hAll
  let hLeft : sumList terms <= foldArity16 * (chMax * betaChild) := by
    rw [hLen] at hSum
    exact hSum
  let hBeta15 : betaChild <= 15 := by
    unfold decompBasisB at hBeta
    omega
  let hChMul : chMax * betaChild <= chMax * 15 :=
    Nat.mul_le_mul (Nat.le_refl chMax) hBeta15
  let hFoldMul : foldArity16 * (chMax * betaChild) <= foldArity16 * (chMax * 15) :=
    Nat.mul_le_mul (Nat.le_refl foldArity16) hChMul
  let hTrans : sumList terms <= foldArity16 * (chMax * 15) :=
    Nat.le_trans hLeft hFoldMul
  let hRight : sumList terms <= 16 * (chMax * 15) := by
    unfold foldArity16 at hTrans
    exact hTrans
  exact And.intro hLeft hRight

end PlanetaryMesh.Verify.LatticeFold16ArySoundness

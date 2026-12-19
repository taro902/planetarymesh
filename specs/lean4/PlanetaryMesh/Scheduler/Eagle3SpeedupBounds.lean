namespace PlanetaryMesh.Scheduler.Eagle3SpeedupBounds

def Q24 : Nat := 16777216
def alphaQ24 : Nat := 14092861
def costCQ24 : Nat := 671089
def gamma6 : Nat := 6
def treeSpecdecBaselineSpeedupX100 : Nat := 454
def singleChainSpeedupX100 : Nat := 246

def qMul (a b : Nat) : Nat := (a * b) / Q24

def qPow (x : Nat) : Nat -> Nat
  | 0 => Q24
  | k + 1 => qMul (qPow x k) x

def pEff (m alpha : Nat) : Nat := Q24 - qPow (Q24 - alpha) m

def eTree (p : Nat) : Nat -> Nat
  | 0 => Q24
  | g + 1 => eTree p g + qPow p (g + 1)

def cycleCost (g c : Nat) : Nat := Q24 + g * c

def speedupX100 (m g alpha c : Nat) : Nat :=
  (eTree (pEff m alpha) g * 100) / cycleCost g c

def minNat (a b : Nat) : Nat :=
  if a <= b then a else b

theorem qMul_le_left (a b : Nat) (hb : b <= Q24) : qMul a b <= a := by
  have h1 : a * b <= a * Q24 := Nat.mul_le_mul_left a hb
  dsimp [qMul, Q24] at *
  omega

theorem qMul_mono (a1 a2 b1 b2 : Nat) (ha : a1 <= a2) (hb : b1 <= b2) :
    qMul a1 b1 <= qMul a2 b2 := by
  have h1 : a1 * b1 <= a2 * b1 := Nat.mul_le_mul_right b1 ha
  have h2 : a2 * b1 <= a2 * b2 := Nat.mul_le_mul_left a2 hb
  have h3 : a1 * b1 <= a2 * b2 := Nat.le_trans h1 h2
  dsimp [qMul, Q24]
  omega

theorem qPow_succ_le (q k : Nat) (hq : q <= Q24) : qPow q (k + 1) <= qPow q k := by
  exact qMul_le_left (qPow q k) q hq

theorem qPow_mono_base (x y k : Nat) (hxy : x <= y) : qPow x k <= qPow y k := by
  induction k with
  | zero =>
    exact Nat.le_refl Q24
  | succ n ih =>
    exact qMul_mono (qPow x n) (qPow y n) x y ih hxy

theorem pEff_mono_branch (m alpha : Nat) (hAlpha : alpha <= Q24) :
    pEff m alpha <= pEff (m + 1) alpha := by
  have hq : Q24 - alpha <= Q24 := by
    omega
  have hPow : qPow (Q24 - alpha) (m + 1) <= qPow (Q24 - alpha) m :=
    qPow_succ_le (Q24 - alpha) m hq
  dsimp [pEff]
  omega

theorem eagle3_m4_ge_m3_ge_m1 (alpha : Nat) (hAlpha : alpha <= Q24) :
    And (pEff 1 alpha <= pEff 3 alpha) (pEff 3 alpha <= pEff 4 alpha) := by
  have h12 : pEff 1 alpha <= pEff 2 alpha := pEff_mono_branch 1 alpha hAlpha
  have h23 : pEff 2 alpha <= pEff 3 alpha := pEff_mono_branch 2 alpha hAlpha
  have h34 : pEff 3 alpha <= pEff 4 alpha := pEff_mono_branch 3 alpha hAlpha
  exact And.intro (Nat.le_trans h12 h23) h34

theorem eTree_mono_p (p1 p2 g : Nat) (hp : p1 <= p2) : eTree p1 g <= eTree p2 g := by
  induction g with
  | zero =>
    exact Nat.le_refl Q24
  | succ n ih =>
    have hPow : qPow p1 (n + 1) <= qPow p2 (n + 1) := qPow_mono_base p1 p2 (n + 1) hp
    dsimp [eTree]
    omega

theorem eagle3_eTree_m4_ge_m3_ge_m1 (alpha g : Nat) (hAlpha : alpha <= Q24) :
    And
      (eTree (pEff 1 alpha) g <= eTree (pEff 3 alpha) g)
      (eTree (pEff 3 alpha) g <= eTree (pEff 4 alpha) g) := by
  have hP := eagle3_m4_ge_m3_ge_m1 alpha hAlpha
  exact And.intro (eTree_mono_p (pEff 1 alpha) (pEff 3 alpha) g hP.left)
    (eTree_mono_p (pEff 3 alpha) (pEff 4 alpha) g hP.right)

theorem eagle3_m4_exact_563x_bounds :
    let p4 := pEff 4 alphaQ24
    let e4 := eTree p4 gamma6
    let s4 := speedupX100 4 gamma6 alphaQ24 costCQ24
    And
      (p4 = 16766221)
      (And
        (e4 = 117209862)
        (And
          (s4 = 563)
          (And (treeSpecdecBaselineSpeedupX100 < s4) (singleChainSpeedupX100 < treeSpecdecBaselineSpeedupX100)))) := by
  decide

theorem residual_step_exact_0lsb (r d : Nat) :
    minNat r d + (r - d) = r := by
  dsimp [minNat]
  split <;> omega

theorem residual_m4_exact_conservation (p d0 d1 d2 d3 : Nat) :
    let a0 := minNat p d0
    let r1 := p - d0
    let a1 := minNat r1 d1
    let r2 := r1 - d1
    let a2 := minNat r2 d2
    let r3 := r2 - d2
    let a3 := minNat r3 d3
    let r4 := r3 - d3
    a0 + a1 + a2 + a3 + r4 = p := by
  have h0 : minNat p d0 + (p - d0) = p := residual_step_exact_0lsb p d0
  have h1 : minNat (p - d0) d1 + ((p - d0) - d1) = p - d0 := residual_step_exact_0lsb (p - d0) d1
  have h2 : minNat ((p - d0) - d1) d2 + (((p - d0) - d1) - d2) = (p - d0) - d1 :=
    residual_step_exact_0lsb ((p - d0) - d1) d2
  have h3 : minNat (((p - d0) - d1) - d2) d3 + ((((p - d0) - d1) - d2) - d3) = ((p - d0) - d1) - d2 :=
    residual_step_exact_0lsb (((p - d0) - d1) - d2) d3
  dsimp only
  omega

end PlanetaryMesh.Scheduler.Eagle3SpeedupBounds
namespace PlanetaryMesh.Verify.ZeroSpecGapRefinement

def p61 : Nat := 2305843009213693951
def limb31Base : Nat := 2 ^ 31
def limb30Base : Nat := 2 ^ 30

theorem p61_pos : 0 < p61 := by
  decide

theorem two_pow_61_eq_p61_succ : 2 ^ 61 = p61 + 1 := by
  decide

theorem limb_bases_product : limb31Base * limb30Base = p61 + 1 := by
  decide

def ctSelect (mask a b : Nat) : Nat :=
  if mask = 1 then a else b

def ctSelectArith (mask a b : Nat) : Nat :=
  mask * a + (1 - mask) * b

theorem ctSelectArith_zero (a b : Nat) : ctSelectArith 0 a b = b := by
  simp [ctSelectArith]

theorem ctSelectArith_one (a b : Nat) : ctSelectArith 1 a b = a := by
  simp [ctSelectArith]

theorem ctSelectArith_eq_ctSelect
    (mask a b : Nat) (h : Or (mask = 0) (mask = 1)) :
    ctSelectArith mask a b = ctSelect mask a b := by
  cases h with
  | inl h0 =>
      rw [h0]
      simp [ctSelectArith, ctSelect]
  | inr h1 =>
      rw [h1]
      simp [ctSelectArith, ctSelect]

def fp61AddBranchless (a b : Nat) : Nat :=
  let s := a + b
  if s >= p61 then s - p61 else s

theorem fp61AddBranchless_lt_p61
    (a b : Nat) (ha : a < p61) (hb : b < p61) :
    fp61AddBranchless a b < p61 := by
  unfold fp61AddBranchless
  dsimp only
  split <;> omega

theorem fp61AddBranchless_eq_mod
    (a b : Nat) (ha : a < p61) (hb : b < p61) :
    fp61AddBranchless a b = (a + b) % p61 := by
  unfold fp61AddBranchless
  dsimp only
  split
  next hge =>
    let hle : p61 <= a + b := by omega
    let hsub : a + b - p61 < p61 := by omega
    rw [Nat.mod_eq_sub_mod hle, Nat.mod_eq_of_lt hsub]
  next hlt =>
    let hs : a + b < p61 := by omega
    rw [Nat.mod_eq_of_lt hs]

def packFp61Limbs (lo hi : Nat) : Nat :=
  lo + hi * (2 ^ 31)

def unpackFp61Lo (packed : Nat) : Nat :=
  packed % (2 ^ 31)

def unpackFp61Hi (packed : Nat) : Nat :=
  packed / (2 ^ 31)

theorem packFp61Limbs_roundtrip
    (lo hi : Nat) (hLo : lo < 2 ^ 31) (hHi : hi < 2 ^ 30) :
    And (lo = packFp61Limbs lo hi % (2 ^ 31))
      (hi = packFp61Limbs lo hi / (2 ^ 31)) := by
  let h31 : (2 : Nat) ^ 31 = 2147483648 := by decide
  let h30 : (2 : Nat) ^ 30 = 1073741824 := by decide
  rw [h31] at hLo
  rw [h30] at hHi
  unfold packFp61Limbs
  rw [h31]
  exact And.intro (by omega) (by omega)

theorem packFp61Limbs_injective
    (lo1 hi1 lo2 hi2 : Nat)
    (hLo1 : lo1 < 2 ^ 31) (hHi1 : hi1 < 2 ^ 30)
    (hLo2 : lo2 < 2 ^ 31) (hHi2 : hi2 < 2 ^ 30)
    (hEq : packFp61Limbs lo1 hi1 = packFp61Limbs lo2 hi2) :
    And (lo1 = lo2) (hi1 = hi2) := by
  let h31 : (2 : Nat) ^ 31 = 2147483648 := by decide
  unfold packFp61Limbs at hEq
  rw [h31] at hLo1 hLo2 hEq
  exact And.intro (by omega) (by omega)

theorem carryFold_mod_p61 (lo hi : Nat) :
    (lo + hi * (p61 + 1)) % p61 = (lo + hi) % p61 := by
  calc
    (lo + hi * (p61 + 1)) % p61
        = (lo + (hi * p61 + hi * 1)) % p61 := by rw [Nat.mul_add]
    _   = (lo + (hi * p61 + hi)) % p61 := by rw [Nat.mul_one]
    _   = (lo + (hi + hi * p61)) % p61 := by rw [Nat.add_comm (hi * p61) hi]
    _   = ((lo + hi) + hi * p61) % p61 := by rw [(Nat.add_assoc lo hi (hi * p61)).symm]
    _   = (lo + hi) % p61 := by rw [Nat.add_mul_mod_self_right (lo + hi) hi p61]

theorem carryFold_pow2_61_mod_p61 (lo hi : Nat) :
    (lo + hi * (2 ^ 61)) % p61 = (lo + hi) % p61 := by
  rw [two_pow_61_eq_p61_succ]
  exact carryFold_mod_p61 lo hi

def Refines {A B : Type} (f g : A -> B) : Prop :=
  forall x : A, f x = g x

theorem refines_refl {A B : Type} (f : A -> B) : Refines f f := by
  intro x
  rfl

theorem refines_symm {A B : Type} (f g : A -> B) (h : Refines f g) : Refines g f := by
  intro x
  exact (h x).symm

theorem refines_trans {A B : Type} (f g h : A -> B)
    (hfg : Refines f g) (hgh : Refines g h) : Refines f h := by
  intro x
  exact Eq.trans (hfg x) (hgh x)

theorem refines_comp {A B C : Type}
    (f1 f2 : A -> B) (g1 g2 : B -> C)
    (hf : Refines f1 f2) (hg : Refines g1 g2) :
    Refines (fun x => g1 (f1 x)) (fun x => g2 (f2 x)) := by
  intro x
  dsimp only
  rw [hf x]
  exact hg (f2 x)

def clampFp61 (x : Nat) : Nat :=
  if x < p61 then x else 0

theorem clampFp61_lt_p61 (x : Nat) : clampFp61 x < p61 := by
  unfold clampFp61 p61
  split <;> omega

def fp61AddImplTotal (p : Prod Nat Nat) : Nat :=
  fp61AddBranchless (clampFp61 p.fst) (clampFp61 p.snd)

def fp61AddSpecTotal (p : Prod Nat Nat) : Nat :=
  (clampFp61 p.fst + clampFp61 p.snd) % p61

theorem fp61AddTotal_refines : Refines fp61AddImplTotal fp61AddSpecTotal := by
  intro p
  unfold fp61AddImplTotal fp61AddSpecTotal
  exact fp61AddBranchless_eq_mod
    (clampFp61 p.fst)
    (clampFp61 p.snd)
    (clampFp61_lt_p61 p.fst)
    (clampFp61_lt_p61 p.snd)

def foldCarryZeroImpl (x : Nat) : Nat :=
  (x + 0 * (2 ^ 61)) % p61

def foldCarryZeroSpec (x : Nat) : Nat :=
  x % p61

theorem foldCarryZero_refines : Refines foldCarryZeroImpl foldCarryZeroSpec := by
  intro x
  unfold foldCarryZeroImpl foldCarryZeroSpec
  rw [carryFold_pow2_61_mod_p61 x 0, Nat.add_zero]

theorem zeroSpecGap_add_and_fold_refines :
    Refines
      (fun p => foldCarryZeroImpl (fp61AddImplTotal p))
      (fun p => foldCarryZeroSpec (fp61AddSpecTotal p)) :=
  refines_comp fp61AddImplTotal fp61AddSpecTotal foldCarryZeroImpl foldCarryZeroSpec
    fp61AddTotal_refines foldCarryZero_refines

end PlanetaryMesh.Verify.ZeroSpecGapRefinement

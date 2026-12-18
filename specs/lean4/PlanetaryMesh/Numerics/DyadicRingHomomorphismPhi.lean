namespace PlanetaryMesh.Numerics

def mersenne61 : Nat := 2 ^ 61 - 1

theorem two_pow_61_mod_m61 : (2 ^ 61) % mersenne61 = 1 := by decide

theorem two_pow_mod_periodic (n : Nat) :
    (2 ^ n) % mersenne61 = (2 ^ (n % 61)) % mersenne61 := by
  have hdiv : 61 * (n / 61) + n % 61 = n := Nat.div_add_mod n 61
  conv => lhs; rw [← hdiv]
  rw [Nat.pow_add, Nat.mul_mod, Nat.pow_mul]
  have hpow1 : ∀ q : Nat, ((2 ^ 61) ^ q) % mersenne61 = 1 := by
    intro q
    induction q with
    | zero => decide
    | succ q ih =>
        rw [Nat.pow_succ, Nat.mul_mod, ih, two_pow_61_mod_m61]
        decide
  rw [hpow1 (n / 61), Nat.one_mul, Nat.mod_mod]

def intModP61 (z : Int) : Nat :=
  (z % Int.ofNat mersenne61).toNat

structure Dyadic where
  mant : Int
  exp : Nat
  deriving Repr, DecidableEq

def phi (d : Dyadic) : Nat :=
  (intModP61 d.mant * (2 ^ (d.exp % 61))) % mersenne61

def dyadicMul (a b : Dyadic) : Dyadic :=
  { mant := a.mant * b.mant, exp := a.exp + b.exp }

def dyadicAddSameExp (a b : Dyadic) : Dyadic :=
  { mant := a.mant + b.mant, exp := a.exp }

theorem intModP61_add (x y : Int) :
    intModP61 (x + y) = (intModP61 x + intModP61 y) % mersenne61 := by
  unfold intModP61
  have hp : Int.ofNat mersenne61 ≠ 0 := by decide
  have hx := Int.emod_nonneg x hp
  have hy := Int.emod_nonneg y hp
  rw [Int.add_emod]
  have hto : ∀ a b : Int, 0 ≤ a → 0 ≤ b →
      ((a + b) % Int.ofNat mersenne61).toNat = (a.toNat + b.toNat) % mersenne61 := by
    intro a b ha hb
    cases a with
    | ofNat na =>
        cases b with
        | ofNat nb => rfl
        | negSucc _ => omega
    | negSucc _ => omega
  exact hto _ _ hx hy

theorem intModP61_mul (x y : Int) :
    intModP61 (x * y) = (intModP61 x * intModP61 y) % mersenne61 := by
  unfold intModP61
  have hp : (0 : Int) < Int.ofNat mersenne61 := by decide
  have hx := Int.emod_nonneg x (by omega : Int.ofNat mersenne61 ≠ 0)
  have hy := Int.emod_nonneg y (by omega : Int.ofNat mersenne61 ≠ 0)
  rw [Int.mul_emod]
  have hto : ∀ a b : Int, 0 ≤ a → 0 ≤ b →
      ((a * b).emod (Int.ofNat mersenne61)).toNat = (a.toNat * b.toNat) % mersenne61 := by
    intro a b ha hb
    cases a with
    | ofNat na =>
        cases b with
        | ofNat nb => rfl
        | negSucc _ => omega
    | negSucc _ => omega
  exact hto _ _ hx hy

theorem phi_add_same_exp_hom (a b : Dyadic) (h : a.exp = b.exp) :
    phi (dyadicAddSameExp a b) = (phi a + phi b) % mersenne61 := by
  unfold phi dyadicAddSameExp
  rw [← h, intModP61_add]
  rw [Nat.mul_mod, Nat.mod_mod, ← Nat.mul_mod]
  rw [Nat.add_mul, Nat.add_mod]

theorem phi_mul_hom (a b : Dyadic) :
    phi (dyadicMul a b) = (phi a * phi b) % mersenne61 := by
  unfold phi dyadicMul
  dsimp only
  rw [intModP61_mul]
  rw [Nat.mul_mod (intModP61 a.mant * intModP61 b.mant % mersenne61), Nat.mod_mod]
  rw [← two_pow_mod_periodic (a.exp + b.exp), Nat.pow_add]
  rw [Nat.mul_mod (2 ^ a.exp) (2 ^ b.exp), two_pow_mod_periodic a.exp, two_pow_mod_periodic b.exp]
  rw [← Nat.mul_mod, ← Nat.mul_mod]
  conv => lhs; rw [Nat.mul_mod, ← Nat.mul_mod (2 ^ (a.exp % 61)) (2 ^ (b.exp % 61)), ← Nat.mul_mod]
  congr 1
  ac_rfl

theorem phi_scale_invariant (d : Dyadic) :
    phi { mant := d.mant * 2, exp := d.exp } =
    phi { mant := d.mant, exp := d.exp + 1 } := by
  unfold phi
  dsimp only
  rw [intModP61_mul]
  have h2 : intModP61 2 = 2 := by decide
  rw [h2, Nat.mul_mod (intModP61 d.mant * 2 % mersenne61), Nat.mod_mod, ← Nat.mul_mod]
  conv => rhs; rw [Nat.mul_mod, ← two_pow_mod_periodic (d.exp + 1), Nat.pow_succ, Nat.mul_mod (2 ^ d.exp) 2, two_pow_mod_periodic d.exp, ← Nat.mul_mod (2 ^ (d.exp % 61)) 2, ← Nat.mul_mod]
  congr 1
  ac_rfl

end PlanetaryMesh.Numerics
namespace PlanetaryMesh.Numerics.OnlineFlashAttentionDeterminism

def m4Product : Nat := 251 * 241 * 239 * 233
def m4Half : Nat := (m4Product - 1) / 2
def m5Product : Nat := m4Product * 229
def m5Half : Nat := (m5Product - 1) / 2
def q824One : Nat := 2 ^ 24
def exp2AtZero : Nat := 16777214
def exp2AtOne : Nat := 33554430

theorem rns4_int8_ceiling_exact :
    102800 * (128 * 128) <= m4Half := by
  decide

theorem rns4_int4_ceiling_exact :
    26316893 * (8 * 8) <= m4Half := by
  decide

theorem rns5_fp16_mantissa_ceiling_exact :
    92048 * (2047 * 2047) <= m5Half := by
  decide

theorem rns5_int8_ceiling_exact :
    23541283 * (128 * 128) <= m5Half := by
  decide

theorem exp2_nonpos_zero_fits_q824 :
    exp2AtZero <= q824One := by
  decide

theorem exp2_nonpos_shifted_fits_q824 (negShift : Nat) (h : 1 <= negShift) :
    exp2AtOne / (2 ^ negShift) <= q824One := by
  have hpow : 2 <= 2 ^ negShift := by
    have h1 : 2 ^ 1 <= 2 ^ negShift := Nat.pow_le_pow_right (by decide) h
    simpa using h1
  have hdiv : exp2AtOne / (2 ^ negShift) <= exp2AtOne / 2 :=
    Nat.div_le_div_left hpow (by decide)
  have hbase : exp2AtOne / 2 <= q824One := by decide
  exact Nat.le_trans hdiv hbase

def superAccMod : Nat := 2 ^ 72

def s72Add (a b : Nat) : Nat :=
  (a + b) % superAccMod

theorem s72Add_comm (a b : Nat) : s72Add a b = s72Add b a := by
  unfold s72Add
  rw [Nat.add_comm]

theorem s72Add_assoc (a b c : Nat) : s72Add (s72Add a b) c = s72Add a (s72Add b c) := by
  unfold s72Add
  rw [Nat.mod_add_mod, Nat.add_mod_mod, Nat.add_assoc]

structure BlockPartial where
  maxExp : Int
  denom : Nat
  num : Nat
  deriving DecidableEq

def mergePartial (a b : BlockPartial) : BlockPartial :=
  { maxExp := if a.maxExp >= b.maxExp then a.maxExp else b.maxExp
    denom := s72Add a.denom b.denom
    num := s72Add a.num b.num }

theorem mergePartial_comm (a b : BlockPartial) (heq : a.maxExp = b.maxExp) :
    mergePartial a b = mergePartial b a := by
  unfold mergePartial
  simp [heq, s72Add_comm]

theorem mergePartial_assoc (a b c : BlockPartial)
    (hab : a.maxExp = b.maxExp) (hbc : b.maxExp = c.maxExp) :
    mergePartial (mergePartial a b) c = mergePartial a (mergePartial b c) := by
  unfold mergePartial
  simp [hab, hbc, s72Add_assoc]

end PlanetaryMesh.Numerics.OnlineFlashAttentionDeterminism
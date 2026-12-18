namespace PlanetaryMesh.Numerics

def q824Scale : Nat := 2 ^ 24
def q824Shift : Nat := 24
def q824MaxInputAbs : Nat := 8 * q824Scale
def q824MaxCoeffAbs : Nat := 2 * q824Scale

theorem q824_scale_exact : q824Scale = 16777216 := rfl

def q824Mul (a b : Int) : Int :=
  (a * b).tdiv (Int.ofNat q824Scale)

def hornerQ824 (coeffs : List Int) (x : Int) : Int :=
  coeffs.foldl (fun acc c => q824Mul acc x + c) 0

theorem q824_intermediate_product_fits_i64 (acc x : Int)
    (hacc : acc.natAbs ≤ 16 * q824Scale)
    (hx : x.natAbs ≤ q824MaxInputAbs) :
    (acc * x).natAbs < 2 ^ 62 := by
  rw [Int.natAbs_mul]
  have h1 : acc.natAbs * x.natAbs ≤ (16 * q824Scale) * q824MaxInputAbs :=
    Nat.mul_le_mul hacc hx
  have h2 : (16 * q824Scale) * q824MaxInputAbs < 2 ^ 62 := by decide
  exact Nat.lt_of_le_of_lt h1 h2

theorem horner_q824_deterministic (c1 c2 : List Int) (x1 x2 : Int)
    (hc : c1 = c2) (hx : x1 = x2) :
    hornerQ824 c1 x1 = hornerQ824 c2 x2 := by
  rw [hc, hx]

end PlanetaryMesh.Numerics
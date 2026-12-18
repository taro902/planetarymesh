namespace PlanetaryMesh.Numerics

def primes8 : List Nat := [251, 241, 239, 233, 229, 227, 223, 211]
def primes4 : List Nat := [251, 241, 239, 233]

def M8 : Nat := primes8.foldl (· * ·) 1
def M4 : Nat := primes4.foldl (· * ·) 1
def halfM8 : Nat := (M8 - 1) / 2

def kTileRns : Nat := 1024
def kSplitMax : Nat := 8192
def maxCenteredResidue : Nat := 125
def fp32ExactIntLimit : Nat := 2 ^ 24

theorem m8_exact_value : M8 = 8239355544127721383 := by decide

theorem m4_exact_value : M4 = 3368562317 := by decide

theorem half_m8_exact_value : halfM8 = 4119677772063860691 := by decide

theorem m8_odd_half_identity : 2 * halfM8 + 1 = M8 := by decide

theorem rns_fma_tile_exact_fp32 :
    kTileRns * maxCenteredResidue * maxCenteredResidue < fp32ExactIntLimit := by
  decide

theorem rns_fma_tile_headroom :
    fp32ExactIntLimit - kTileRns * maxCenteredResidue * maxCenteredResidue = 777216 := by
  decide

theorem rns_split_k_no_overflow (k : Nat) (hk : k ≤ kSplitMax) :
    k * (2 ^ 48) < halfM8 := by
  have h1 : k * (2 ^ 48) ≤ kSplitMax * (2 ^ 48) := Nat.mul_le_mul_right (2 ^ 48) hk
  have h2 : kSplitMax * (2 ^ 48) < halfM8 := by decide
  exact Nat.lt_of_le_of_lt h1 h2

def primeAt (i : Fin 8) : Nat :=
  match i.val with
  | 0 => 251
  | 1 => 241
  | 2 => 239
  | 3 => 233
  | 4 => 229
  | 5 => 227
  | 6 => 223
  | _ => 211

theorem primes8_pairwise_coprime :
    ∀ i j : Fin 8, i ≠ j → Nat.gcd (primeAt i) (primeAt j) = 1 := by
  decide

theorem rns_residue_add_hom (a b m : Nat) :
    (a + b) % m = ((a % m) + (b % m)) % m :=
  Nat.add_mod a b m

theorem rns_residue_mul_hom (a b m : Nat) :
    (a * b) % m = ((a % m) * (b % m)) % m :=
  Nat.mul_mod a b m

end PlanetaryMesh.Numerics
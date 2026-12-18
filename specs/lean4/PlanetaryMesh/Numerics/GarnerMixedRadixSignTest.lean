import PlanetaryMesh.Numerics.RnsCrtEightPrimes

namespace PlanetaryMesh.Numerics

def p61 : Nat := 2 ^ 61 - 1
def m8ModP61 : Nat := 1321826516486639530

def halfThresholds : List Nat := [125, 120, 119, 116, 114, 113, 111, 105]

def prefixModP61 : List Nat :=
  [ 1,
    251,
    60491,
    14457349,
    3368562317,
    771400770593,
    175107974924611,
    39049078408188253 ]

def garnerInv (j i : Fin 8) : Nat :=
  match i.val, j.val with
  | 1, 0 => 217
  | 2, 0 => 20  | 2, 1 => 120
  | 3, 0 => 13  | 3, 1 => 204 | 3, 2 => 39
  | 4, 0 => 177 | 4, 1 => 210 | 4, 2 => 23 | 4, 3 => 172
  | 5, 0 => 123 | 5, 1 => 146 | 5, 2 => 19 | 5, 3 => 38  | 5, 4 => 114
  | 6, 0 => 8   | 6, 1 => 62  | 6, 2 => 14 | 6, 3 => 67  | 6, 4 => 186 | 6, 5 => 56
  | 7, 0 => 153 | 7, 1 => 204 | 7, 2 => 98 | 7, 3 => 48  | 7, 4 => 129 | 7, 5 => 66 | 7, 6 => 88
  | _, _ => 0

theorem garner_inverses_exact :
    ∀ i j : Fin 8, j.val < i.val →
      (primeAt j * garnerInv j i) % primeAt i = 1 := by
  decide

def mixedRadixEval : List Nat → List Nat → Nat
  | [], _ => 0
  | _, [] => 0
  | d :: ds, m :: ms => d + m * mixedRadixEval ds ms

theorem telescoping_half_m8_exact :
    mixedRadixEval halfThresholds primes8 = halfM8 := by
  decide

theorem m8_mod_p61_table_exact : M8 % p61 = m8ModP61 := by decide

theorem prefix_products_mod_p61_exact :
    prefixModP61 =
      [ 1 % p61,
        251 % p61,
        (251 * 241) % p61,
        (251 * 241 * 239) % p61,
        (251 * 241 * 239 * 233) % p61,
        (251 * 241 * 239 * 233 * 229) % p61,
        (251 * 241 * 239 * 233 * 229 * 227) % p61,
        (251 * 241 * 239 * 233 * 229 * 227 * 223) % p61 ] := by
  decide

def mixedRadixGt (xs ys : List Nat) : Bool :=
  match xs, ys with
  | [], [] => false
  | a :: as, b :: bs =>
      if mixedRadixGt as bs then true
      else if mixedRadixGt bs as then false
      else decide (a > b)
  | _, _ => false
termination_by xs.length + ys.length

theorem mixed_radix_bound :
    ∀ (ds ms : List Nat) (hlen : ds.length = ms.length),
      (∀ i (hi : i < ds.length), ds[i] < ms[i]'(hlen ▸ hi)) →
      mixedRadixEval ds ms < ms.foldl (· * ·) 1 := by
  intro ds
  induction ds with
  | nil =>
      intro ms hlen _
      cases ms with
      | nil => simp [mixedRadixEval]
      | cons _ _ => simp at hlen
  | cons d ds ih =>
      intro ms hlen hlt
      cases ms with
      | nil => simp at hlen
      | cons m ms =>
          simp only [mixedRadixEval]
          have hlen' : ds.length = ms.length := by simp at hlen; omega
          have hd : d < m := hlt 0 (by simp)
          have htail : ∀ i (hi : i < ds.length), ds[i] < ms[i]'(by omega) := by
            intro i hi
            exact hlt (i + 1) (by simp; omega)
          have hrec := ih ms hlen' htail
          have hfold : (m :: ms).foldl (· * ·) 1 = m * ms.foldl (· * ·) 1 := by
            clear ih hlen hlt hlen' hd htail hrec
            have aux : ∀ (acc : Nat) (l : List Nat), l.foldl (· * ·) acc = acc * l.foldl (· * ·) 1 := by
              intro acc l
              induction l generalizing acc with
              | nil => simp
              | cons x xs ihl =>
                  simp only [List.foldl]
                  rw [ihl (acc * x), ihl (1 * x), Nat.one_mul, Nat.mul_assoc]
            simp only [List.foldl, Nat.one_mul]
            exact aux m ms
          rw [hfold]
          have hmul : m * (mixedRadixEval ds ms + 1) ≤ m * ms.foldl (· * ·) 1 :=
            Nat.mul_le_mul_left m hrec
          rw [Nat.mul_add, Nat.mul_one] at hmul
          omega

end PlanetaryMesh.Numerics
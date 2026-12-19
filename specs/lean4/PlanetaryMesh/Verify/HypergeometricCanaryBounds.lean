namespace PlanetaryMesh.Verify

def choose : Nat → Nat → Nat
  | _, 0 => 1
  | 0, _ + 1 => 0
  | n + 1, k + 1 => choose n k + choose n (k + 1)

theorem choose_eq_zero_of_lt {n k : Nat} (h : n < k) : choose n k = 0 := by
  induction n generalizing k with
  | zero =>
      cases k with
      | zero => omega
      | succ k' => rfl
  | succ n ih =>
      cases k with
      | zero => omega
      | succ k' =>
          simp only [choose]
          rw [ih (by omega), ih (by omega)]

theorem lazy_cheater_100pct_caught (n c : Nat) (hc : 0 < c) :
    choose n (n + c) = 0 :=
  choose_eq_zero_of_lt (by omega)

theorem hypergeometric_factor_monotone (n c j : Nat) (hj : j ≤ n) :
    (n - j) * (n + c) ≤ n * (n + c - j) := by
  have h1 : (n - j) * (n + c) + j * (n + c) = n * (n + c) := by
    rw [← Nat.add_mul, Nat.sub_add_cancel hj]
  have h2 : n * (n + c - j) + n * j = n * (n + c) := by
    rw [← Nat.mul_add, Nat.sub_add_cancel (by omega)]
  have h3 : n * j ≤ j * (n + c) := by
    rw [Nat.mul_comm n j]
    exact Nat.mul_le_mul_left j (Nat.le_add_right n c)
  omega

theorem canary_single_batch_10pct_gt_95pct :
    (1000 ^ 103) * 20 < 1030 ^ 103 := by
  decide

theorem bisection_6round_coverage :
    (16 ^ 3) * (16 ^ 3) = 16777216 := rfl

end PlanetaryMesh.Verify
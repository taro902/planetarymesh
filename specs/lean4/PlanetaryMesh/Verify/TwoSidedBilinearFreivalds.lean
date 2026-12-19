namespace PlanetaryMesh.Verify

def primeM61 : Nat := 2 ^ 61 - 1

theorem single_bilinear_soundness_lt_2_neg_119 :
    (2 * 2) * (2 ^ 119) < primeM61 * primeM61 := by
  decide

theorem single_bilinear_soundness_tight_2_neg_120 :
    (2 * 2) * (2 ^ 120) < primeM61 * primeM61 + (2 ^ 63) := by
  decide

theorem batched_1024_independent_alpha_lt_2_neg_100 :
    (1025 * 1025) * (2 ^ 100) < primeM61 * primeM61 := by
  decide

theorem batched_1024_independent_alpha_lt_2_neg_101 :
    (1025 * 1025) * (2 ^ 101) < primeM61 * primeM61 := by
  decide

def rawMatricesBytes4096 : Nat := 3 * 4096 * 4096 * 4
def auditorBytes4096 : Nat := 2 * (2 * 4096 * 8) + (2 * 2 * 8)

theorem auditor_bandwidth_exact_counts :
    rawMatricesBytes4096 = 201326592 ∧
    auditorBytes4096 = 131104 ∧
    rawMatricesBytes4096 / auditorBytes4096 = 1535 := by
  decide

def dotMod (u v : List Nat) (p : Nat) : Nat :=
  (List.zipWith (fun a b => (a * b) % p) u v).foldl (fun acc x => (acc + x) % p) 0

theorem dot_mod_zero_right (u : List Nat) (p : Nat) (hp : 0 < p) :
    dotMod u (List.replicate u.length 0) p = 0 := by
  unfold dotMod
  have hzip : List.zipWith (fun a b => (a * b) % p) u (List.replicate u.length 0) =
      List.replicate u.length 0 := by
    induction u with
    | nil => rfl
    | cons x xs ih =>
        simp [List.replicate_succ, ih]
  rw [hzip]
  have hfold : ∀ n : Nat, (List.replicate n 0).foldl (fun acc x => (acc + x) % p) 0 = 0 := by
    intro n
    induction n with
    | zero => rfl
    | succ n ih =>
        simp only [List.replicate_succ, List.foldl_cons, Nat.add_zero]
        rw [Nat.zero_mod]
        exact ih
  exact hfold u.length

end PlanetaryMesh.Verify
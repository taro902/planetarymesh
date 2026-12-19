namespace PlanetaryMesh.Verify.WhirRateShrinkingSoundness

def P61 : Nat := 2305843009213693951

def pcdLeaves : Nat -> Nat
  | 0 => 1
  | d + 1 => 4 * pcdLeaves d

theorem p61_eq_mersenne : P61 = 2 ^ 61 - 1 := by
  unfold P61
  omega

theorem whir_round0_soundness : 2 ^ 20 * 4 ^ 40 = 2 ^ 100 := by
  let hbase : (4 : Nat) = 2 ^ 2 := by omega
  rw [hbase, (Nat.pow_mul 2 2 40).symm, (Nat.pow_add 2 20 (2 * 40)).symm]

theorem whir_round1_soundness : 2 ^ 20 * 32 ^ 16 = 2 ^ 100 := by
  let hbase : (32 : Nat) = 2 ^ 5 := by omega
  rw [hbase, (Nat.pow_mul 2 5 16).symm, (Nat.pow_add 2 20 (5 * 16)).symm]

theorem whir_round2_soundness : 2 ^ 20 * 64 ^ 14 = 2 ^ 104 := by
  let hbase : (64 : Nat) = 2 ^ 6 := by omega
  rw [hbase, (Nat.pow_mul 2 6 14).symm, (Nat.pow_add 2 20 (6 * 14)).symm]

theorem whir_all_rounds_at_least_100bit :
    And (2 ^ 100 <= 2 ^ 20 * 4 ^ 40)
      (And (2 ^ 100 <= 2 ^ 20 * 32 ^ 16)
        (2 ^ 100 <= 2 ^ 20 * 64 ^ 14)) := by
  refine And.intro ?_ (And.intro ?_ ?_)
  · rw [whir_round0_soundness]
    exact Nat.le_refl _
  · rw [whir_round1_soundness]
    exact Nat.le_refl _
  · rw [whir_round2_soundness]
    exact Nat.pow_le_pow_right (by omega) (by omega)

theorem ccs_eps_strictly_below_2_neg_116 : 44 * 2 ^ 116 < P61 * P61 := by
  let h_p61_lb : 7 * 2 ^ 58 <= P61 := by
    unfold P61
    omega
  let h_sq_lb : (7 * 2 ^ 58) * (7 * 2 ^ 58) <= P61 * P61 :=
    Nat.mul_le_mul h_p61_lb h_p61_lb
  let h_49 : (7 * 2 ^ 58) * (7 * 2 ^ 58) = 49 * 2 ^ 116 := by
    calc
      (7 * 2 ^ 58) * (7 * 2 ^ 58)
          = 7 * (2 ^ 58 * (7 * 2 ^ 58)) := by rw [Nat.mul_assoc]
      _   = 7 * (7 * (2 ^ 58 * 2 ^ 58)) := by
              rw [Nat.mul_left_comm (2 ^ 58) 7 (2 ^ 58)]
      _   = (7 * 7) * (2 ^ 58 * 2 ^ 58) := by
              rw [(Nat.mul_assoc 7 7 (2 ^ 58 * 2 ^ 58)).symm]
      _   = 49 * 2 ^ 116 := by
              rw [(Nat.pow_add 2 58 58).symm]
  let h_pos : 0 < 2 ^ 116 := Nat.pow_pos (by omega)
  let h_44_lt_49 : 44 * 2 ^ 116 < 49 * 2 ^ 116 :=
    Nat.mul_lt_mul_of_pos_right (by omega) h_pos
  rw [h_49.symm] at h_44_lt_49
  exact Nat.lt_of_lt_of_le h_44_lt_49 h_sq_lb

theorem pcd_4ary_dag_covers_pow4_leaves (d : Nat) : pcdLeaves d = 4 ^ d := by
  induction d with
  | zero =>
    rfl
  | succ k ih =>
    unfold pcdLeaves
    rw [ih, Nat.pow_succ, Nat.mul_comm]

theorem pcd_4ary_dag_depth_positive (d : Nat) : 0 < pcdLeaves d := by
  rw [pcd_4ary_dag_covers_pow4_leaves]
  exact Nat.pow_pos (by omega)

end PlanetaryMesh.Verify.WhirRateShrinkingSoundness

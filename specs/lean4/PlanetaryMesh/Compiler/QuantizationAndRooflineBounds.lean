namespace PlanetaryMesh.Compiler.QuantizationAndRooflineBounds

def sumList : List Nat -> Nat
  | [] => 0
  | x :: xs => x + sumList xs

def listLen : List Nat -> Nat
  | [] => 0
  | _ :: xs => 1 + listLen xs

def allTwiceLe (cap : Nat) : List Nat -> Prop
  | [] => True
  | e :: rest => And (2 * e <= cap) (allTwiceLe cap rest)

theorem q2_scalar_error_twice_le_step (err stepS : Nat) (h : 2 * err <= stepS) :
    err <= stepS / 2 := by
  omega

theorem q2_twice_sum_le_len_mul_cap
    (cap : Nat) (errs : List Nat) (hAll : allTwiceLe cap errs) :
    2 * sumList errs <= listLen errs * cap := by
  induction errs with
  | nil =>
      unfold sumList listLen
      rw [Nat.zero_mul, Nat.mul_zero]
      exact Nat.le_refl 0
  | cons e rest ih =>
      unfold sumList listLen
      let he : 2 * e <= cap := hAll.left
      let hrest : allTwiceLe cap rest := hAll.right
      let hrec : 2 * sumList rest <= listLen rest * cap := ih hrest
      calc
        2 * (e + sumList rest)
            = 2 * e + 2 * sumList rest := Nat.mul_add 2 e (sumList rest)
        _   <= cap + listLen rest * cap := Nat.add_le_add he hrec
        _   = 1 * cap + listLen rest * cap := by rw [Nat.one_mul]
        _   = (1 + listLen rest) * cap := by rw [Nat.add_mul]

theorem q2_k_dim_cumulative_bound
    (k stepX wMax : Nat) (errs : List Nat)
    (hLen : listLen errs = k)
    (hAll : allTwiceLe (stepX * wMax + 2) errs) :
    And (2 * sumList errs <= k * (stepX * wMax + 2))
      (sumList errs <= (k * (stepX * wMax + 2)) / 2) := by
  let hRaw : 2 * sumList errs <= listLen errs * (stepX * wMax + 2) :=
    q2_twice_sum_le_len_mul_cap (stepX * wMax + 2) errs hAll
  let hLeft : 2 * sumList errs <= k * (stepX * wMax + 2) := by
    rw [hLen] at hRaw
    exact hRaw
  let hRight : sumList errs <= (k * (stepX * wMax + 2)) / 2 := by
    omega
  exact And.intro hLeft hRight

theorem q824_dot_error_bound (k sx wmax : Nat) :
    k * (sx * wmax / 2 + 1) <= k * sx * wmax / 2 + k := by
  let a : Nat := sx * wmax
  let hHalf : 2 * (a / 2) <= a := by omega
  let hMul : k * (2 * (a / 2)) <= k * a := Nat.mul_le_mul_left k hHalf
  let hTwo : 2 * (k * (a / 2)) <= k * a := by
    calc
      2 * (k * (a / 2)) = (2 * k) * (a / 2) := (Nat.mul_assoc 2 k (a / 2)).symm
      _ = (k * 2) * (a / 2) := by rw [Nat.mul_comm 2 k]
      _ = k * (2 * (a / 2)) := Nat.mul_assoc k 2 (a / 2)
      _ <= k * a := hMul
  let hDiv : k * (a / 2) <= (k * a) / 2 := by omega
  let hAssoc : k * a = k * sx * wmax := (Nat.mul_assoc k sx wmax).symm
  rw [hAssoc] at hDiv
  calc
    k * (sx * wmax / 2 + 1) = k * (a / 2) + k * 1 := Nat.mul_add k (a / 2) 1
    _ = k * (a / 2) + k := by rw [Nat.mul_one k]
    _ <= k * sx * wmax / 2 + k := Nat.add_le_add hDiv (Nat.le_refl k)

def maxU63 : Nat := 2 ^ 63
def maxU72 : Nat := 2 ^ 72

theorem s72_shr1_monotone_shift (v k : Nat) (h : v < 2 ^ (63 + k)) :
    v / (2 ^ k) < maxU63 := by
  unfold maxU63
  let hMul : v < 2 ^ 63 * 2 ^ k := by
    rw [Nat.pow_add 2 63 k] at h
    exact h
  exact Nat.div_lt_of_lt_mul (by rw [Nat.mul_comm]; exact hMul)

theorem s72_shr9_fits_u63 (v : Nat) (h : v < maxU72) :
    v / (2 ^ 9) < maxU63 := by
  unfold maxU72 at h
  exact s72_shr1_monotone_shift v 9 h

theorem s72_shr1_step_halves (v : Nat) : v / 2 <= v := by
  omega

theorem s72_shr1_shift_compose (v k : Nat) :
    (v / (2 ^ k)) / 2 = v / (2 ^ (k + 1)) := by
  rw [Nat.div_div_eq_div_mul, (Nat.pow_succ 2 k).symm]

def minSmemBytes : Nat := 2048
def maxSmemBytes : Nat := 16384
def maxDispatchUs : Nat := 300

def tileSmemBytes (bm bn bk elemBytes : Nat) : Nat :=
  (bm * bk + bk * bn) * elemBytes

def tileValidEnvelope (bm bn bk elemBytes : Nat) : Prop :=
  And (minSmemBytes <= tileSmemBytes bm bn bk elemBytes)
    (And (tileSmemBytes bm bn bk elemBytes <= maxSmemBytes)
      (tileSmemBytes bm bn bk elemBytes % 16 = 0))

theorem candidate_tiles_in_smem_envelope :
    And (tileValidEnvelope 16 16 16 4)
      (And (tileValidEnvelope 32 32 16 4)
        (And (tileValidEnvelope 64 32 16 4)
          (tileValidEnvelope 64 64 8 4))) := by
  unfold tileValidEnvelope tileSmemBytes minSmemBytes maxSmemBytes
  decide

def microbatchCount (estUs : Nat) : Nat :=
  if estUs = 0 then 1 else (estUs + maxDispatchUs - 1) / maxDispatchUs

theorem microbatch_count_pos (estUs : Nat) : 1 <= microbatchCount estUs := by
  unfold microbatchCount maxDispatchUs
  split <;> omega

theorem microbatch_capacity_covers (estUs : Nat) :
    estUs <= microbatchCount estUs * maxDispatchUs := by
  unfold microbatchCount maxDispatchUs
  split <;> omega

theorem microbatch_per_batch_le_300 (estUs : Nat) :
    let b : Nat := if estUs = 0 then 1 else (estUs + maxDispatchUs - 1) / maxDispatchUs
    (estUs + b - 1) / b <= maxDispatchUs := by
  intro b
  let hbPos : 1 <= b := microbatch_count_pos estUs
  let hCover : estUs <= b * maxDispatchUs := microbatch_capacity_covers estUs
  let hNum : estUs + b - 1 < b * (maxDispatchUs + 1) := by
    rw [Nat.mul_add b maxDispatchUs 1, Nat.mul_one b]
    omega
  let hDiv : (estUs + b - 1) / b < maxDispatchUs + 1 :=
    Nat.div_lt_of_lt_mul hNum
  omega

end PlanetaryMesh.Compiler.QuantizationAndRooflineBounds

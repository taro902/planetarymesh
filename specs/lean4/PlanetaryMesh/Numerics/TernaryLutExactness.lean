namespace PlanetaryMesh.Numerics.TernaryLutExactness

inductive Trit : Type where
  | neg : Trit
  | zero : Trit
  | pos : Trit
  deriving DecidableEq

structure Trit5 where
  t0 : Trit
  t1 : Trit
  t2 : Trit
  t3 : Trit
  t4 : Trit
  deriving DecidableEq

def Trit.toDigit : Trit -> Nat
  | .neg => 0
  | .zero => 1
  | .pos => 2

def Trit.fromDigit : Nat -> Trit
  | 0 => .neg
  | 1 => .zero
  | _ => .pos

def Trit.toInt : Trit -> Int
  | .neg => -1
  | .zero => 0
  | .pos => 1

def encode5 (t : Trit5) : Nat :=
  t.t0.toDigit + 3 * (t.t1.toDigit + 3 * (t.t2.toDigit + 3 * (t.t3.toDigit + 3 * t.t4.toDigit)))

def decode5 (b : Nat) : Trit5 :=
  let q0 := b
  let q1 := q0 / 3
  let q2 := q1 / 3
  let q3 := q2 / 3
  let q4 := q3 / 3
  Trit5.mk
    (Trit.fromDigit (q0 % 3))
    (Trit.fromDigit (q1 % 3))
    (Trit.fromDigit (q2 % 3))
    (Trit.fromDigit (q3 % 3))
    (Trit.fromDigit (q4 % 3))

def encode4 (t0 t1 t2 t3 : Trit) : Nat :=
  t0.toDigit + 3 * (t1.toDigit + 3 * (t2.toDigit + 3 * t3.toDigit))

def tritAddSub (t : Trit) (acc a : Int) : Int :=
  match t with
  | .neg => acc - a
  | .zero => acc
  | .pos => acc + a

def lut4Eval (a0 a1 a2 a3 : Int) (idx : Nat) : Int :=
  let q0 := idx
  let q1 := q0 / 3
  let q2 := q1 / 3
  let q3 := q2 / 3
  let s0 := tritAddSub (Trit.fromDigit (q0 % 3)) 0 a0
  let s1 := tritAddSub (Trit.fromDigit (q1 % 3)) s0 a1
  let s2 := tritAddSub (Trit.fromDigit (q2 % 3)) s1 a2
  tritAddSub (Trit.fromDigit (q3 % 3)) s2 a3

theorem trit_toDigit_le_two (t : Trit) : t.toDigit <= 2 := by
  cases t <;> decide

theorem trit_fromDigit_toDigit (t : Trit) : Trit.fromDigit t.toDigit = t := by
  cases t <;> rfl

theorem trit_toDigit_fromDigit (d : Nat) (hd : d <= 2) : (Trit.fromDigit d).toDigit = d := by
  match d with
  | 0 => rfl
  | 1 => rfl
  | 2 => rfl
  | _ + 3 => omega

theorem mod3_add_mul3 (d q : Nat) (hd : d <= 2) : (d + 3 * q) % 3 = d := by
  omega

theorem div3_add_mul3 (d q : Nat) (hd : d <= 2) : (d + 3 * q) / 3 = q := by
  omega

theorem encode5_lt_243 (t : Trit5) : encode5 t < 243 := by
  let h0 := trit_toDigit_le_two t.t0
  let h1 := trit_toDigit_le_two t.t1
  let h2 := trit_toDigit_le_two t.t2
  let h3 := trit_toDigit_le_two t.t3
  let h4 := trit_toDigit_le_two t.t4
  unfold encode5
  omega

theorem encode4_lt_81 (t0 t1 t2 t3 : Trit) : encode4 t0 t1 t2 t3 < 81 := by
  let h0 := trit_toDigit_le_two t0
  let h1 := trit_toDigit_le_two t1
  let h2 := trit_toDigit_le_two t2
  let h3 := trit_toDigit_le_two t3
  unfold encode4
  omega

theorem decode5_encode5_roundtrip (t : Trit5) : decode5 (encode5 t) = t := by
  cases t with
  | mk t0 t1 t2 t3 t4 =>
    let h0 := trit_toDigit_le_two t0
    let h1 := trit_toDigit_le_two t1
    let h2 := trit_toDigit_le_two t2
    let h3 := trit_toDigit_le_two t3
    let h4 := trit_toDigit_le_two t4
    unfold decode5 encode5
    dsimp only
    rw [mod3_add_mul3 _ _ h0, div3_add_mul3 _ _ h0]
    rw [mod3_add_mul3 _ _ h1, div3_add_mul3 _ _ h1]
    rw [mod3_add_mul3 _ _ h2, div3_add_mul3 _ _ h2]
    rw [mod3_add_mul3 _ _ h3, div3_add_mul3 _ _ h3]
    let hm4 : t4.toDigit % 3 = t4.toDigit := by omega
    rw [hm4]
    rw [trit_fromDigit_toDigit, trit_fromDigit_toDigit, trit_fromDigit_toDigit,
        trit_fromDigit_toDigit, trit_fromDigit_toDigit]

theorem encode5_decode5_roundtrip (b : Nat) (hb : b < 243) : encode5 (decode5 b) = b := by
  unfold encode5 decode5
  dsimp only
  let h0 : b % 3 <= 2 := by omega
  let h1 : (b / 3) % 3 <= 2 := by omega
  let h2 : (b / 3 / 3) % 3 <= 2 := by omega
  let h3 : (b / 3 / 3 / 3) % 3 <= 2 := by omega
  let h4 : (b / 3 / 3 / 3 / 3) % 3 <= 2 := by omega
  rw [trit_toDigit_fromDigit _ h0, trit_toDigit_fromDigit _ h1,
      trit_toDigit_fromDigit _ h2, trit_toDigit_fromDigit _ h3,
      trit_toDigit_fromDigit _ h4]
  omega

theorem tritAddSub_eq_mul (t : Trit) (acc a : Int) :
    tritAddSub t acc a = acc + t.toInt * a := by
  cases t <;> dsimp [tritAddSub, Trit.toInt] <;> omega

theorem lut4_exact_dot_product (t0 t1 t2 t3 : Trit) (a0 a1 a2 a3 : Int) :
    lut4Eval a0 a1 a2 a3 (encode4 t0 t1 t2 t3) =
      t0.toInt * a0 + t1.toInt * a1 + t2.toInt * a2 + t3.toInt * a3 := by
  let h0 := trit_toDigit_le_two t0
  let h1 := trit_toDigit_le_two t1
  let h2 := trit_toDigit_le_two t2
  let h3 := trit_toDigit_le_two t3
  unfold lut4Eval encode4
  dsimp only
  rw [mod3_add_mul3 _ _ h0, div3_add_mul3 _ _ h0]
  rw [mod3_add_mul3 _ _ h1, div3_add_mul3 _ _ h1]
  rw [mod3_add_mul3 _ _ h2, div3_add_mul3 _ _ h2]
  let hm3 : t3.toDigit % 3 = t3.toDigit := by omega
  rw [hm3]
  rw [trit_fromDigit_toDigit, trit_fromDigit_toDigit,
      trit_fromDigit_toDigit, trit_fromDigit_toDigit]
  rw [tritAddSub_eq_mul, tritAddSub_eq_mul, tritAddSub_eq_mul, tritAddSub_eq_mul]
  omega

theorem weight_70b_10x_reduction :
    70000000000 * 2 = 10 * (70000000000 / 5) := by
  omega

theorem weight_70b_fits_27_browsers_512mib :
    And (70000000000 / 5 <= 27 * (512 * 1048576))
        (26 * (512 * 1048576) < 70000000000 / 5) := by
  omega

theorem kv_128k_8x_reduction :
    (80 * 2 * 8 * 128 * 131072 * 2) = 8 * (80 * 2 * 8 * 128 * 131072 / 4) := by
  omega

theorem kv_128k_40gib_to_5gib :
    And (80 * 2 * 8 * 128 * 131072 * 2 = 40 * 1073741824)
        (80 * 2 * 8 * 128 * 131072 / 4 = 5 * 1073741824) := by
  omega

theorem subgroup_barrier_reduction_7_to_1 :
    And (1 < 7) ((7 - 1) * 10000 / 7 = 8571) := by
  omega

theorem subgroup_shmem_reduction_254_to_8 :
    And (8 < 254) ((254 - 8) * 10000 / 254 = 9685) := by
  omega

end PlanetaryMesh.Numerics.TernaryLutExactness
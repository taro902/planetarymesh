From Coq Require Import ZArith Lia.

Open Scope Z_scope.

Definition p61 : Z := 2305843009213693951.
Definition k61 : Z := 576460752303423487.

Lemma p61_pos : p61 > 0.
Proof.
  unfold p61. lia.
Qed.

Lemma p61_neq_0 : p61 <> 0.
Proof.
  unfold p61. lia.
Qed.

Lemma p61_mod_4 : p61 mod 4 = 3.
Proof.
  vm_compute. reflexivity.
Qed.

Lemma p61_minus_1_factor : p61 - 1 = 2 * (2 * k61 + 1).
Proof.
  vm_compute. reflexivity.
Qed.

Lemma zpow_mod_compat : forall a b m n : Z,
  m <> 0 -> 0 <= n -> a mod m = b mod m -> (a ^ n) mod m = (b ^ n) mod m.
Proof.
  intros a b m n Hm Hn Hab.
  pattern n.
  apply natlike_ind; [| | exact Hn].
  - reflexivity.
  - intros x Hx IH.
    rewrite !Z.pow_succ_r by lia.
    rewrite Z.mul_mod by exact Hm.
    rewrite Hab, IH.
    rewrite <- Z.mul_mod by exact Hm.
    reflexivity.
Qed.

Lemma neg_one_pow_even : forall k : Z, 0 <= k -> (-1) ^ (2 * k) = 1.
Proof.
  intros k Hk.
  rewrite Z.pow_mul_r by lia.
  replace ((-1) ^ 2) with 1 by reflexivity.
  apply Z.pow_1_l.
  exact Hk.
Qed.

Lemma neg_one_pow_odd : forall k : Z, 0 <= k -> (-1) ^ (2 * k + 1) = -1.
Proof.
  intros k Hk.
  rewrite Z.pow_add_r by lia.
  rewrite neg_one_pow_even by exact Hk.
  rewrite Z.pow_1_r.
  reflexivity.
Qed.

Lemma sqr_eq_neg_one_mod : forall x : Z,
  (x * x + 1) mod p61 = 0 -> (x * x) mod p61 = (-1) mod p61.
Proof.
  intros x H.
  apply Z.mod_divide in H; [| exact p61_neq_0].
  destruct H as [q Hq].
  assert (Heq : x * x = -1 + q * p61) by lia.
  rewrite Heq.
  rewrite Z.mod_add by exact p61_neq_0.
  reflexivity.
Qed.

Theorem no_sqrt_minus_one_mod_p61 : forall x : Z,
  (x * x + 1) mod p61 = 0 ->
  (x ^ (p61 - 1)) mod p61 = 1 ->
  False.
Proof.
  intros x Hsq Hfermat.
  assert (Hk : 0 <= k61) by (unfold k61; lia).
  assert (Hodd : 0 <= 2 * k61 + 1) by lia.
  rewrite p61_minus_1_factor in Hfermat.
  rewrite Z.pow_mul_r in Hfermat by lia.
  rewrite Z.pow_2_r in Hfermat.
  apply sqr_eq_neg_one_mod in Hsq.
  pose proof (zpow_mod_compat (x * x) (-1) p61 (2 * k61 + 1) p61_neq_0 Hodd Hsq) as Hpow.
  rewrite neg_one_pow_odd in Hpow by exact Hk.
  rewrite Hpow in Hfermat.
  vm_compute in Hfermat.
  discriminate Hfermat.
Qed.

Definition m61_add (a b : Z) : Z := (a + b) mod p61.
Definition m61_sub (a b : Z) : Z := (a - b) mod p61.
Definition m61_mul (a b : Z) : Z := (a * b) mod p61.

Definition Ext2 : Type := (Z * Z)%type.

Definition ext2_zero : Ext2 := (0, 0).
Definition ext2_one : Ext2 := (1, 0).

Definition ext2_canon (u : Ext2) : Ext2 :=
  (fst u mod p61, snd u mod p61).

Definition ext2_add (u v : Ext2) : Ext2 :=
  (m61_add (fst u) (fst v), m61_add (snd u) (snd v)).

Definition ext2_sub (u v : Ext2) : Ext2 :=
  (m61_sub (fst u) (fst v), m61_sub (snd u) (snd v)).

Definition ext2_neg (u : Ext2) : Ext2 :=
  ((- fst u) mod p61, (- snd u) mod p61).

Definition ext2_mul (u v : Ext2) : Ext2 :=
  (m61_sub (m61_mul (fst u) (fst v)) (m61_mul (snd u) (snd v)),
   m61_add (m61_mul (fst u) (snd v)) (m61_mul (snd u) (fst v))).

Definition ext2_mul_karatsuba (u v : Ext2) : Ext2 :=
  let t0 := m61_mul (fst u) (fst v) in
  let t1 := m61_mul (snd u) (snd v) in
  let sa := m61_add (fst u) (snd u) in
  let sb := m61_add (fst v) (snd v) in
  let t2 := m61_mul sa sb in
  (m61_sub t0 t1, m61_sub t2 (m61_add t0 t1)).

Definition ext2_sqr (u : Ext2) : Ext2 :=
  let sa := m61_add (fst u) (snd u) in
  let da := m61_sub (fst u) (snd u) in
  let p01 := m61_mul (fst u) (snd u) in
  (m61_mul sa da, m61_add p01 p01).

Definition ext2_norm (u : Ext2) : Z :=
  m61_add (m61_mul (fst u) (fst u)) (m61_mul (snd u) (snd u)).

Definition ext2_scale (s : Z) (u : Ext2) : Ext2 :=
  (m61_mul s (fst u), m61_mul s (snd u)).

Definition ext2_conj (u : Ext2) : Ext2 :=
  (fst u mod p61, (- snd u) mod p61).

Lemma mod_add_congr : forall a a' b b' m,
  a mod m = a' mod m -> b mod m = b' mod m -> (a + b) mod m = (a' + b') mod m.
Proof. intros a a' b b' m Ha Hb. rewrite Zplus_mod, Ha, Hb, <- Zplus_mod. reflexivity. Qed.

Lemma mod_sub_congr : forall a a' b b' m,
  a mod m = a' mod m -> b mod m = b' mod m -> (a - b) mod m = (a' - b') mod m.
Proof. intros a a' b b' m Ha Hb. rewrite Zminus_mod, Ha, Hb, <- Zminus_mod. reflexivity. Qed.

Lemma mod_mul_congr : forall a a' b b' m,
  a mod m = a' mod m -> b mod m = b' mod m -> (a * b) mod m = (a' * b') mod m.
Proof. intros a a' b b' m Ha Hb. rewrite Zmult_mod, Ha, Hb, <- Zmult_mod. reflexivity. Qed.

Ltac strip_inner_mod :=
  match goal with
  | |- (?X mod p61) mod p61 = _ => rewrite Zmod_mod; strip_inner_mod
  | |- (?A + ?B) mod p61 = _ => eapply mod_add_congr; [strip_inner_mod | strip_inner_mod]
  | |- (?A - ?B) mod p61 = _ => eapply mod_sub_congr; [strip_inner_mod | strip_inner_mod]
  | |- (?A * ?B) mod p61 = _ => eapply mod_mul_congr; [strip_inner_mod | strip_inner_mod]
  | |- _ => reflexivity
  end.

Ltac m61_poly_eq :=
  match goal with
  | |- ?L mod p61 = ?R mod p61 =>
      let L' := fresh "L'" in
      let R' := fresh "R'" in
      evar (L' : Z); evar (R' : Z);
      assert (HL : L mod p61 = L' mod p61) by (subst L'; strip_inner_mod);
      assert (HR : R mod p61 = R' mod p61) by (subst R'; strip_inner_mod);
      rewrite HL, HR; subst L' R'; clear HL HR;
      (apply f_equal2; [ring | reflexivity])
  end.

Theorem ext2_mul_karatsuba_eq_mul : forall u v : Ext2,
  ext2_mul_karatsuba u v = ext2_mul u v.
Proof.
  intros [a0 a1] [b0 b1].
  unfold ext2_mul_karatsuba, ext2_mul, m61_add, m61_sub, m61_mul.
  cbv zeta.
  simpl.
  f_equal;
  repeat (rewrite ?Zplus_mod_idemp_l, ?Zplus_mod_idemp_r,
          ?Zminus_mod_idemp_l, ?Zminus_mod_idemp_r,
          ?Zmult_mod_idemp_l, ?Zmult_mod_idemp_r);
  try (rewrite Zminus_mod; rewrite Zmult_mod_idemp_l, Zmult_mod_idemp_r; rewrite <- Zminus_mod);
  (apply f_equal2; [ring | reflexivity]).
Qed.

Theorem ext2_sqr_eq_mul : forall u : Ext2,
  ext2_sqr u = ext2_mul u u.
Proof.
  intros [a0 a1].
  unfold ext2_sqr, ext2_mul, m61_add, m61_sub, m61_mul.
  cbv zeta.
  simpl.
  f_equal;
  repeat (rewrite ?Zplus_mod_idemp_l, ?Zplus_mod_idemp_r,
          ?Zminus_mod_idemp_l, ?Zminus_mod_idemp_r,
          ?Zmult_mod_idemp_l, ?Zmult_mod_idemp_r);
  (apply f_equal2; [ring | reflexivity]).
Qed.

Theorem ext2_mul_comm : forall u v : Ext2,
  ext2_mul u v = ext2_mul v u.
Proof.
  intros [a0 a1] [b0 b1].
  unfold ext2_mul, m61_add, m61_sub, m61_mul.
  simpl.
  f_equal;
  repeat (rewrite ?Zplus_mod_idemp_l, ?Zplus_mod_idemp_r,
          ?Zminus_mod_idemp_l, ?Zminus_mod_idemp_r,
          ?Zmult_mod_idemp_l, ?Zmult_mod_idemp_r);
  (apply f_equal2; [ring | reflexivity]).
Qed.

Theorem ext2_mul_assoc : forall u v w : Ext2,
  ext2_mul (ext2_mul u v) w = ext2_mul u (ext2_mul v w).
Proof.
  intros [a0 a1] [b0 b1] [c0 c1].
  unfold ext2_mul, m61_add, m61_sub, m61_mul.
  simpl.
  f_equal; m61_poly_eq.
Qed.

Theorem ext2_mul_add_distr_l : forall u v w : Ext2,
  ext2_mul u (ext2_add v w) = ext2_add (ext2_mul u v) (ext2_mul u w).
Proof.
  intros [a0 a1] [b0 b1] [c0 c1].
  unfold ext2_mul, ext2_add, m61_add, m61_sub, m61_mul.
  simpl.
  f_equal; m61_poly_eq.
Qed.

Theorem ext2_inv_correct : forall (u : Ext2) (inv_n : Z),
  (ext2_norm u * inv_n) mod p61 = 1 ->
  ext2_mul u (ext2_scale inv_n (ext2_conj u)) = ext2_one.
Proof.
  intros [a0 a1] inv_n Hinv.
  unfold ext2_mul, ext2_scale, ext2_conj, ext2_norm, ext2_one, m61_add, m61_sub, m61_mul in *.
  simpl in *.
  f_equal.
  - rewrite <- Hinv. m61_poly_eq.
  - replace 0 with (0 mod p61) by (vm_compute; reflexivity). m61_poly_eq.
Qed.

Theorem ntt_butterfly_invertible : forall u v w w_inv : Ext2,
  ext2_mul w w_inv = ext2_one ->
  let y0 := ext2_add u (ext2_mul w v) in
  let y1 := ext2_sub u (ext2_mul w v) in
  ext2_add y0 y1 = ext2_scale 2 u /\
  ext2_mul (ext2_sub y0 y1) w_inv = ext2_scale 2 v.
Proof.
  intros [u0 u1] [v0 v1] [w0 w1] [wi0 wi1] Hw.
  unfold ext2_one in Hw.
  unfold ext2_mul, m61_add, m61_sub, m61_mul in Hw.
  simpl in Hw.
  inversion Hw as [[Hw0 Hw1]].
  cbv zeta.
  split.
  -
    unfold ext2_add, ext2_sub, ext2_mul, ext2_scale, m61_add, m61_sub, m61_mul.
    cbn [fst snd].
    f_equal; m61_poly_eq.
  - assert (Hsub : ext2_sub (ext2_add (u0, u1) (ext2_mul (w0, w1) (v0, v1)))
                            (ext2_sub (u0, u1) (ext2_mul (w0, w1) (v0, v1)))
                   = ext2_scale 2 (ext2_mul (w0, w1) (v0, v1))).
    { unfold ext2_add, ext2_sub, ext2_mul, ext2_scale, m61_add, m61_sub, m61_mul.
      cbn [fst snd].
      f_equal; m61_poly_eq. }
    rewrite Hsub.
    unfold ext2_mul, ext2_scale, m61_add, m61_sub, m61_mul.
    cbn [fst snd].
    assert (Hw0' : (w0 * wi0 - w1 * wi1) mod p61 = 1) by (rewrite <- Hw0; m61_poly_eq).
    assert (Hw1' : (w0 * wi1 + w1 * wi0) mod p61 = 0) by (rewrite <- Hw1; m61_poly_eq).
    f_equal.
    + transitivity ((2 * v0 * (w0 * wi0 - w1 * wi1) - 2 * v1 * (w0 * wi1 + w1 * wi0)) mod p61).
      { m61_poly_eq. }
      rewrite Zminus_mod.
      rewrite (Zmult_mod (2 * v0)), Hw0'.
      rewrite (Zmult_mod (2 * v1)), Hw1'.
      m61_poly_eq.
    + transitivity ((2 * v0 * (w0 * wi1 + w1 * wi0) + 2 * v1 * (w0 * wi0 - w1 * wi1)) mod p61).
      { m61_poly_eq. }
      rewrite Zplus_mod.
      rewrite (Zmult_mod (2 * v0)), Hw1'.
      rewrite (Zmult_mod (2 * v1)), Hw0'.
      m61_poly_eq.
Qed.

Fixpoint ext2_pow2 (u : Ext2) (k : nat) : Ext2 :=
  match k with
  | O => u
  | S k' => ext2_pow2 (ext2_sqr u) k'
  end.

Definition omega62 : Ext2 := (1649274078120318132, 1985410294053884626).
Definition omega20 : Ext2 := (2012373484684548776, 1762625266934443452).
Definition omega16 : Ext2 := (148308800776266558, 1790105998194118601).
Definition omega12 : Ext2 := (1644497888073855863, 2070866948749067531).
Definition omega8  : Ext2 := (1135010179550657018, 118610923908213439).
Definition omega4  : Ext2 := (1693317751237720973, 2283815672160731785).
Definition omega2  : Ext2 := (0, 1).

Theorem omega62_half_order : ext2_pow2 omega62 61 = (p61 - 1, 0).
Proof.
  vm_compute. reflexivity.
Qed.

Theorem omega62_full_order : ext2_pow2 omega62 62 = ext2_one.
Proof.
  vm_compute. reflexivity.
Qed.

Theorem golden_subroots_verified :
  ext2_pow2 omega62 42 = omega20 /\
  ext2_pow2 omega62 46 = omega16 /\
  ext2_pow2 omega62 50 = omega12 /\
  ext2_pow2 omega62 54 = omega8 /\
  ext2_pow2 omega62 58 = omega4 /\
  ext2_pow2 omega62 60 = omega2.
Proof.
  repeat split; vm_compute; reflexivity.
Qed.

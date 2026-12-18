From Coq Require Import ZArith Lia.
Open Scope Z_scope.

Definition p61 : Z := 2305843009213693951.
Definition B30 : Z := 1073741824.
Definition B31 : Z := 2147483648.
Definition B61 : Z := 2305843009213693952.

Theorem p61_pos : 0 < p61.
Proof.
  unfold p61.
  lia.
Qed.

Theorem p61_eq_pow2_sub_1 : p61 = 2 ^ 61 - 1.
Proof.
  unfold p61.
  vm_compute.
  reflexivity.
Qed.

Theorem two_pow_61_eq_p61_plus_1 : 2 ^ 61 = p61 + 1.
Proof.
  unfold p61.
  vm_compute.
  reflexivity.
Qed.

Theorem b30_eq_pow2_30 : B30 = 2 ^ 30.
Proof.
  unfold B30.
  vm_compute.
  reflexivity.
Qed.

Theorem b31_eq_pow2_31 : B31 = 2 ^ 31.
Proof.
  unfold B31.
  vm_compute.
  reflexivity.
Qed.

Theorem b61_eq_b31_mul_b30 : B61 = B31 * B30.
Proof.
  unfold B61, B31, B30.
  lia.
Qed.

Definition ct_select (mask a b : Z) : Z :=
  b + mask * (a - b).

Theorem ct_select_zero : forall a b : Z,
  ct_select 0 a b = b.
Proof.
  intros a b.
  unfold ct_select.
  ring.
Qed.

Theorem ct_select_one : forall a b : Z,
  ct_select 1 a b = a.
Proof.
  intros a b.
  unfold ct_select.
  ring.
Qed.

Theorem ct_select_eq_ite : forall mask a b : Z,
  (mask = 0 \/ mask = 1) ->
  ct_select mask a b = if Z.eqb mask 1 then a else b.
Proof.
  intros mask a b [Hm | Hm]; subst mask.
  - change (Z.eqb 0 1) with false.
    cbv iota.
    apply ct_select_zero.
  - change (Z.eqb 1 1) with true.
    cbv iota.
    apply ct_select_one.
Qed.

Definition fp61_add_branchless (a b : Z) : Z :=
  let s := a + b in
  let mask := if Z.leb p61 s then 1 else 0 in
  ct_select mask (s - p61) s.

Theorem fp61_add_branchless_correct : forall a b : Z,
  0 <= a < p61 ->
  0 <= b < p61 ->
  fp61_add_branchless a b = (a + b) mod p61 /\
  0 <= fp61_add_branchless a b < p61.
Proof.
  intros a b Ha Hb.
  unfold fp61_add_branchless.
  cbv zeta.
  destruct (Z.leb_spec p61 (a + b)) as [Hge | Hlt].
  - cbv iota.
    rewrite ct_select_one.
    assert (Hsub : 0 <= a + b - p61 < p61) by (unfold p61 in *; lia).
    split; [| exact Hsub].
    replace (a + b) with ((a + b - p61) + 1 * p61) at 2 by ring.
    rewrite Z.mod_add by (unfold p61; lia).
    rewrite Z.mod_small by exact Hsub.
    reflexivity.
  - cbv iota.
    rewrite ct_select_zero.
    assert (Hsmall : 0 <= a + b < p61) by (unfold p61 in *; lia).
    split; [| exact Hsmall].
    rewrite Z.mod_small by exact Hsmall.
    reflexivity.
Qed.

Theorem fp61_add_branchless_eq_mod : forall a b : Z,
  0 <= a < p61 ->
  0 <= b < p61 ->
  fp61_add_branchless a b = (a + b) mod p61.
Proof.
  intros a b Ha Hb.
  exact (proj1 (fp61_add_branchless_correct a b Ha Hb)).
Qed.

Definition pack_fp61_limbs (lo hi : Z) : Z :=
  lo + hi * B31.

Definition unpack_fp61_lo (x : Z) : Z :=
  x mod B31.

Definition unpack_fp61_hi (x : Z) : Z :=
  x / B31.

Theorem pack_fp61_limbs_injective : forall lo1 hi1 lo2 hi2 : Z,
  0 <= lo1 < B31 ->
  0 <= hi1 < B30 ->
  0 <= lo2 < B31 ->
  0 <= hi2 < B30 ->
  pack_fp61_limbs lo1 hi1 = pack_fp61_limbs lo2 hi2 ->
  lo1 = lo2 /\ hi1 = hi2.
Proof.
  intros lo1 hi1 lo2 hi2 Hlo1 Hhi1 Hlo2 Hhi2 Heq.
  unfold pack_fp61_limbs, B31, B30 in *.
  lia.
Qed.

Theorem fp61_limb_roundtrip : forall lo hi : Z,
  0 <= lo < B31 ->
  0 <= hi < B30 ->
  unpack_fp61_lo (pack_fp61_limbs lo hi) = lo /\
  unpack_fp61_hi (pack_fp61_limbs lo hi) = hi.
Proof.
  intros lo hi Hlo Hhi.
  unfold unpack_fp61_lo, unpack_fp61_hi, pack_fp61_limbs.
  assert (Hpos : 0 < B31) by (unfold B31; lia).
  assert (Hdm : lo + hi * B31 = B31 * ((lo + hi * B31) / B31) + (lo + hi * B31) mod B31).
  { apply Z.div_mod. lia. }
  assert (Hmb : 0 <= (lo + hi * B31) mod B31 < B31).
  { apply Z.mod_pos_bound. lia. }
  unfold B31, B30 in *.
  lia.
Qed.

Theorem fp61_pack_unpack_roundtrip : forall x : Z,
  0 <= x < p61 ->
  pack_fp61_limbs (unpack_fp61_lo x) (unpack_fp61_hi x) = x /\
  0 <= unpack_fp61_lo x < B31 /\
  0 <= unpack_fp61_hi x < B30.
Proof.
  intros x Hx.
  unfold unpack_fp61_lo, unpack_fp61_hi, pack_fp61_limbs.
  assert (Hpos : 0 < B31) by (unfold B31; lia).
  assert (Hdm : x = B31 * (x / B31) + x mod B31).
  { apply Z.div_mod. lia. }
  assert (Hmb : 0 <= x mod B31 < B31).
  { apply Z.mod_pos_bound. lia. }
  unfold p61, B31, B30 in *.
  lia.
Qed.

Theorem carry_fold_2pow61_mod_p61 : forall lo hi : Z,
  (lo + hi * 2 ^ 61) mod p61 = (lo + hi) mod p61.
Proof.
  intros lo hi.
  replace (lo + hi * 2 ^ 61) with ((lo + hi) + hi * p61).
  - rewrite Z.mod_add by (unfold p61; lia).
    reflexivity.
  - rewrite two_pow_61_eq_p61_plus_1.
    ring.
Qed.

Theorem carry_fold_add_mod_p61 : forall a b hi : Z,
  ((a + b) mod p61 + hi * 2 ^ 61) mod p61 = (a + b + hi) mod p61.
Proof.
  intros a b hi.
  rewrite carry_fold_2pow61_mod_p61.
  rewrite Z.add_mod by (unfold p61; lia).
  rewrite Z.mod_mod by (unfold p61; lia).
  rewrite <- Z.add_mod by (unfold p61; lia).
  reflexivity.
Qed.

Theorem fp61_mul_mod_cong : forall a b : Z,
  ((a mod p61) * (b mod p61)) mod p61 = (a * b) mod p61.
Proof.
  intros a b.
  symmetry.
  apply Z.mul_mod.
  unfold p61.
  lia.
Qed.

Theorem fp61_mod_eq_def : forall a : Z,
  a mod p61 = a - p61 * (a / p61).
Proof.
  intros a.
  apply Z.mod_eq.
  unfold p61.
  lia.
Qed.

Definition Refines {A B : Type} (f g : A -> B) : Prop :=
  forall x : A, f x = g x.

Theorem Refines_refl : forall (A B : Type) (f : A -> B),
  Refines f f.
Proof.
  intros A B f x.
  reflexivity.
Qed.

Theorem Refines_sym : forall (A B : Type) (f g : A -> B),
  Refines f g -> Refines g f.
Proof.
  intros A B f g H x.
  symmetry.
  apply H.
Qed.

Theorem Refines_trans : forall (A B : Type) (f g h : A -> B),
  Refines f g -> Refines g h -> Refines f h.
Proof.
  intros A B f g h Hfg Hgh x.
  transitivity (g x).
  - apply Hfg.
  - apply Hgh.
Qed.

Theorem zero_spec_gap_composition :
  forall (A B C : Type) (f1 f2 : A -> B) (g1 g2 : B -> C),
    Refines f1 f2 ->
    Refines g1 g2 ->
    Refines (fun x => g1 (f1 x)) (fun x => g2 (f2 x)).
Proof.
  intros A B C f1 f2 g1 g2 Hf Hg x.
  rewrite Hf.
  apply Hg.
Qed.

Definition fp61_clamp (x : Z) : Z :=
  if Z.leb 0 x then (if Z.ltb x p61 then x else 0) else 0.

Theorem fp61_clamp_bounds : forall x : Z,
  0 <= fp61_clamp x < p61.
Proof.
  intros x.
  unfold fp61_clamp.
  destruct (Z.leb_spec 0 x) as [H0 | H0].
  - cbv iota.
    destruct (Z.ltb_spec x p61) as [H1 | H1].
    + cbv iota. lia.
    + cbv iota. unfold p61. lia.
  - cbv iota.
    unfold p61. lia.
Qed.

Definition fp61_add_impl_total (p : Z * Z) : Z :=
  fp61_add_branchless (fp61_clamp (fst p)) (fp61_clamp (snd p)).

Definition fp61_add_spec_total (p : Z * Z) : Z :=
  (fp61_clamp (fst p) + fp61_clamp (snd p)) mod p61.

Theorem fp61_add_total_refines :
  Refines fp61_add_impl_total fp61_add_spec_total.
Proof.
  intros p.
  unfold fp61_add_impl_total, fp61_add_spec_total.
  apply fp61_add_branchless_eq_mod.
  - apply fp61_clamp_bounds.
  - apply fp61_clamp_bounds.
Qed.

Definition fold_carry_zero_impl (x : Z) : Z :=
  (x + 0 * 2 ^ 61) mod p61.

Definition fold_carry_zero_spec (x : Z) : Z :=
  x mod p61.

Theorem fold_carry_zero_refines :
  Refines fold_carry_zero_impl fold_carry_zero_spec.
Proof.
  intros x.
  unfold fold_carry_zero_impl, fold_carry_zero_spec.
  rewrite carry_fold_2pow61_mod_p61.
  f_equal.
  lia.
Qed.

Theorem fp61_add_and_fold_refines :
  Refines
    (fun p => fold_carry_zero_impl (fp61_add_impl_total p))
    (fun p => fold_carry_zero_spec (fp61_add_spec_total p)).
Proof.
  exact (zero_spec_gap_composition
    (Z * Z) Z Z
    fp61_add_impl_total
    fp61_add_spec_total
    fold_carry_zero_impl
    fold_carry_zero_spec
    fp61_add_total_refines
    fold_carry_zero_refines).
Qed.

Theorem fp61_add_and_fold_eq_spec :
  Refines
    (fun p => fold_carry_zero_impl (fp61_add_impl_total p))
    fp61_add_spec_total.
Proof.
  apply (Refines_trans (Z * Z) Z _ (fun p => fold_carry_zero_spec (fp61_add_spec_total p)) _).
  - apply fp61_add_and_fold_refines.
  - intros p.
    unfold fold_carry_zero_spec, fp61_add_spec_total.
    apply Z.mod_mod.
    unfold p61.
    lia.
Qed.

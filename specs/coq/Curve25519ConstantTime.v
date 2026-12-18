From Coq Require Import ZArith Bool Lia.
Open Scope Z_scope.

Definition p25519 : Z := 2 ^ 255 - 19.
Definition limb_mask51 : Z := 2 ^ 51 - 1.

Lemma pow2_255_mod_p25519 : (2 ^ 255) mod p25519 = 19.
Proof. vm_compute. reflexivity. Qed.

Record fe51 : Type := mk_fe51 {
  l0 : Z;
  l1 : Z;
  l2 : Z;
  l3 : Z;
  l4 : Z
}.

Definition eval5 (x : fe51) : Z :=
  l0 x + 2 ^ 51 * l1 x + 2 ^ 102 * l2 x + 2 ^ 153 * l3 x + 2 ^ 204 * l4 x.

Definition fe51_add (a b : fe51) : fe51 :=
  mk_fe51 (l0 a + l0 b) (l1 a + l1 b) (l2 a + l2 b) (l3 a + l3 b) (l4 a + l4 b).

Theorem fe51_add_correct : forall a b : fe51,
  eval5 (fe51_add a b) = eval5 a + eval5 b.
Proof.
  intros [a0 a1 a2 a3 a4] [b0 b1 b2 b3 b4].
  cbv [eval5 fe51_add l0 l1 l2 l3 l4].
  generalize (2 ^ 51) (2 ^ 102) (2 ^ 153) (2 ^ 204); intros k1 k2 k3 k4; ring.
Qed.

Definition fe51_carry (x : fe51) : fe51 :=
  let c0 := Z.shiftr (l0 x) 51 in
  let r0 := Z.land (l0 x) limb_mask51 in
  let t1 := l1 x + c0 in
  let c1 := Z.shiftr t1 51 in
  let r1 := Z.land t1 limb_mask51 in
  let t2 := l2 x + c1 in
  let c2 := Z.shiftr t2 51 in
  let r2 := Z.land t2 limb_mask51 in
  let t3 := l3 x + c2 in
  let c3 := Z.shiftr t3 51 in
  let r3 := Z.land t3 limb_mask51 in
  let t4 := l4 x + c3 in
  let c4 := Z.shiftr t4 51 in
  let r4 := Z.land t4 limb_mask51 in
  mk_fe51 (r0 + 19 * c4) r1 r2 r3 r4.

Lemma split51_identity : forall z : Z,
  Z.land z limb_mask51 + 2 ^ 51 * Z.shiftr z 51 = z.
Proof.
  intro z.
  assert (Hones : limb_mask51 = Z.ones 51) by (rewrite Z.ones_equiv; reflexivity).
  rewrite Hones, Z.land_ones, Z.shiftr_div_pow2 by lia.
  pose proof (Z.div_mod z (2 ^ 51) ltac:(lia)) as Hdm.
  lia.
Qed.

Theorem fe51_carry_preserves_mod : forall x : fe51,
  eval5 (fe51_carry x) mod p25519 = eval5 x mod p25519.
Proof.
  intros [x0 x1 x2 x3 x4].
  cbv [eval5 fe51_carry l0 l1 l2 l3 l4].
  pose proof (split51_identity x0) as H0.
  pose proof (split51_identity (x1 + Z.shiftr x0 51)) as H1.
  pose proof (split51_identity (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51)) as H2.
  pose proof (split51_identity (x3 + Z.shiftr (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) 51)) as H3.
  pose proof (split51_identity (x4 + Z.shiftr (x3 + Z.shiftr (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) 51) 51)) as H4.
  set (c4 := Z.shiftr (x4 + Z.shiftr (x3 + Z.shiftr (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) 51) 51) 51) in *.
  assert (Halg :
    (Z.land x0 limb_mask51 + 19 * c4)
    + 2 ^ 51 * Z.land (x1 + Z.shiftr x0 51) limb_mask51
    + 2 ^ 102 * Z.land (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) limb_mask51
    + 2 ^ 153 * Z.land (x3 + Z.shiftr (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) 51) limb_mask51
    + 2 ^ 204 * Z.land (x4 + Z.shiftr (x3 + Z.shiftr (x2 + Z.shiftr (x1 + Z.shiftr x0 51) 51) 51) 51) limb_mask51
    + c4 * p25519
    = x0 + 2 ^ 51 * x1 + 2 ^ 102 * x2 + 2 ^ 153 * x3 + 2 ^ 204 * x4).
  {
    unfold p25519.
    assert (Hp2 : 2 ^ 102 = 2 ^ 51 * 2 ^ 51) by (rewrite <- Z.pow_add_r by lia; reflexivity).
    assert (Hp3 : 2 ^ 153 = 2 ^ 51 * 2 ^ 102) by (rewrite <- Z.pow_add_r by lia; reflexivity).
    assert (Hp4 : 2 ^ 204 = 2 ^ 51 * 2 ^ 153) by (rewrite <- Z.pow_add_r by lia; reflexivity).
    assert (Hp5 : 2 ^ 255 = 2 ^ 51 * 2 ^ 204) by (rewrite <- Z.pow_add_r by lia; reflexivity).
    rewrite Hp5, Hp4, Hp3, Hp2 in *.
    set (B := 2 ^ 51) in *.
    set (c0 := Z.shiftr x0 51) in *.
    set (c1 := Z.shiftr (x1 + c0) 51) in *.
    set (c2 := Z.shiftr (x2 + c1) 51) in *.
    set (c3 := Z.shiftr (x3 + c2) 51) in *.
    set (r0 := Z.land x0 limb_mask51) in *.
    set (r1 := Z.land (x1 + c0) limb_mask51) in *.
    set (r2 := Z.land (x2 + c1) limb_mask51) in *.
    set (r3 := Z.land (x3 + c2) limb_mask51) in *.
    set (r4 := Z.land (x4 + c3) limb_mask51) in *.
    replace x0 with (r0 + B * c0) by lia.
    replace x1 with (r1 + B * c1 - c0) by lia.
    replace x2 with (r2 + B * c2 - c1) by lia.
    replace x3 with (r3 + B * c3 - c2) by lia.
    replace x4 with (r4 + B * c4 - c3) by lia.
    ring.
  }
  rewrite <- Halg.
  rewrite Z.mod_add by (unfold p25519; vm_compute; discriminate).
  reflexivity.
Qed.

Definition ct_mask (b : bool) : Z := if b then -1 else 0.

Definition ct_cswap_z (b : bool) (x y : Z) : Z * Z :=
  let d := Z.land (ct_mask b) (Z.lxor x y) in
  (Z.lxor x d, Z.lxor y d).

Lemma z_land_m1_ct : forall v : Z, Z.land (-1) v = v.
Proof.
  intro v. apply Z.bits_inj_iff. intro n.
  rewrite Z.land_spec.
  destruct (Z_lt_dec n 0).
  - rewrite !Z.testbit_neg_r by lia. reflexivity.
  - rewrite Z.bits_m1 by lia. reflexivity.
Qed.

Lemma ct_cswap_z_correct : forall (b : bool) (x y : Z),
  ct_cswap_z b x y = if b then (y, x) else (x, y).
Proof.
  intros [] x y; unfold ct_cswap_z, ct_mask.
  - rewrite z_land_m1_ct.
    f_equal.
    + rewrite <- Z.lxor_assoc, Z.lxor_nilpotent, Z.lxor_0_l. reflexivity.
    + rewrite (Z.lxor_comm x y), <- Z.lxor_assoc, Z.lxor_nilpotent, Z.lxor_0_l. reflexivity.
  - rewrite Z.land_0_l, !Z.lxor_0_r. reflexivity.
Qed.

Definition clamp_x25519 (s : Z) : Z :=
  Z.lor (Z.land (Z.land s (Z.ones 255)) (Z.lnot 7)) (2 ^ 254).

Theorem clamp_x25519_invariants : forall s : Z,
  0 <= s ->
  Z.testbit (clamp_x25519 s) 0 = false /\
  Z.testbit (clamp_x25519 s) 1 = false /\
  Z.testbit (clamp_x25519 s) 2 = false /\
  Z.testbit (clamp_x25519 s) 254 = true /\
  Z.testbit (clamp_x25519 s) 255 = false.
Proof.
  intros s Hs.
  unfold clamp_x25519.
  repeat split;
    rewrite Z.lor_spec, !Z.land_spec, Z.lnot_spec by lia;
    rewrite Z.pow2_bits_eqb by lia;
    try (rewrite Z.ones_spec_high by lia; rewrite Bool.andb_false_r; simpl; reflexivity);
    try (rewrite Bool.orb_true_r; reflexivity);
    rewrite !Bool.andb_false_r, ?Bool.orb_false_r; reflexivity.
Qed.
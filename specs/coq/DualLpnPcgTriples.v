Require Import ZArith.
Require Import Lia.

Open Scope Z_scope.

Definition P61 : Z := 2305843009213693951.

Lemma P61_pos : 0 < P61.
Proof.
  unfold P61. lia.
Qed.

Definition f_norm (x : Z) : Z := x mod P61.
Definition f_add (x y : Z) : Z := (x + y) mod P61.
Definition f_sub (x y : Z) : Z := (x - y) mod P61.
Definition f_mul (x y : Z) : Z := (x * y) mod P61.

Lemma f_norm_range : forall x : Z, 0 <= f_norm x < P61.
Proof.
  intro x. unfold f_norm. apply Z.mod_pos_bound. exact P61_pos.
Qed.

Lemma f_norm_idem : forall x : Z, f_norm (f_norm x) = f_norm x.
Proof.
  intro x. unfold f_norm. rewrite Z.mod_mod; [reflexivity | unfold P61; lia].
Qed.

Lemma f_norm_small : forall x : Z, 0 <= x < P61 -> f_norm x = x.
Proof.
  intros x Hx. unfold f_norm. apply Z.mod_small. exact Hx.
Qed.

Lemma mod_cong_add : forall u1 u2 v1 v2 : Z,
  u1 mod P61 = u2 mod P61 ->
  v1 mod P61 = v2 mod P61 ->
  (u1 + v1) mod P61 = (u2 + v2) mod P61.
Proof.
  intros u1 u2 v1 v2 Hu Hv.
  rewrite Zplus_mod.
  rewrite Hu, Hv.
  symmetry. apply Zplus_mod.
Qed.

Lemma mod_cong_mul : forall u1 u2 v1 v2 : Z,
  u1 mod P61 = u2 mod P61 ->
  v1 mod P61 = v2 mod P61 ->
  (u1 * v1) mod P61 = (u2 * v2) mod P61.
Proof.
  intros u1 u2 v1 v2 Hu Hv.
  rewrite Zmult_mod.
  rewrite Hu, Hv.
  symmetry. apply Zmult_mod.
Qed.

Theorem dishonest_majority_perfect_secrecy :
  forall (x s_coll : Z),
    0 <= x < P61 ->
    exists! x_h : Z, 0 <= x_h < P61 /\ f_add s_coll x_h = x.
Proof.
  intros x s_coll Hx.
  exists (f_sub x s_coll).
  split.
  - split.
    + unfold f_sub. apply Z.mod_pos_bound. exact P61_pos.
    + unfold f_add, f_sub.
      rewrite Zplus_mod_idemp_r.
      replace (s_coll + (x - s_coll)) with x by lia.
      apply Z.mod_small. exact Hx.
  - intros y [Hy Hsum].
    unfold f_add in Hsum.
    unfold f_sub.
    rewrite <- Hsum.
    rewrite Zminus_mod_idemp_l.
    replace (s_coll + y - s_coll) with y by lia.
    apply Z.mod_small. exact Hy.
Qed.

Theorem beaver_triple_online_correctness :
  forall (x y a b c : Z),
    f_norm c = f_mul a b ->
    let d := f_sub x a in
    let e := f_sub y b in
    let z := f_add (f_add (f_add c (f_mul d b)) (f_mul e a)) (f_mul d e) in
    z = f_mul x y.
Proof.
  intros x y a b c Hc d e z.
  unfold z, d, e, f_add, f_sub, f_mul, f_norm in *.
  assert (Hdb : ((x - a) mod P61 * b) mod P61 = ((x - a) * b) mod P61).
  { apply Zmult_mod_idemp_l. }
  assert (Hea : ((y - b) mod P61 * a) mod P61 = ((y - b) * a) mod P61).
  { apply Zmult_mod_idemp_l. }
  assert (Hde : (((x - a) mod P61) * ((y - b) mod P61)) mod P61 = ((x - a) * (y - b)) mod P61).
  { rewrite Zmult_mod_idemp_l. apply Zmult_mod_idemp_r. }
  rewrite Hdb, Hea, Hde.
  assert (H1 : (c + ((x - a) * b) mod P61) mod P61 = (a * b + (x - a) * b) mod P61).
  { apply mod_cong_add; [exact Hc | rewrite Z.mod_mod; [reflexivity | unfold P61; lia]]. }
  assert (H2 : ((c + ((x - a) * b) mod P61) mod P61 + ((y - b) * a) mod P61) mod P61 =
               (a * b + (x - a) * b + (y - b) * a) mod P61).
  { apply mod_cong_add;
    [rewrite Z.mod_mod; [exact H1 | unfold P61; lia]
    | rewrite Z.mod_mod; [reflexivity | unfold P61; lia]]. }
  transitivity ((a * b + (x - a) * b + (y - b) * a + (x - a) * (y - b)) mod P61).
  - apply mod_cong_add;
    [rewrite Z.mod_mod; [exact H2 | unfold P61; lia]
    | rewrite Z.mod_mod; [reflexivity | unfold P61; lia]].
  - replace (a * b + (x - a) * b + (y - b) * a + (x - a) * (y - b)) with (x * y) by ring.
    reflexivity.
Qed.

Record Fp61Ext2 : Type := mkExt2 {
  e0 : Z;
  e1 : Z
}.

Definition ext2_norm (u : Fp61Ext2) : Fp61Ext2 :=
  mkExt2 (f_norm (e0 u)) (f_norm (e1 u)).

Definition ext2_add (u v : Fp61Ext2) : Fp61Ext2 :=
  mkExt2 (f_add (e0 u) (e0 v)) (f_add (e1 u) (e1 v)).

Definition ext2_sub (u v : Fp61Ext2) : Fp61Ext2 :=
  mkExt2 (f_sub (e0 u) (e0 v)) (f_sub (e1 u) (e1 v)).

Definition ext2_scale (u : Fp61Ext2) (s : Z) : Fp61Ext2 :=
  mkExt2 (f_mul (e0 u) s) (f_mul (e1 u) s).

Definition ext2_mul (u v : Fp61Ext2) : Fp61Ext2 :=
  mkExt2
    (f_sub (f_mul (e0 u) (e0 v)) (f_mul (e1 u) (e1 v)))
    (f_add (f_mul (e0 u) (e1 v)) (f_mul (e1 u) (e0 v))).

Theorem spdz_mac_add_homomorphism :
  forall (delta : Fp61Ext2) (x y : Z),
    ext2_add (ext2_scale delta x) (ext2_scale delta y) =
    ext2_scale delta (f_add x y).
Proof.
  intros [d0 d1] x y.
  unfold ext2_add, ext2_scale, f_add, f_mul; simpl.
  f_equal.
  - rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r, Zmult_mod_idemp_r.
    replace (d0 * x + d0 * y) with (d0 * (x + y)) by ring.
    reflexivity.
  - rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r, Zmult_mod_idemp_r.
    replace (d1 * x + d1 * y) with (d1 * (x + y)) by ring.
    reflexivity.
Qed.

Theorem spdz_mac_scalar_homomorphism :
  forall (delta : Fp61Ext2) (alpha x : Z),
    ext2_scale (ext2_scale delta x) alpha =
    ext2_scale delta (f_mul alpha x).
Proof.
  intros [d0 d1] alpha x.
  unfold ext2_scale, f_mul; simpl.
  f_equal.
  - rewrite Zmult_mod_idemp_l, Zmult_mod_idemp_r.
    replace (d0 * x * alpha) with (d0 * (alpha * x)) by ring.
    reflexivity.
  - rewrite Zmult_mod_idemp_l, Zmult_mod_idemp_r.
    replace (d1 * x * alpha) with (d1 * (alpha * x)) by ring.
    reflexivity.
Qed.

Theorem spdz_mac_public_constant_homomorphism :
  forall (delta d_coll d_h : Fp61Ext2) (x c : Z),
    ext2_norm delta = ext2_add d_coll d_h ->
    ext2_add (ext2_scale delta x) (ext2_add (ext2_scale d_coll c) (ext2_scale d_h c)) =
    ext2_scale delta (f_add x c).
Proof.
  intros [d0 d1] [c0 c1] [h0 h1] x c Hsum.
  unfold ext2_norm, ext2_add, ext2_scale, f_norm, f_add, f_mul in *; simpl in *.
  injection Hsum as H0 H1.
  f_equal.
  - rewrite Zmult_mod_idemp_r.
    assert (Hch : ((c0 * c) mod P61 + (h0 * c) mod P61) mod P61 = ((c0 + h0) * c) mod P61).
    { rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r.
      replace (c0 * c + h0 * c) with ((c0 + h0) * c) by ring.
      reflexivity. }
    assert (Hdc : ((c0 + h0) * c) mod P61 = (d0 * c) mod P61).
    { apply mod_cong_mul; [symmetry; exact H0 | reflexivity]. }
    rewrite Hch, Hdc.
    rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r.
    replace (d0 * x + d0 * c) with (d0 * (x + c)) by ring.
    reflexivity.
  - rewrite Zmult_mod_idemp_r.
    assert (Hch : ((c1 * c) mod P61 + (h1 * c) mod P61) mod P61 = ((c1 + h1) * c) mod P61).
    { rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r.
      replace (c1 * c + h1 * c) with ((c1 + h1) * c) by ring.
      reflexivity. }
    assert (Hdc : ((c1 + h1) * c) mod P61 = (d1 * c) mod P61).
    { apply mod_cong_mul; [symmetry; exact H1 | reflexivity]. }
    rewrite Hch, Hdc.
    rewrite Zplus_mod_idemp_l, Zplus_mod_idemp_r.
    replace (d1 * x + d1 * c) with (d1 * (x + c)) by ring.
    reflexivity.
Qed.

Theorem spdz_delta_honest_share_uniqueness :
  forall (delta d_coll : Fp61Ext2),
    0 <= e0 delta < P61 ->
    0 <= e1 delta < P61 ->
    exists! d_h : Fp61Ext2,
      (0 <= e0 d_h < P61 /\ 0 <= e1 d_h < P61) /\
      ext2_add d_coll d_h = delta.
Proof.
  intros [d0 d1] [c0 c1] Hd0 Hd1.
  exists (mkExt2 (f_sub d0 c0) (f_sub d1 c1)).
  split.
  - split.
    + simpl. split; unfold f_sub; apply Z.mod_pos_bound; exact P61_pos.
    + unfold ext2_add, f_add, f_sub. simpl.
      f_equal.
      * rewrite Zplus_mod_idemp_r.
        replace (c0 + (d0 - c0)) with d0 by lia.
        apply Z.mod_small. exact Hd0.
      * rewrite Zplus_mod_idemp_r.
        replace (c1 + (d1 - c1)) with d1 by lia.
        apply Z.mod_small. exact Hd1.
  - intros [y0 y1] [[Hy0 Hy1] Heq].
    unfold ext2_add, f_add in Heq. simpl in Heq.
    injection Heq as Heq0 Heq1.
    unfold f_sub. f_equal.
    + rewrite <- Heq0. rewrite Zminus_mod_idemp_l.
      replace (c0 + y0 - c0) with y0 by lia.
      symmetry. symmetry. apply Z.mod_small. exact Hy0.
    + rewrite <- Heq1. rewrite Zminus_mod_idemp_l.
      replace (c1 + y1 - c1) with y1 by lia.
      symmetry. symmetry. apply Z.mod_small. exact Hy1.
Qed.

Theorem spdz_delta_key_uniqueness :
  forall (d1 d2 ez em : Z),
    0 <= d1 < P61 ->
    0 <= d2 < P61 ->
    0 < ez < P61 ->
    (exists inv_ez : Z, f_mul ez inv_ez = 1) ->
    f_mul d1 ez = f_norm em ->
    f_mul d2 ez = f_norm em ->
    d1 = d2.
Proof.
  intros d1 d2 ez em Hd1 Hd2 _ [inv_ez Hinv] H1 H2.
  assert (Heq : f_mul d1 ez = f_mul d2 ez) by (rewrite H1, H2; reflexivity).
  assert (Hmul : f_mul (f_mul d1 ez) inv_ez = f_mul (f_mul d2 ez) inv_ez)
    by (rewrite Heq; reflexivity).
  unfold f_mul in Hmul, Hinv.
  assert (Hleft : ((d1 * ez) mod P61 * inv_ez) mod P61 = d1).
  { rewrite Zmult_mod_idemp_l.
    replace (d1 * ez * inv_ez) with (d1 * (ez * inv_ez)) by ring.
    rewrite Zmult_mod.
    rewrite Hinv.
    rewrite Z.mul_1_r.
    rewrite Z.mod_mod; [| unfold P61; lia].
    apply Z.mod_small. exact Hd1. }
  assert (Hright : ((d2 * ez) mod P61 * inv_ez) mod P61 = d2).
  { rewrite Zmult_mod_idemp_l.
    replace (d2 * ez * inv_ez) with (d2 * (ez * inv_ez)) by ring.
    rewrite Zmult_mod.
    rewrite Hinv.
    rewrite Z.mul_1_r.
    rewrite Z.mod_mod; [| unfold P61; lia].
    apply Z.mod_small. exact Hd2. }
  rewrite Hleft, Hright in Hmul.
  exact Hmul.
Qed.

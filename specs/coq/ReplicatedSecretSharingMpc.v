From Coq Require Import ZArith Lia List.
Import ListNotations.
Open Scope Z_scope.

Definition p61 : Z := 2305843009213693951.

Lemma p61_eq_mersenne : p61 = 2 ^ 61 - 1.
Proof.
  vm_compute. reflexivity.
Qed.

Lemma p61_pos : 0 < p61.
Proof.
  unfold p61. lia.
Qed.

Lemma p61_neq_0 : p61 <> 0.
Proof.
  unfold p61. lia.
Qed.

Lemma p61_sq_exact : p61 * p61 = 2 ^ 122 - 2 ^ 62 + 1.
Proof.
  vm_compute. reflexivity.
Qed.

Lemma p61_sq_gt_2_121 : 2 ^ 121 < p61 * p61.
Proof.
  apply Z.ltb_lt. vm_compute. reflexivity.
Qed.

Lemma spdz_batched_soundness_gt_2_120 : 2 * 2 ^ 120 < p61 * p61.
Proof.
  apply Z.ltb_lt. vm_compute. reflexivity.
Qed.

Definition fp_canon (x : Z) : Prop := 0 <= x < p61.
Definition fp_add (a b : Z) : Z := (a + b) mod p61.
Definition fp_sub (a b : Z) : Z := (a - b) mod p61.
Definition fp_neg (a : Z) : Z := (- a) mod p61.
Definition fp_mul (a b : Z) : Z := (a * b) mod p61.

Lemma fp_mod_canon : forall a, fp_canon (a mod p61).
Proof.
  intros a. unfold fp_canon. apply Z.mod_pos_bound. exact p61_pos.
Qed.

Lemma fp_canon_mod : forall a, fp_canon a -> a mod p61 = a.
Proof.
  intros a Ha. apply Z.mod_small. exact Ha.
Qed.

Lemma fp_sub_mod_l : forall a b, (a mod p61 - b) mod p61 = (a - b) mod p61.
Proof.
  intros a b. unfold Z.sub. apply Z.add_mod_idemp_l. exact p61_neq_0.
Qed.

Lemma fp_sub_mod_r : forall a b, (a - b mod p61) mod p61 = (a - b) mod p61.
Proof.
  intros a b.
  replace (a - b mod p61) with (a + (-1) * (b mod p61)) by lia.
  rewrite <- (Z.add_mod_idemp_r a ((-1) * (b mod p61)) p61 p61_neq_0).
  rewrite (Z.mul_mod_idemp_r (-1) b p61 p61_neq_0).
  rewrite (Z.add_mod_idemp_r a ((-1) * b) p61 p61_neq_0).
  replace (a + (-1) * b) with (a - b) by lia.
  reflexivity.
Qed.

Lemma mod_add_congr : forall a a' b b',
  a mod p61 = a' mod p61 ->
  b mod p61 = b' mod p61 ->
  (a + b) mod p61 = (a' + b') mod p61.
Proof.
  intros a a' b b' Ha Hb.
  rewrite Z.add_mod by exact p61_neq_0.
  rewrite Ha, Hb.
  rewrite <- Z.add_mod by exact p61_neq_0.
  reflexivity.
Qed.

Lemma mod_sub_congr : forall a a' b b',
  a mod p61 = a' mod p61 ->
  b mod p61 = b' mod p61 ->
  (a - b) mod p61 = (a' - b') mod p61.
Proof.
  intros a a' b b' Ha Hb.
  rewrite <- fp_sub_mod_l, <- fp_sub_mod_r.
  rewrite Ha, Hb.
  rewrite fp_sub_mod_l, fp_sub_mod_r.
  reflexivity.
Qed.

Lemma mod_mul_congr : forall a a' b b',
  a mod p61 = a' mod p61 ->
  b mod p61 = b' mod p61 ->
  (a * b) mod p61 = (a' * b') mod p61.
Proof.
  intros a a' b b' Ha Hb.
  rewrite Z.mul_mod by exact p61_neq_0.
  rewrite Ha, Hb.
  rewrite <- Z.mul_mod by exact p61_neq_0.
  reflexivity.
Qed.

Record Fp61Ext2 : Type := mkExt2 {
  e0 : Z;
  e1 : Z
}.

Definition ext2_canon (a : Fp61Ext2) : Prop :=
  fp_canon (e0 a) /\ fp_canon (e1 a).

Definition ext2_zero : Fp61Ext2 := mkExt2 0 0.
Definition ext2_one : Fp61Ext2 := mkExt2 1 0.
Definition ext2_embed (x : Z) : Fp61Ext2 := mkExt2 (x mod p61) 0.

Definition ext2_add (a b : Fp61Ext2) : Fp61Ext2 :=
  mkExt2 (fp_add (e0 a) (e0 b)) (fp_add (e1 a) (e1 b)).

Definition ext2_sub (a b : Fp61Ext2) : Fp61Ext2 :=
  mkExt2 (fp_sub (e0 a) (e0 b)) (fp_sub (e1 a) (e1 b)).

Definition ext2_mul (a b : Fp61Ext2) : Fp61Ext2 :=
  mkExt2
    ((e0 a * e0 b - e1 a * e1 b) mod p61)
    ((e0 a * e1 b + e1 a * e0 b) mod p61).

Definition ext2_mul_base (a : Fp61Ext2) (s : Z) : Fp61Ext2 :=
  mkExt2 (fp_mul (e0 a) s) (fp_mul (e1 a) s).

Lemma ext2_mul_canon : forall a b, ext2_canon (ext2_mul a b).
Proof.
  intros [a0 a1] [b0 b1].
  unfold ext2_canon, ext2_mul. simpl.
  split; apply fp_mod_canon.
Qed.

Lemma ext2_mul_comm : forall a b, ext2_mul a b = ext2_mul b a.
Proof.
  intros [a0 a1] [b0 b1].
  unfold ext2_mul. simpl. f_equal; f_equal; ring.
Qed.

Lemma ext2_mul_assoc : forall a b c,
  ext2_mul (ext2_mul a b) c = ext2_mul a (ext2_mul b c).
Proof.
  intros [a0 a1] [b0 b1] [c0 c1].
  unfold ext2_mul. simpl. f_equal.
  - transitivity (((a0 * b0 - a1 * b1) * c0 - (a0 * b1 + a1 * b0) * c1) mod p61).
    + apply mod_sub_congr; apply mod_mul_congr; try reflexivity; apply Z.mod_mod; exact p61_neq_0.
    + symmetry.
      transitivity ((a0 * (b0 * c0 - b1 * c1) - a1 * (b0 * c1 + b1 * c0)) mod p61).
      * apply mod_sub_congr; apply mod_mul_congr; try reflexivity; apply Z.mod_mod; exact p61_neq_0.
      * f_equal. ring.
  - transitivity (((a0 * b0 - a1 * b1) * c1 + (a0 * b1 + a1 * b0) * c0) mod p61).
    + apply mod_add_congr; apply mod_mul_congr; try reflexivity; apply Z.mod_mod; exact p61_neq_0.
    + symmetry.
      transitivity ((a0 * (b0 * c1 + b1 * c0) + a1 * (b0 * c0 - b1 * c1)) mod p61).
      * apply mod_add_congr; apply mod_mul_congr; try reflexivity; apply Z.mod_mod; exact p61_neq_0.
      * f_equal. ring.
Qed.

Lemma ext2_mul_one_r : forall a, ext2_canon a -> ext2_mul a ext2_one = a.
Proof.
  intros [a0 a1] [H0 H1].
  unfold ext2_mul, ext2_one. simpl. f_equal.
  - replace (a0 * 1 - a1 * 0) with a0 by lia. apply fp_canon_mod. exact H0.
  - replace (a0 * 0 + a1 * 1) with a1 by lia. apply fp_canon_mod. exact H1.
Qed.

Lemma ext2_mul_base_eq_embed : forall a s,
  ext2_mul_base a s = ext2_mul a (ext2_embed s).
Proof.
  intros [a0 a1] s.
  unfold ext2_mul_base, ext2_mul, ext2_embed, fp_mul. simpl. f_equal.
  - replace (a0 * (s mod p61) - a1 * 0) with (a0 * (s mod p61)) by lia.
    symmetry. apply Z.mul_mod_idemp_r. exact p61_neq_0.
  - replace (a0 * 0 + a1 * (s mod p61)) with (a1 * (s mod p61)) by lia.
    symmetry. apply Z.mul_mod_idemp_r. exact p61_neq_0.
Qed.

Lemma ext2_add_sub_cancel_l : forall rem a,
  ext2_canon a ->
  ext2_sub (ext2_add rem a) rem = a.
Proof.
  intros [r0 r1] [a0 a1] [H0 H1].
  unfold ext2_sub, ext2_add, fp_sub, fp_add. simpl. f_equal.
  - rewrite fp_sub_mod_l. replace (r0 + a0 - r0) with a0 by lia. apply fp_canon_mod. exact H0.
  - rewrite fp_sub_mod_l. replace (r1 + a1 - r1) with a1 by lia. apply fp_canon_mod. exact H1.
Qed.

Theorem rss_single_party_perfect_secrecy :
  forall x va vb,
    fp_canon x ->
    fp_canon va ->
    fp_canon vb ->
    exists! vc,
      fp_canon vc /\
      fp_add (fp_add va vb) vc = x.
Proof.
  intros x va vb Hx Hva Hvb.
  exists (fp_sub x (fp_add va vb)).
  split.
  - split.
    + unfold fp_sub. apply fp_mod_canon.
    + unfold fp_add, fp_sub.
      rewrite fp_sub_mod_r.
      rewrite Z.add_mod_idemp_l by exact p61_neq_0.
      rewrite Z.add_mod_idemp_r by exact p61_neq_0.
      replace (va + vb + (x - (va + vb))) with x by lia.
      apply fp_canon_mod. exact Hx.
  - intros vc [Hvc Hsum].
    unfold fp_add, fp_sub in *.
    rewrite Z.add_mod_idemp_l in Hsum by exact p61_neq_0.
    rewrite <- Hsum.
    rewrite fp_sub_mod_l.
    rewrite fp_sub_mod_r.
    replace (va + vb + vc - (va + vb)) with vc by lia.
    apply fp_canon_mod. exact Hvc.
Qed.

Theorem rss_ext2_single_party_perfect_secrecy :
  forall x va vb,
    ext2_canon x ->
    ext2_canon va ->
    ext2_canon vb ->
    exists! vc,
      ext2_canon vc /\
      ext2_add (ext2_add va vb) vc = x.
Proof.
  intros [x0 x1] [a0 a1] [b0 b1] [Hx0 Hx1] [Ha0 Ha1] [Hb0 Hb1].
  destruct (rss_single_party_perfect_secrecy x0 a0 b0 Hx0 Ha0 Hb0) as [c0 [[Hc0 Heq0] Huniq0]].
  destruct (rss_single_party_perfect_secrecy x1 a1 b1 Hx1 Ha1 Hb1) as [c1 [[Hc1 Heq1] Huniq1]].
  exists (mkExt2 c0 c1).
  split.
  - split.
    + split; simpl; assumption.
    + unfold ext2_add. simpl. f_equal; assumption.
  - intros [d0 d1] [[Hd0 Hd1] Hsum].
    unfold ext2_add in Hsum. simpl in Hsum.
    injection Hsum as Hs0 Hs1.
    f_equal.
    + apply Huniq0. split; assumption.
    + apply Huniq1. split; assumption.
Qed.

Theorem rss_zero_sharing_cancels_fp61 :
  forall r01 r12 r20,
    fp_add (fp_add (fp_sub r01 r20) (fp_sub r12 r01)) (fp_sub r20 r12) = 0.
Proof.
  intros r01 r12 r20.
  unfold fp_add, fp_sub.
  rewrite Z.add_mod_idemp_l by exact p61_neq_0.
  rewrite Z.add_mod_idemp_r by exact p61_neq_0.
  transitivity (((r01 - r20) + (r12 - r01) + (r20 - r12)) mod p61).
  - apply mod_add_congr; [apply mod_add_congr; apply Z.mod_mod; exact p61_neq_0 | reflexivity].
  - replace ((r01 - r20) + (r12 - r01) + (r20 - r12)) with 0 by lia.
    apply Z.mod_0_l. exact p61_neq_0.
Qed.

Theorem rss_zero_sharing_cancels_ext2 :
  forall r01 r12 r20,
    ext2_add (ext2_add (ext2_sub r01 r20) (ext2_sub r12 r01)) (ext2_sub r20 r12) = ext2_zero.
Proof.
  intros [a0 a1] [b0 b1] [c0 c1].
  unfold ext2_add, ext2_sub, ext2_zero. simpl.
  f_equal; apply rss_zero_sharing_cancels_fp61.
Qed.

Theorem rss_1rtt_reshare_view_indistinguishable :
  forall u_next r_known z_target,
    fp_canon z_target ->
    exists! r_unk,
      fp_canon r_unk /\
      fp_add u_next (fp_sub r_unk r_known) = z_target.
Proof.
  intros u_next r_known z_target Hz.
  exists (fp_add (fp_sub z_target u_next) r_known).
  split.
  - split.
    + unfold fp_add. apply fp_mod_canon.
    + unfold fp_add, fp_sub.
      rewrite fp_sub_mod_l.
      rewrite Z.add_mod_idemp_r by exact p61_neq_0.
      replace (u_next + ((z_target - u_next) mod p61 + r_known - r_known))
        with (u_next + (z_target - u_next) mod p61) by lia.
      rewrite Z.add_mod_idemp_r by exact p61_neq_0.
      replace (u_next + (z_target - u_next)) with z_target by lia.
      apply fp_canon_mod. exact Hz.
  - intros r_unk [Hr Hmsg].
    unfold fp_add, fp_sub in *.
    rewrite Z.add_mod_idemp_r in Hmsg by exact p61_neq_0.
    rewrite <- Hmsg.
    rewrite fp_sub_mod_l.
    rewrite Z.add_mod_idemp_l by exact p61_neq_0.
    replace (u_next + (r_unk - r_known) - u_next + r_known) with r_unk by lia.
    apply fp_canon_mod. exact Hr.
Qed.

Definition rss_local_prod (xa xb ya yb : Z) : Z :=
  fp_add (fp_mul xa ya) (fp_add (fp_mul xa yb) (fp_mul xb ya)).

Lemma rss_local_prod_mod : forall xa xb ya yb,
  rss_local_prod xa xb ya yb = (xa * ya + xa * yb + xb * ya) mod p61.
Proof.
  intros xa xb ya yb.
  unfold rss_local_prod, fp_add, fp_mul.
  rewrite Z.add_mod_idemp_l by exact p61_neq_0.
  rewrite Z.add_mod_idemp_r by exact p61_neq_0.
  transitivity ((xa * ya + (xa * yb + xb * ya)) mod p61).
  - apply mod_add_congr; [reflexivity | apply mod_add_congr; apply Z.mod_mod; exact p61_neq_0].
  - f_equal. ring.
Qed.

Theorem rss_1rtt_scalar_mul_exact :
  forall x0 x1 x2 y0 y1 y2 r01 r12 r20,
    fp_add
      (fp_add (fp_add (rss_local_prod x0 x1 y0 y1) (fp_sub r01 r20))
              (fp_add (rss_local_prod x1 x2 y1 y2) (fp_sub r12 r01)))
      (fp_add (rss_local_prod x2 x0 y2 y0) (fp_sub r20 r12))
    = fp_mul (fp_add (fp_add x0 x1) x2) (fp_add (fp_add y0 y1) y2).
Proof.
  intros x0 x1 x2 y0 y1 y2 r01 r12 r20.
  repeat rewrite rss_local_prod_mod.
  unfold fp_add, fp_sub, fp_mul.
  transitivity
    (((x0 * y0 + x0 * y1 + x1 * y0 + (r01 - r20))
      + (x1 * y1 + x1 * y2 + x2 * y1 + (r12 - r01))
      + (x2 * y2 + x2 * y0 + x0 * y2 + (r20 - r12))) mod p61).
  - apply mod_add_congr.
    + rewrite Z.mod_mod by exact p61_neq_0.
      rewrite Z.add_mod_idemp_l by exact p61_neq_0.
      rewrite Z.add_mod_idemp_r by exact p61_neq_0.
      apply mod_add_congr.
      * apply mod_add_congr; apply Z.mod_mod; exact p61_neq_0.
      * apply mod_add_congr; apply Z.mod_mod; exact p61_neq_0.
    + rewrite Z.mod_mod by exact p61_neq_0. apply mod_add_congr; apply Z.mod_mod; exact p61_neq_0.
  - symmetry.
    transitivity (((x0 + x1 + x2) * (y0 + y1 + y2)) mod p61).
    + apply mod_mul_congr.
      * rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
      * rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
    + f_equal. ring.
Qed.

Record RssVecElem : Type := mkRssElem {
  s0 : Z;
  s1 : Z;
  s2 : Z
}.

Fixpoint clear_dot (xs ys : list RssVecElem) : Z :=
  match xs, ys with
  | x :: xt, y :: yt =>
      fp_add
        (fp_mul (fp_add (fp_add (s0 x) (s1 x)) (s2 x))
                (fp_add (fp_add (s0 y) (s1 y)) (s2 y)))
        (clear_dot xt yt)
  | _, _ => 0
  end.

Fixpoint local_dot_p0 (xs ys : list RssVecElem) : Z :=
  match xs, ys with
  | x :: xt, y :: yt =>
      fp_add (rss_local_prod (s0 x) (s1 x) (s0 y) (s1 y)) (local_dot_p0 xt yt)
  | _, _ => 0
  end.

Fixpoint local_dot_p1 (xs ys : list RssVecElem) : Z :=
  match xs, ys with
  | x :: xt, y :: yt =>
      fp_add (rss_local_prod (s1 x) (s2 x) (s1 y) (s2 y)) (local_dot_p1 xt yt)
  | _, _ => 0
  end.

Fixpoint local_dot_p2 (xs ys : list RssVecElem) : Z :=
  match xs, ys with
  | x :: xt, y :: yt =>
      fp_add (rss_local_prod (s2 x) (s0 x) (s2 y) (s0 y)) (local_dot_p2 xt yt)
  | _, _ => 0
  end.

Lemma local_dots_sum_exact :
  forall xs ys,
    fp_add (fp_add (local_dot_p0 xs ys) (local_dot_p1 xs ys)) (local_dot_p2 xs ys)
    = clear_dot xs ys mod p61.
Proof.
  intros xs.
  induction xs as [| x xt IH]; intros [| y yt].
  - simpl. unfold fp_add. vm_compute. reflexivity.
  - simpl. unfold fp_add. vm_compute. reflexivity.
  - simpl. unfold fp_add. vm_compute. reflexivity.
  - simpl.
    pose proof (IH yt) as Htail.
    pose proof (rss_1rtt_scalar_mul_exact (s0 x) (s1 x) (s2 x) (s0 y) (s1 y) (s2 y) 0 0 0) as Hhead.
    repeat rewrite rss_local_prod_mod in *.
    unfold fp_add, fp_sub, fp_mul in *.
    rewrite Z.mod_mod by exact p61_neq_0.
    transitivity
      ((((s0 x * s0 y + s0 x * s1 y + s1 x * s0 y)
         + (s1 x * s1 y + s1 x * s2 y + s2 x * s1 y)
         + (s2 x * s2 y + s2 x * s0 y + s0 x * s2 y))
        + (local_dot_p0 xt yt + local_dot_p1 xt yt + local_dot_p2 xt yt)) mod p61).
    + transitivity
        ((((s0 x * s0 y + s0 x * s1 y + s1 x * s0 y) + local_dot_p0 xt yt)
          + ((s1 x * s1 y + s1 x * s2 y + s2 x * s1 y) + local_dot_p1 xt yt)
          + ((s2 x * s2 y + s2 x * s0 y + s0 x * s2 y) + local_dot_p2 xt yt)) mod p61).
      * apply mod_add_congr.
        -- rewrite Z.mod_mod by exact p61_neq_0.
           rewrite Z.add_mod_idemp_l by exact p61_neq_0.
           rewrite Z.add_mod_idemp_r by exact p61_neq_0.
           apply mod_add_congr.
           ++ apply mod_add_congr; [apply Z.mod_mod; exact p61_neq_0 | reflexivity].
           ++ apply mod_add_congr; [apply Z.mod_mod; exact p61_neq_0 | reflexivity].
        -- rewrite Z.mod_mod by exact p61_neq_0.
           apply mod_add_congr; [apply Z.mod_mod; exact p61_neq_0 | reflexivity].
      * f_equal. ring.
    + apply mod_add_congr.
      * transitivity (((s0 x + s1 x + s2 x) * (s0 y + s1 y + s2 y)) mod p61).
        -- f_equal. ring.
        -- symmetry.
           rewrite Z.mod_mod by exact p61_neq_0.
           apply mod_mul_congr.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
      * rewrite Z.add_mod_idemp_l in Htail by exact p61_neq_0.
        exact Htail.
Qed.

Theorem rss_1rtt_inner_product_exact :
  forall xs ys r01 r12 r20,
    fp_add
      (fp_add (fp_add (local_dot_p0 xs ys) (fp_sub r01 r20))
              (fp_add (local_dot_p1 xs ys) (fp_sub r12 r01)))
      (fp_add (local_dot_p2 xs ys) (fp_sub r20 r12))
    = clear_dot xs ys mod p61.
Proof.
  intros xs ys r01 r12 r20.
  rewrite <- local_dots_sum_exact.
  unfold fp_add, fp_sub.
  transitivity
    (((local_dot_p0 xs ys + (r01 - r20))
      + (local_dot_p1 xs ys + (r12 - r01))
      + (local_dot_p2 xs ys + (r20 - r12))) mod p61).
  - apply mod_add_congr.
    + rewrite Z.mod_mod by exact p61_neq_0.
      rewrite Z.add_mod_idemp_l by exact p61_neq_0.
      rewrite Z.add_mod_idemp_r by exact p61_neq_0.
      apply mod_add_congr.
      * apply mod_add_congr; [reflexivity | apply Z.mod_mod; exact p61_neq_0].
      * apply mod_add_congr; [reflexivity | apply Z.mod_mod; exact p61_neq_0].
    + rewrite Z.mod_mod by exact p61_neq_0.
      apply mod_add_congr; [reflexivity | apply Z.mod_mod; exact p61_neq_0].
  - symmetry.
    rewrite Z.add_mod_idemp_l by exact p61_neq_0.
    f_equal. ring.
Qed.

Definition rss_local_mac_prod (ma mb : Fp61Ext2) (ya yb : Z) : Fp61Ext2 :=
  ext2_add (ext2_mul_base ma ya) (ext2_add (ext2_mul_base ma yb) (ext2_mul_base mb ya)).

Theorem rss_1rtt_mac_homomorphism :
  forall delta x0 x1 x2 mx0 mx1 mx2 y0 y1 y2 g01 g12 g20,
    ext2_add (ext2_add mx0 mx1) mx2 = ext2_mul_base delta (fp_add (fp_add x0 x1) x2) ->
    ext2_add
      (ext2_add (ext2_add (rss_local_mac_prod mx0 mx1 y0 y1) (ext2_sub g01 g20))
                (ext2_add (rss_local_mac_prod mx1 mx2 y1 y2) (ext2_sub g12 g01)))
      (ext2_add (rss_local_mac_prod mx2 mx0 y2 y0) (ext2_sub g20 g12))
    = ext2_mul_base delta
        (fp_mul (fp_add (fp_add x0 x1) x2) (fp_add (fp_add y0 y1) y2)).
Proof.
  intros [d0 d1] x0 x1 x2 [a0 a1] [b0 b1] [c0 c1] y0 y1 y2 [u0 u1] [v0 v1] [w0 w1] Hmac.
  unfold ext2_add, ext2_sub, rss_local_mac_prod, ext2_mul_base, fp_add, fp_sub, fp_mul in *.
  simpl in *.
  injection Hmac as Hm0 Hm1.
  repeat rewrite Z.add_mod_idemp_l in Hm0 by exact p61_neq_0.
  repeat rewrite Z.add_mod_idemp_l in Hm1 by exact p61_neq_0.
  rewrite Z.mul_mod_idemp_r in Hm0 by exact p61_neq_0.
  rewrite Z.mul_mod_idemp_r in Hm1 by exact p61_neq_0.
  f_equal.
  - transitivity
      ((((a0 + b0 + c0) * (y0 + y1 + y2)) + ((u0 - w0) + (v0 - u0) + (w0 - v0))) mod p61).
    + transitivity
        ((((a0 * y0 + (a0 * y1 + b0 * y0)) + (u0 - w0))
          + ((b0 * y1 + (b0 * y2 + c0 * y1)) + (v0 - u0))
          + ((c0 * y2 + (c0 * y0 + a0 * y2)) + (w0 - v0))) mod p61).
      * unfold fp_add. do 6 (repeat rewrite Z.mod_mod by exact p61_neq_0; try apply mod_add_congr; try reflexivity).
      * f_equal. ring.
    + replace ((u0 - w0) + (v0 - u0) + (w0 - v0)) with 0 by lia.
      replace ((a0 + b0 + c0) * (y0 + y1 + y2) + 0) with ((a0 + b0 + c0) * (y0 + y1 + y2)) by lia.
      transitivity ((d0 * (x0 + x1 + x2) * (y0 + y1 + y2)) mod p61).
      * apply mod_mul_congr; [exact Hm0 | reflexivity].
      * symmetry.
        rewrite Z.mul_mod_idemp_r by exact p61_neq_0.
        transitivity ((d0 * ((x0 + x1 + x2) * (y0 + y1 + y2))) mod p61).
        -- apply mod_mul_congr; [reflexivity |].
           apply mod_mul_congr.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
        -- f_equal. ring.
  - transitivity
      ((((a1 + b1 + c1) * (y0 + y1 + y2)) + ((u1 - w1) + (v1 - u1) + (w1 - v1))) mod p61).
    + transitivity
        ((((a1 * y0 + (a1 * y1 + b1 * y0)) + (u1 - w1))
          + ((b1 * y1 + (b1 * y2 + c1 * y1)) + (v1 - u1))
          + ((c1 * y2 + (c1 * y0 + a1 * y2)) + (w1 - v1))) mod p61).
      * unfold fp_add. do 6 (repeat rewrite Z.mod_mod by exact p61_neq_0; try apply mod_add_congr; try reflexivity).
      * f_equal. ring.
    + replace ((u1 - w1) + (v1 - u1) + (w1 - v1)) with 0 by lia.
      replace ((a1 + b1 + c1) * (y0 + y1 + y2) + 0) with ((a1 + b1 + c1) * (y0 + y1 + y2)) by lia.
      transitivity ((d1 * (x0 + x1 + x2) * (y0 + y1 + y2)) mod p61).
      * apply mod_mul_congr; [exact Hm1 | reflexivity].
      * symmetry.
        rewrite Z.mul_mod_idemp_r by exact p61_neq_0.
        transitivity ((d1 * ((x0 + x1 + x2) * (y0 + y1 + y2))) mod p61).
        -- apply mod_mul_congr; [reflexivity |].
           apply mod_mul_congr.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
           ++ rewrite Z.add_mod_idemp_l by exact p61_neq_0. apply Z.mod_mod. exact p61_neq_0.
        -- f_equal. ring.
Qed.

Theorem spdz_mac_check_completeness :
  forall d0 d1 d2 m0 m1 m2 y g01 g12 g20,
    ext2_add (ext2_add m0 m1) m2 = ext2_mul (ext2_add (ext2_add d0 d1) d2) y ->
    ext2_add
      (ext2_add
        (ext2_add (ext2_sub m0 (ext2_mul d0 y)) (ext2_sub g01 g20))
        (ext2_add (ext2_sub m1 (ext2_mul d1 y)) (ext2_sub g12 g01)))
      (ext2_add (ext2_sub m2 (ext2_mul d2 y)) (ext2_sub g20 g12))
    = ext2_zero.
Proof.
  intros [da0 da1] [db0 db1] [dc0 dc1] [ma0 ma1] [mb0 mb1] [mc0 mc1] [y0 y1] [u0 u1] [v0 v1] [w0 w1] Hmac.
  unfold ext2_add, ext2_sub, ext2_mul, ext2_zero, fp_add, fp_sub in *.
  simpl in *.
  injection Hmac as Hm0 Hm1.
  rewrite Z.add_mod_idemp_l in Hm0 by exact p61_neq_0.
  rewrite Z.add_mod_idemp_l in Hm1 by exact p61_neq_0.
  f_equal.
  - transitivity
      (((ma0 + mb0 + mc0)
        - ((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)
        + ((u0 - w0) + (v0 - u0) + (w0 - v0))) mod p61).
    + transitivity
        ((((ma0 - (da0 * y0 - da1 * y1)) + (u0 - w0))
          + ((mb0 - (db0 * y0 - db1 * y1)) + (v0 - u0))
          + ((mc0 - (dc0 * y0 - dc1 * y1)) + (w0 - v0))) mod p61).
      * apply mod_add_congr.
        -- rewrite Z.mod_mod by exact p61_neq_0.
           rewrite Z.add_mod_idemp_l by exact p61_neq_0.
           rewrite Z.add_mod_idemp_r by exact p61_neq_0.
           apply mod_add_congr.
           ++ apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
           ++ apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
        -- rewrite Z.mod_mod by exact p61_neq_0.
           apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
      * f_equal. ring.
    + replace ((u0 - w0) + (v0 - u0) + (w0 - v0)) with 0 by lia.
      replace ((ma0 + mb0 + mc0) - ((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1) + 0)
        with ((ma0 + mb0 + mc0) - ((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)) by lia.
      transitivity
        ((((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)
          - ((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)) mod p61).
      * apply mod_sub_congr; [| reflexivity].
        rewrite Hm0.
        apply mod_sub_congr; apply mod_mul_congr; try reflexivity;
          rewrite Z.add_mod_idemp_l by exact p61_neq_0; apply Z.mod_mod; exact p61_neq_0.
      * replace (((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)
                 - ((da0 + db0 + dc0) * y0 - (da1 + db1 + dc1) * y1)) with 0 by lia.
        apply Z.mod_0_l. exact p61_neq_0.
  - transitivity
      (((ma1 + mb1 + mc1)
        - ((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)
        + ((u1 - w1) + (v1 - u1) + (w1 - v1))) mod p61).
    + transitivity
        ((((ma1 - (da0 * y1 + da1 * y0)) + (u1 - w1))
          + ((mb1 - (db0 * y1 + db1 * y0)) + (v1 - u1))
          + ((mc1 - (dc0 * y1 + dc1 * y0)) + (w1 - v1))) mod p61).
      * apply mod_add_congr.
        -- rewrite Z.mod_mod by exact p61_neq_0.
           rewrite Z.add_mod_idemp_l by exact p61_neq_0.
           rewrite Z.add_mod_idemp_r by exact p61_neq_0.
           apply mod_add_congr.
           ++ apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
           ++ apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
        -- rewrite Z.mod_mod by exact p61_neq_0.
           apply mod_add_congr; [rewrite fp_sub_mod_r; apply Z.mod_mod; exact p61_neq_0 | apply Z.mod_mod; exact p61_neq_0].
      * f_equal. ring.
    + replace ((u1 - w1) + (v1 - u1) + (w1 - v1)) with 0 by lia.
      replace ((ma1 + mb1 + mc1) - ((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0) + 0)
        with ((ma1 + mb1 + mc1) - ((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)) by lia.
      transitivity
        ((((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)
          - ((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)) mod p61).
      * apply mod_sub_congr; [| reflexivity].
        rewrite Hm1.
        apply mod_add_congr; apply mod_mul_congr; try reflexivity;
          rewrite Z.add_mod_idemp_l by exact p61_neq_0; apply Z.mod_mod; exact p61_neq_0.
      * replace (((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)
                 - ((da0 + db0 + dc0) * y1 + (da1 + db1 + dc1) * y0)) with 0 by lia.
        apply Z.mod_0_l. exact p61_neq_0.
Qed.

Theorem spdz_mac_forgery_unique_delta :
  forall delta1 delta2 ez ez_inv em,
    ext2_canon delta1 ->
    ext2_canon delta2 ->
    ext2_mul ez ez_inv = ext2_one ->
    ext2_mul delta1 ez = em ->
    ext2_mul delta2 ez = em ->
    delta1 = delta2.
Proof.
  intros delta1 delta2 ez ez_inv em Hd1 Hd2 Hinv Heq1 Heq2.
  assert (Hmul : ext2_mul (ext2_mul delta1 ez) ez_inv = ext2_mul (ext2_mul delta2 ez) ez_inv).
  { rewrite Heq1, Heq2. reflexivity. }
  rewrite !ext2_mul_assoc in Hmul.
  rewrite Hinv in Hmul.
  rewrite (ext2_mul_one_r delta1 Hd1) in Hmul.
  rewrite (ext2_mul_one_r delta2 Hd2) in Hmul.
  exact Hmul.
Qed.

Theorem spdz_zk_batch_unique_challenge :
  forall rem w w_inv chi1 chi2,
    ext2_canon chi1 ->
    ext2_canon chi2 ->
    ext2_mul w w_inv = ext2_one ->
    ext2_add rem (ext2_mul chi1 w) = ext2_zero ->
    ext2_add rem (ext2_mul chi2 w) = ext2_zero ->
    chi1 = chi2.
Proof.
  intros rem w w_inv chi1 chi2 Hc1 Hc2 Hinv Hz1 Hz2.
  assert (H1 : ext2_mul chi1 w = ext2_sub ext2_zero rem).
  { rewrite <- Hz1. symmetry. apply ext2_add_sub_cancel_l. apply ext2_mul_canon. }
  assert (H2 : ext2_mul chi2 w = ext2_sub ext2_zero rem).
  { rewrite <- Hz2. symmetry. apply ext2_add_sub_cancel_l. apply ext2_mul_canon. }
  apply (spdz_mac_forgery_unique_delta chi1 chi2 w w_inv (ext2_sub ext2_zero rem)); assumption.
Qed.

Theorem matrix_reshare_comm_savings_exact :
  forall m k n : Z,
    0 <= m -> 0 <= k -> 0 <= n ->
    2 * m * k * n = (2 * k) * (m * n).
Proof.
  intros m k n Hm Hk Hn. ring.
Qed.

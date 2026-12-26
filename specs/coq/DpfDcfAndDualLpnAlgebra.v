From Coq Require Import ZArith Lia Bool List.
Import ListNotations.

Open Scope Z_scope.

Definition P61 : Z := 2305843009213693951.

Lemma p61_pos : 0 < P61.
Proof.
  unfold P61. lia.
Qed.

Theorem z_lxor_cancel : forall a b : Z,
  Z.lxor (Z.lxor a b) b = a.
Proof.
  intros a b.
  rewrite Z.lxor_assoc, Z.lxor_nilpotent, Z.lxor_0_r.
  reflexivity.
Qed.

Theorem z_lxor_cancel_left : forall a b : Z,
  Z.lxor a (Z.lxor a b) = b.
Proof.
  intros a b.
  rewrite <- Z.lxor_assoc, Z.lxor_nilpotent, Z.lxor_0_l.
  reflexivity.
Qed.

Theorem dpf_xor_share_reconstruction : forall m beta x alpha : Z,
  let k0 := m in
  let k1 := if Z.eqb x alpha then Z.lxor m beta else m in
  Z.lxor k0 k1 = if Z.eqb x alpha then beta else 0.
Proof.
  intros m beta x alpha k0 k1.
  unfold k0, k1.
  destruct (Z.eqb x alpha).
  - exact (z_lxor_cancel_left m beta).
  - exact (Z.lxor_nilpotent m).
Qed.

Theorem dcf_xor_share_reconstruction : forall m beta x alpha : Z,
  let k0 := m in
  let k1 := if Z.ltb x alpha then Z.lxor m beta else m in
  Z.lxor k0 k1 = if Z.ltb x alpha then beta else 0.
Proof.
  intros m beta x alpha k0 k1.
  unfold k0, k1.
  destruct (Z.ltb x alpha).
  - exact (z_lxor_cancel_left m beta).
  - exact (Z.lxor_nilpotent m).
Qed.

Theorem dcf_additive_mod_p61_complement : forall v0 v1 target : Z,
  let cw := (target - v0 - v1) mod P61 in
  let s0 := v0 + cw in
  let s1 := v1 in
  (s0 + s1) mod P61 = target mod P61.
Proof.
  intros v0 v1 target cw s0 s1.
  unfold s0, s1, cw.
  assert (Hrew : v0 + (target - v0 - v1) mod P61 + v1 =
                 (target - v0 - v1) mod P61 + (v0 + v1)) by lia.
  rewrite Hrew.
  rewrite Zplus_mod_idemp_l.
  f_equal.
  lia.
Qed.

Theorem dcf_additive_mod_p61_diff_complement : forall v0 v1 target : Z,
  let cw := (v1 - v0 + target) mod P61 in
  let s0 := v0 + cw in
  let s1 := v1 in
  (s0 - s1) mod P61 = target mod P61.
Proof.
  intros v0 v1 target cw s0 s1.
  unfold s0, s1, cw.
  assert (Hrew : v0 + (v1 - v0 + target) mod P61 - v1 =
                 (v1 - v0 + target) mod P61 + (v0 - v1)) by lia.
  rewrite Hrew.
  rewrite Zplus_mod_idemp_l.
  f_equal.
  lia.
Qed.

Theorem mask_xor_involution : forall s m : Z,
  Z.lxor (Z.lxor s m) m = s.
Proof.
  intros s m.
  exact (z_lxor_cancel s m).
Qed.

Theorem mask_xor_bijection_unique : forall s m1 m2 : Z,
  Z.lxor s m1 = Z.lxor s m2 -> m1 = m2.
Proof.
  intros s m1 m2 Heq.
  assert (Hx : Z.lxor s (Z.lxor s m1) = Z.lxor s (Z.lxor s m2)).
  { rewrite Heq. reflexivity. }
  rewrite !z_lxor_cancel_left in Hx.
  exact Hx.
Qed.

Theorem mask_xor_surjective : forall s t : Z,
  exists m : Z, Z.lxor s m = t.
Proof.
  intros s t.
  exists (Z.lxor s t).
  exact (z_lxor_cancel_left s t).
Qed.

Theorem mask_xor_unique_mask : forall s t : Z,
  exists! m : Z, Z.lxor s m = t.
Proof.
  intros s t.
  exists (Z.lxor s t).
  split.
  - exact (z_lxor_cancel_left s t).
  - intros m Hm.
    apply (mask_xor_bijection_unique s).
    rewrite Hm.
    exact (z_lxor_cancel_left s t).
Qed.

Theorem dpf_single_party_uniform_view : forall beta x alpha view : Z,
  exists! m : Z,
    (if Z.eqb x alpha then Z.lxor m beta else m) = view.
Proof.
  intros beta x alpha view.
  destruct (Z.eqb x alpha).
  - exists (Z.lxor view beta).
    split.
    + exact (z_lxor_cancel view beta).
    + intros m Hm.
      assert (Hx : Z.lxor (Z.lxor m beta) beta = Z.lxor view beta).
      { rewrite Hm. reflexivity. }
      rewrite z_lxor_cancel in Hx.
      symmetry. exact Hx.
  - exists view.
    split.
    + reflexivity.
    + intros m Hm. symmetry. exact Hm.
Qed.

Theorem dcf_single_party_uniform_view : forall beta x alpha view : Z,
  exists! m : Z,
    (if Z.ltb x alpha then Z.lxor m beta else m) = view.
Proof.
  intros beta x alpha view.
  destruct (Z.ltb x alpha).
  - exists (Z.lxor view beta).
    split.
    + exact (z_lxor_cancel view beta).
    + intros m Hm.
      assert (Hx : Z.lxor (Z.lxor m beta) beta = Z.lxor view beta).
      { rewrite Hm. reflexivity. }
      rewrite z_lxor_cancel in Hx.
      symmetry. exact Hx.
  - exists view.
    split.
    + reflexivity.
    + intros m Hm. symmetry. exact Hm.
Qed.

Definition gf2_add (a b : bool) : bool := xorb a b.

Fixpoint gf2_vec_add (u v : list bool) : list bool :=
  match u, v with
  | x :: xs, y :: ys => gf2_add x y :: gf2_vec_add xs ys
  | _, _ => []
  end.

Fixpoint gf2_dot (r e : list bool) : bool :=
  match r, e with
  | h :: hs, x :: xs => gf2_add (andb h x) (gf2_dot hs xs)
  | _, _ => false
  end.

Fixpoint gf2_mat_vec (H : list (list bool)) (e : list bool) : list bool :=
  match H with
  | [] => []
  | row :: rows => gf2_dot row e :: gf2_mat_vec rows e
  end.

Lemma gf2_add_assoc : forall a b c : bool,
  gf2_add (gf2_add a b) c = gf2_add a (gf2_add b c).
Proof.
  intros [] [] []; reflexivity.
Qed.

Lemma gf2_add_comm : forall a b : bool,
  gf2_add a b = gf2_add b a.
Proof.
  intros [] []; reflexivity.
Qed.

Lemma gf2_add_self : forall a : bool,
  gf2_add a a = false.
Proof.
  intros []; reflexivity.
Qed.

Lemma gf2_add_interchange : forall a b c d : bool,
  gf2_add (gf2_add a b) (gf2_add c d) =
  gf2_add (gf2_add a c) (gf2_add b d).
Proof.
  intros [] [] [] []; reflexivity.
Qed.

Lemma gf2_and_add_distrib_l : forall h x y : bool,
  andb h (gf2_add x y) = gf2_add (andb h x) (andb h y).
Proof.
  intros [] [] []; reflexivity.
Qed.

Theorem gf2_dot_add_right : forall r e1 e2 : list bool,
  length e1 = length e2 ->
  gf2_dot r (gf2_vec_add e1 e2) = gf2_add (gf2_dot r e1) (gf2_dot r e2).
Proof.
  intro r.
  induction r as [| h hs IH]; intros e1 e2 Hlen.
  - simpl. reflexivity.
  - destruct e1 as [| x1 xs1]; destruct e2 as [| x2 xs2].
    + simpl. reflexivity.
    + simpl in Hlen. discriminate Hlen.
    + simpl in Hlen. discriminate Hlen.
    + simpl in Hlen.
      injection Hlen as Hlen_tail.
      simpl.
      rewrite (IH xs1 xs2 Hlen_tail).
      rewrite gf2_and_add_distrib_l.
      apply gf2_add_interchange.
Qed.

Theorem gf2_dot_self_add_zero : forall r e : list bool,
  gf2_dot r (gf2_vec_add e e) = false.
Proof.
  intros r e.
  rewrite (gf2_dot_add_right r e e eq_refl).
  apply gf2_add_self.
Qed.

Theorem dual_lpn_syndrome_linear :
  forall (H : list (list bool)) (e1 e2 : list bool),
    length e1 = length e2 ->
    gf2_mat_vec H (gf2_vec_add e1 e2) =
    gf2_vec_add (gf2_mat_vec H e1) (gf2_mat_vec H e2).
Proof.
  intro H.
  induction H as [| row rows IH]; intros e1 e2 Hlen.
  - simpl. reflexivity.
  - simpl.
    rewrite (gf2_dot_add_right row e1 e2 Hlen).
    rewrite (IH e1 e2 Hlen).
    reflexivity.
Qed.

Fixpoint gf2_zeros (n : nat) : list bool :=
  match n with
  | O => []
  | S k => false :: gf2_zeros k
  end.

Theorem gf2_vec_add_length : forall u v : list bool,
  length u = length v ->
  length (gf2_vec_add u v) = length u.
Proof.
  intro u.
  induction u as [| x xs IH]; intros [| y ys] Hlen; simpl in *.
  - reflexivity.
  - discriminate Hlen.
  - discriminate Hlen.
  - injection Hlen as Hlen_tail.
    f_equal.
    exact (IH ys Hlen_tail).
Qed.

Theorem gf2_vec_add_comm : forall u v : list bool,
  gf2_vec_add u v = gf2_vec_add v u.
Proof.
  intro u.
  induction u as [| x xs IH]; intros [| y ys]; simpl.
  - reflexivity.
  - reflexivity.
  - reflexivity.
  - rewrite gf2_add_comm, (IH ys).
    reflexivity.
Qed.

Theorem gf2_vec_add_self : forall u : list bool,
  gf2_vec_add u u = gf2_zeros (length u).
Proof.
  intro u.
  induction u as [| x xs IH]; simpl.
  - reflexivity.
  - rewrite gf2_add_self, IH.
    reflexivity.
Qed.

Theorem gf2_vec_add_zeros_r : forall u : list bool,
  gf2_vec_add u (gf2_zeros (length u)) = u.
Proof.
  intro u.
  induction u as [| x xs IH]; simpl.
  - reflexivity.
  - rewrite IH.
    destruct x; reflexivity.
Qed.

Theorem gf2_vec_add_cancel_r : forall u v : list bool,
  length u = length v ->
  gf2_vec_add (gf2_vec_add u v) v = u.
Proof.
  intro u.
  induction u as [| x xs IH]; intros [| y ys] Hlen; simpl in *.
  - reflexivity.
  - discriminate Hlen.
  - discriminate Hlen.
  - injection Hlen as Hlen_tail.
    rewrite gf2_add_assoc, gf2_add_self.
    rewrite (IH ys Hlen_tail).
    destruct x; reflexivity.
Qed.

Theorem gf2_vec_add_cancel_l : forall u v : list bool,
  length u = length v ->
  gf2_vec_add u (gf2_vec_add u v) = v.
Proof.
  intros u v Hlen.
  rewrite (gf2_vec_add_comm u (gf2_vec_add u v)).
  rewrite (gf2_vec_add_comm u v).
  symmetry in Hlen.
  exact (gf2_vec_add_cancel_r v u Hlen).
Qed.

Theorem dual_lpn_syndrome_length :
  forall (H : list (list bool)) (e : list bool),
    length (gf2_mat_vec H e) = length H.
Proof.
  intro H.
  induction H as [| row rows IH]; intro e; simpl.
  - reflexivity.
  - f_equal. exact (IH e).
Qed.

Theorem dual_lpn_syndrome_zero_cancel :
  forall (H : list (list bool)) (e : list bool),
    gf2_mat_vec H (gf2_vec_add e e) = gf2_zeros (length H).
Proof.
  intro H.
  induction H as [| row rows IH]; intro e; simpl.
  - reflexivity.
  - rewrite gf2_dot_self_add_zero, (IH e).
    reflexivity.
Qed.

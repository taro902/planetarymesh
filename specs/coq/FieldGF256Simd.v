From Coq Require Import NArith Bool List PeanoNat Lia.
Import ListNotations.
Open Scope N_scope.

Definition gf256_poly : N := 285.

Definition gf256_add (a b : N) : N := N.lxor a b.

Definition gf256_xtime (a : N) : N :=
  let s := N.shiftl a 1 in
  let hi := N.shiftr a 7 in
  let mask := N.land (N.lxor (N.lnot hi 8) 255) 255 in
  N.land (N.lxor s (if N.eqb hi 1 then gf256_poly else 0)) 255.

Definition gf256_mul_step (a b acc : N) : N * N * N :=
  let acc' := if N.eqb (N.land b 1) 1 then N.lxor acc a else acc in
  let a' := gf256_xtime a in
  let b' := N.shiftr b 1 in
  (a', b', acc').

Definition gf256_mul (a b : N) : N :=
  let '(a0, b0, p0) := (N.land a 255, N.land b 255, 0) in
  let '(a1, b1, p1) := gf256_mul_step a0 b0 p0 in
  let '(a2, b2, p2) := gf256_mul_step a1 b1 p1 in
  let '(a3, b3, p3) := gf256_mul_step a2 b2 p2 in
  let '(a4, b4, p4) := gf256_mul_step a3 b3 p3 in
  let '(a5, b5, p5) := gf256_mul_step a4 b4 p4 in
  let '(a6, b6, p6) := gf256_mul_step a5 b5 p5 in
  let '(a7, b7, p7) := gf256_mul_step a6 b6 p6 in
  let '(_, _, p8) := gf256_mul_step a7 b7 p7 in
  p8.

Definition gf256_mul_nibble_simd (a b : N) : N :=
  let lo := N.land b 15 in
  let hi := N.land b 240 in
  N.lxor (gf256_mul a lo) (gf256_mul a hi).

Definition all_bytes : list N :=
  map N.of_nat (seq 0 256).

Lemma in_all_bytes : forall x : N, x < 256 -> In x all_bytes.
Proof.
  intros x Hx.
  unfold all_bytes.
  apply in_map_iff.
  exists (N.to_nat x).
  split; [apply N2Nat.id |].
  apply in_seq. lia.
Qed.

Lemma gf256_mul_comm_dec :
  forallb (fun a => forallb (fun b => N.eqb (gf256_mul a b) (gf256_mul b a)) all_bytes) all_bytes = true.
Proof. vm_compute. reflexivity. Qed.

Theorem gf256_mul_comm : forall a b : N,
  a < 256 -> b < 256 -> gf256_mul a b = gf256_mul b a.
Proof.
  intros a b Ha Hb.
  pose proof (proj1 (forallb_forall _ _) gf256_mul_comm_dec a (in_all_bytes a Ha)) as H1.
  pose proof (proj1 (forallb_forall _ _) H1 b (in_all_bytes b Hb)) as H2.
  apply N.eqb_eq. exact H2.
Qed.

Lemma gf256_nibble_simd_dec :
  forallb (fun a => forallb (fun b => N.eqb (gf256_mul_nibble_simd a b) (gf256_mul a b)) all_bytes) all_bytes = true.
Proof. vm_compute. reflexivity. Qed.

Theorem gf256_nibble_simd_exact : forall a b : N,
  a < 256 -> b < 256 -> gf256_mul_nibble_simd a b = gf256_mul a b.
Proof.
  intros a b Ha Hb.
  pose proof (proj1 (forallb_forall _ _) gf256_nibble_simd_dec a (in_all_bytes a Ha)) as H1.
  pose proof (proj1 (forallb_forall _ _) H1 b (in_all_bytes b Hb)) as H2.
  apply N.eqb_eq. exact H2.
Qed.

Lemma gf256_distrib_basis_dec :
  forallb (fun a =>
    forallb (fun i =>
      forallb (fun b =>
        N.eqb (gf256_mul a (gf256_add (N.shiftl 1 i) b))
              (gf256_add (gf256_mul a (N.shiftl 1 i)) (gf256_mul a b)))
      all_bytes)
    (map N.of_nat (seq 0 8)))
  all_bytes = true.
Proof. vm_compute. reflexivity. Qed.

Lemma gf256_invertible_dec :
  forallb (fun a =>
    if N.eqb a 0 then true
    else existsb (fun inv => N.eqb (gf256_mul a inv) 1) all_bytes)
  all_bytes = true.
Proof. vm_compute. reflexivity. Qed.

Theorem gf256_nonzero_invertible : forall a : N,
  0 < a < 256 -> exists inv : N, inv < 256 /\ gf256_mul a inv = 1.
Proof.
  intros a [Hpos Hlt].
  pose proof (proj1 (forallb_forall _ _) gf256_invertible_dec a (in_all_bytes a Hlt)) as H1.
  cbv beta in H1.
  destruct (N.eqb_spec a 0) as [Heq | _]; [lia |].
  apply existsb_exists in H1.
  destruct H1 as [inv [Hin Hmul]].
  exists inv.
  split.
  - unfold all_bytes in Hin. apply in_map_iff in Hin.
    destruct Hin as [k [<- Hk]]. apply in_seq in Hk. lia.
  - apply N.eqb_eq. exact Hmul.
Qed.

Lemma gf256_mul_zero_r : forall a : N, gf256_mul a 0 = 0.
Proof. intro a. unfold gf256_mul, gf256_mul_step. simpl. reflexivity. Qed.

Fixpoint gf256_dot (u v : list N) : N :=
  match u, v with
  | x :: xs, y :: ys => gf256_add (gf256_mul x y) (gf256_dot xs ys)
  | _, _ => 0
  end.

Fixpoint gf256_vec_add (x y : list N) : list N :=
  match x, y with
  | a :: xs, b :: ys => gf256_add a b :: gf256_vec_add xs ys
  | _, _ => []
  end.

Lemma gf256_add_comm : forall a b, gf256_add a b = gf256_add b a.
Proof. intros. unfold gf256_add. apply N.lxor_comm. Qed.

Lemma gf256_add_assoc : forall a b c,
  gf256_add (gf256_add a b) c = gf256_add a (gf256_add b c).
Proof. intros. unfold gf256_add. apply N.lxor_assoc. Qed.

Lemma gf256_dot_additive :
  (forall a b c, a < 256 -> b < 256 -> c < 256 ->
     gf256_mul a (gf256_add b c) = gf256_add (gf256_mul a b) (gf256_mul a c)) ->
  forall u x y,
    Forall (fun e => e < 256) u ->
    Forall (fun e => e < 256) x ->
    Forall (fun e => e < 256) y ->
    length u = length x ->
    length x = length y ->
    gf256_dot u (gf256_vec_add x y) = gf256_add (gf256_dot u x) (gf256_dot u y).
Proof.
  intros Hdist u.
  induction u as [| a us IH]; intros [| b xs] [| c ys] Hu Hx Hy Hlen1 Hlen2;
    simpl in *; try discriminate; try reflexivity.
  inversion Hu; inversion Hx; inversion Hy; subst.
  rewrite Hdist by assumption.
  rewrite IH by (assumption || lia).
  unfold gf256_add.
  rewrite !N.lxor_assoc.
  f_equal.
  rewrite <- N.lxor_assoc.
  rewrite (N.lxor_comm (gf256_mul a c) (gf256_dot us xs)).
  rewrite N.lxor_assoc.
  reflexivity.
Qed.
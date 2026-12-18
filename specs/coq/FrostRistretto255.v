From Coq Require Import ZArith Lia List.

Import ListNotations.
Open Scope Z_scope.

Definition L_order : Z :=
  7237005577332262213973186563042994240857116359379907606001950938285454250989.

Lemma L_order_pos : L_order > 0.
Proof.
  unfold L_order. lia.
Qed.

Lemma L_order_neq_0 : L_order <> 0.
Proof.
  unfold L_order. lia.
Qed.

Lemma L_order_exact_def :
  L_order = 2 ^ 252 + 27742317777372353535851937790883648493.
Proof.
  vm_compute. reflexivity.
Qed.

Section FrostGroupAlgebra.

Variable G : Type.
Variable g_zero : G.
Variable g_base : G.
Variable g_add : G -> G -> G.
Variable g_smul : Z -> G -> G.

Hypothesis g_add_assoc : forall a b c : G, g_add (g_add a b) c = g_add a (g_add b c).
Hypothesis g_add_comm : forall a b : G, g_add a b = g_add b a.
Hypothesis g_add_zero_l : forall a : G, g_add g_zero a = a.
Hypothesis g_smul_add_l : forall x y : Z, forall p : G,
  g_smul (x + y) p = g_add (g_smul x p) (g_smul y p).
Hypothesis g_smul_add_r : forall x : Z, forall p q : G,
  g_smul x (g_add p q) = g_add (g_smul x p) (g_smul x q).
Hypothesis g_smul_mul : forall x y : Z, forall p : G,
  g_smul (x * y) p = g_smul x (g_smul y p).
Hypothesis g_smul_mod_L : forall x : Z, forall p : G,
  g_smul (x mod L_order) p = g_smul x p.
Hypothesis g_smul_zero_l : forall p : G, g_smul 0 p = g_zero.

Fixpoint z_sum (xs : list Z) : Z :=
  match xs with
  | [] => 0
  | h :: t => h + z_sum t
  end.

Fixpoint g_sum (xs : list G) : G :=
  match xs with
  | [] => g_zero
  | h :: t => g_add h (g_sum t)
  end.

Lemma g_add_zero_r : forall a : G, g_add a g_zero = a.
Proof.
  intros a.
  rewrite g_add_comm.
  apply g_add_zero_l.
Qed.

Lemma g_smul_sum_base : forall xs : list Z,
  g_smul (z_sum xs) g_base = g_sum (map (fun x => g_smul x g_base) xs).
Proof.
  induction xs as [| h t IH].
  - simpl. apply g_smul_zero_l.
  - simpl. rewrite g_smul_add_l, IH. reflexivity.
Qed.

Lemma g_sum_app : forall xs ys : list G,
  g_sum (xs ++ ys) = g_add (g_sum xs) (g_sum ys).
Proof.
  induction xs as [| h t IH]; intros ys.
  - simpl. rewrite g_add_zero_l. reflexivity.
  - simpl. rewrite IH, g_add_assoc. reflexivity.
Qed.

Lemma g_sum_add : forall xs ys : list G,
  length xs = length ys ->
  g_add (g_sum xs) (g_sum ys) =
  g_sum (map (fun p => g_add (fst p) (snd p)) (combine xs ys)).
Proof.
  induction xs as [| x xt IH]; intros [| y yt] Hlen.
  - simpl. rewrite g_add_zero_l. reflexivity.
  - simpl in Hlen. discriminate.
  - simpl in Hlen. discriminate.
  - simpl in Hlen. inversion Hlen as [Hlen'].
    simpl.
    rewrite <- (IH yt Hlen').
    rewrite !g_add_assoc.
    apply f_equal.
    rewrite <- !g_add_assoc.
    rewrite (g_add_comm (g_sum xt) y).
    rewrite g_add_assoc.
    reflexivity.
Qed.

Lemma g_smul_g_sum : forall c : Z, forall xs : list G,
  g_smul c (g_sum xs) = g_sum (map (fun p => g_smul c p) xs).
Proof.
  intros c.
  induction xs as [| h t IH].
  - simpl.
    rewrite <- (g_smul_zero_l g_base).
    rewrite <- g_smul_mul.
    replace (c * 0) with 0 by ring.
    reflexivity.
  - simpl. rewrite g_smul_add_r, IH. reflexivity.
Qed.

Record SignerTuple : Type := mkSigner {
  st_d : Z;
  st_e : Z;
  st_rho : Z;
  st_lam : Z;
  st_s : Z
}.

Definition signer_share_z (c : Z) (st : SignerTuple) : Z :=
  (st_d st + st_rho st * st_e st + st_lam st * st_s st * c) mod L_order.

Definition signer_R (st : SignerTuple) : G :=
  g_add (g_smul (st_d st) g_base) (g_smul (st_rho st) (g_smul (st_e st) g_base)).

Definition signer_Y_scaled (st : SignerTuple) : G :=
  g_smul (st_lam st) (g_smul (st_s st) g_base).

Theorem frost_per_share_verification : forall (c : Z) (st : SignerTuple),
  g_smul (signer_share_z c st) g_base =
  g_add (signer_R st) (g_smul c (signer_Y_scaled st)).
Proof.
  intros c [d e rho lam s].
  unfold signer_share_z, signer_R, signer_Y_scaled. simpl.
  rewrite g_smul_mod_L.
  rewrite !g_smul_add_l.
  rewrite g_smul_mul.
  replace (lam * s * c) with (c * (lam * s)) by ring.
  rewrite !g_smul_mul.
  reflexivity.
Qed.

Lemma z_sum_mod_g_smul : forall xs : list Z,
  g_smul (z_sum (map (fun x => x mod L_order) xs)) g_base =
  g_smul (z_sum xs) g_base.
Proof.
  induction xs as [| h t IH].
  - reflexivity.
  - simpl. rewrite !g_smul_add_l, g_smul_mod_L, IH. reflexivity.
Qed.

Lemma map_combine_same : forall (A B C : Type) (f : A -> B) (h : A -> C) (k : B -> C -> G) (xs : list A),
  map (fun p => k (fst p) (snd p)) (combine (map f xs) (map h xs)) =
  map (fun x => k (f x) (h x)) xs.
Proof.
  intros A B C f h k.
  induction xs as [| a t IH].
  - reflexivity.
  - simpl. rewrite IH. reflexivity.
Qed.

Theorem frost_aggregate_completeness : forall (c : Z) (signers : list SignerTuple),
  let z_agg := (z_sum (map (signer_share_z c) signers)) mod L_order in
  let R_agg := g_sum (map signer_R signers) in
  let Y_group := g_sum (map signer_Y_scaled signers) in
  g_smul z_agg g_base = g_add R_agg (g_smul c Y_group).
Proof.
  intros c signers.
  simpl.
  rewrite g_smul_mod_L.
  rewrite g_smul_sum_base.
  rewrite map_map.
  rewrite g_smul_g_sum.
  rewrite map_map.
  rewrite g_sum_add by (rewrite !map_length; reflexivity).
  rewrite map_combine_same.
  f_equal.
  apply map_ext.
  intros st.
  apply frost_per_share_verification.
Qed.

End FrostGroupAlgebra.

Definition lagrange_2_3_s1_s3_id1 : Z := 3 * 3618502788666131106986593281521497120428558179689953803000975469142727125495 mod L_order.
Definition lagrange_2_3_s1_s3_id3 : Z := (L_order - 3618502788666131106986593281521497120428558179689953803000975469142727125495) mod L_order.

Theorem lagrange_2_3_s1_s3_identity : forall s0 s1 : Z,
  (lagrange_2_3_s1_s3_id1 * (s0 + s1 * 1) + lagrange_2_3_s1_s3_id3 * (s0 + s1 * 3)) mod L_order =
  s0 mod L_order.
Proof.
  intros s0 s1.
  unfold lagrange_2_3_s1_s3_id1, lagrange_2_3_s1_s3_id3.
  assert (Hsum : (3 * 3618502788666131106986593281521497120428558179689953803000975469142727125495 mod L_order +
                  (L_order - 3618502788666131106986593281521497120428558179689953803000975469142727125495) mod L_order) mod L_order = 1)
    by (vm_compute; reflexivity).
  assert (Hlin : (3 * 3618502788666131106986593281521497120428558179689953803000975469142727125495 mod L_order * 1 +
                  (L_order - 3618502788666131106986593281521497120428558179689953803000975469142727125495) mod L_order * 3) mod L_order = 0)
    by (vm_compute; reflexivity).
  set (l1 := 3 * 3618502788666131106986593281521497120428558179689953803000975469142727125495 mod L_order) in *.
  set (l3 := (L_order - 3618502788666131106986593281521497120428558179689953803000975469142727125495) mod L_order) in *.
  replace (l1 * (s0 + s1 * 1) + l3 * (s0 + s1 * 3))
    with ((l1 + l3) * s0 + (l1 * 1 + l3 * 3) * s1) by ring.
  rewrite Zplus_mod.
  rewrite (Zmult_mod (l1 + l3)), Hsum.
  rewrite (Zmult_mod (l1 * 1 + l3 * 3)), Hlin.
  rewrite ?Zmult_mod_idemp_l, ?Zmult_mod_idemp_r, ?Zplus_mod_idemp_l, ?Zplus_mod_idemp_r.
  apply f_equal2; [ring | reflexivity].
Qed.

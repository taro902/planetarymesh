From Coq Require Import ZArith Lia.
Open Scope Z_scope.

Definition L_order : Z := 2 ^ 252 + 27742317777372353535851937790883648493.

Lemma L_order_bounds : 2 ^ 252 < L_order < 2 ^ 253.
Proof. unfold L_order. vm_compute. split; reflexivity. Qed.

Lemma cofactor_8_gt_p25519 : 2 ^ 255 - 19 < 8 * L_order < 2 ^ 256.
Proof. unfold L_order. vm_compute. split; reflexivity. Qed.

Section AbstractPrimeOrderGroup.
  Variable G : Type.
  Variable g_add : G -> G -> G.
  Variable g_zero : G.
  Variable g_neg : G -> G.
  Variable g_smul : Z -> G -> G.

  Hypothesis g_smul_add : forall a b P, g_smul (a + b) P = g_add (g_smul a P) (g_smul b P).
  Hypothesis g_smul_mul : forall a b P, g_smul (a * b) P = g_smul a (g_smul b P).
  Hypothesis g_smul_mod : forall a P, g_smul (a mod L_order) P = g_smul a P.
  Hypothesis g_add_assoc : forall P Q R, g_add (g_add P Q) R = g_add P (g_add Q R).
  Hypothesis g_add_inv_r : forall P, g_add P (g_neg P) = g_zero.
  Hypothesis g_add_zero_r : forall P, g_add P g_zero = P.
  Hypothesis g_smul_neg : forall a P, g_neg (g_smul a P) = g_smul (-a) P.

  Definition ecvrf_verify_equations (B H Y Gamma U V : G) (c s : Z) : Prop :=
    g_add (g_smul s B) (g_neg (g_smul c Y)) = U /\
    g_add (g_smul s H) (g_neg (g_smul c Gamma)) = V.

  Theorem ecvrf_completeness :
    forall (B H : G) (sk k c : Z),
      let Y := g_smul sk B in
      let Gamma := g_smul sk H in
      let U := g_smul k B in
      let V := g_smul k H in
      let s := (k + c * sk) mod L_order in
      ecvrf_verify_equations B H Y Gamma U V c s.
  Proof.
    intros B H sk k c Y Gamma U V s.
    unfold ecvrf_verify_equations, Y, Gamma, U, V, s.
    split.
    - rewrite g_smul_mod, g_smul_add, <- g_smul_mul, g_add_assoc, g_add_inv_r, g_add_zero_r.
      reflexivity.
    - rewrite g_smul_mod, g_smul_add, <- g_smul_mul, g_add_assoc, g_add_inv_r, g_add_zero_r.
      reflexivity.
  Qed.

  Theorem threshold_2of2_lagrange_correct :
    forall (H : G) (s0 s1 l0 l1 sk : Z),
      (l0 * s0 + l1 * s1) mod L_order = sk mod L_order ->
      g_add (g_smul l0 (g_smul s0 H)) (g_smul l1 (g_smul s1 H)) = g_smul sk H.
  Proof.
    intros H s0 s1 l0 l1 sk Hrec.
    rewrite <- !g_smul_mul, <- g_smul_add.
    rewrite <- g_smul_mod, Hrec, g_smul_mod.
    reflexivity.
  Qed.
End AbstractPrimeOrderGroup.
Require Import ZArith.
Require Import Lia.

Open Scope Z_scope.

Definition RING_Q : Z := 3329.
Definition RING_N : Z := 256.
Definition AJTAI_ROWS : Z := 4.
Definition AJTAI_COLS : Z := 8.
Definition DECOMP_BASIS_B : Z := 16.
Definition DECOMP_DIGITS : Z := 3.
Definition FOLD_ARITY_16 : Z := 16.
Definition WIRE_HEADER_BYTES : Z := 32.
Definition LATTICE_PCD_PAYLOAD_HEADER_BYTES : Z := 72.
Definition LATTICE_PCD_MAX_BODY_BYTES : Z := 1048.
Definition WIRE_MAX_PAYLOAD_BYTES : Z := 1120.
Definition WIRE_MAX_FRAME_BYTES : Z := 1152.
Definition IPV6_MIN_MTU_BYTES : Z := 1280.

Definition com1d (m x : Z) : Z := (m * x) mod RING_Q.

Definition lin_comb_mod (a x b y : Z) : Z :=
  ((a * x) mod RING_Q + (b * y) mod RING_Q) mod RING_Q.

Definition com2d_row (m0 m1 x0 x1 : Z) : Z :=
  (m0 * x0 + m1 * x1) mod RING_Q.

Definition com_negacyclic_pair (m0 m1 x0 x1 : Z) : Z :=
  (m0 * x0 - m1 * x1) mod RING_Q.

Record Mod2Vec : Type := mkMod2 {
  v0 : Z;
  v1 : Z
}.

Definition mod2_lin_comb (a : Z) (x : Mod2Vec) (b : Z) (y : Mod2Vec) : Mod2Vec :=
  mkMod2 (lin_comb_mod a (v0 x) b (v0 y)) (lin_comb_mod a (v1 x) b (v1 y)).

Definition com2x2 (m00 m01 m10 m11 : Z) (w : Mod2Vec) : Mod2Vec :=
  mkMod2
    (com2d_row m00 m01 (v0 w) (v1 w))
    (com2d_row m10 m11 (v0 w) (v1 w)).

Definition decomp_d0 (c : Z) : Z := c mod 16.
Definition decomp_d1 (c : Z) : Z := (c / 16) mod 16.
Definition decomp_d2 (c : Z) : Z := c / 256.

Definition recompose_base16 (d0 d1 d2 : Z) : Z :=
  d0 + DECOMP_BASIS_B * d1 + DECOMP_BASIS_B * DECOMP_BASIS_B * d2.

Definition linf_centered (c : Z) : Z :=
  if Z_le_dec c (RING_Q / 2) then c else RING_Q - c.

Theorem ring_q_pos : 0 < RING_Q.
Proof.
  unfold RING_Q.
  lia.
Qed.

Theorem mul_swap_left : forall u v w : Z, u * (v * w) = v * (u * w).
Proof.
  intros u v w.
  rewrite (Z.mul_assoc u v w).
  rewrite (Z.mul_comm u v).
  rewrite <- (Z.mul_assoc v u w).
  reflexivity.
Qed.

Theorem mod_reduce_lin_comb :
  forall a x b y : Z,
    lin_comb_mod a x b y = (a * x + b * y) mod RING_Q.
Proof.
  intros a x b y.
  unfold lin_comb_mod.
  rewrite Zplus_mod_idemp_l.
  rewrite Zplus_mod_idemp_r.
  reflexivity.
Qed.

Theorem ajtai_1d_linear_homomorphism :
  forall m a x b y : Z,
    com1d m (a * x + b * y) = (a * com1d m x + b * com1d m y) mod RING_Q.
Proof.
  intros m a x b y.
  unfold com1d.
  rewrite Zplus_mod.
  rewrite Zmult_mod_idemp_r.
  rewrite Zmult_mod_idemp_r.
  rewrite <- Zplus_mod.
  f_equal.
  rewrite (Z.mul_add_distr_l m (a * x) (b * y)).
  rewrite (mul_swap_left m a x).
  rewrite (mul_swap_left m b y).
  reflexivity.
Qed.

Theorem ajtai_1d_mod_reduced_homomorphism :
  forall m a x b y : Z,
    com1d m (lin_comb_mod a x b y) = (a * com1d m x + b * com1d m y) mod RING_Q.
Proof.
  intros m a x b y.
  rewrite mod_reduce_lin_comb.
  unfold com1d at 1.
  rewrite Zmult_mod_idemp_r.
  exact (ajtai_1d_linear_homomorphism m a x b y).
Qed.

Theorem ajtai_2d_row_linear_homomorphism :
  forall m0 m1 a x0 x1 b y0 y1 : Z,
    com2d_row m0 m1 (a * x0 + b * y0) (a * x1 + b * y1) =
    (a * com2d_row m0 m1 x0 x1 + b * com2d_row m0 m1 y0 y1) mod RING_Q.
Proof.
  intros m0 m1 a x0 x1 b y0 y1.
  rewrite (Zplus_mod (a * com2d_row m0 m1 x0 x1) (b * com2d_row m0 m1 y0 y1) RING_Q).
  unfold com2d_row.
  rewrite Zmult_mod_idemp_r.
  rewrite Zmult_mod_idemp_r.
  rewrite <- (Zplus_mod (a * (m0 * x0 + m1 * x1)) (b * (m0 * y0 + m1 * y1)) RING_Q).
  f_equal.
  rewrite (Z.mul_add_distr_l m0 (a * x0) (b * y0)).
  rewrite (Z.mul_add_distr_l m1 (a * x1) (b * y1)).
  rewrite (Z.mul_add_distr_l a (m0 * x0) (m1 * x1)).
  rewrite (Z.mul_add_distr_l b (m0 * y0) (m1 * y1)).
  rewrite (mul_swap_left m0 a x0).
  rewrite (mul_swap_left m0 b y0).
  rewrite (mul_swap_left m1 a x1).
  rewrite (mul_swap_left m1 b y1).
  lia.
Qed.

Theorem ajtai_negacyclic_pair_homomorphism :
  forall m0 m1 a x0 x1 b y0 y1 : Z,
    com_negacyclic_pair m0 m1 (a * x0 + b * y0) (a * x1 + b * y1) =
    (a * com_negacyclic_pair m0 m1 x0 x1 + b * com_negacyclic_pair m0 m1 y0 y1) mod RING_Q.
Proof.
  intros m0 m1 a x0 x1 b y0 y1.
  unfold com_negacyclic_pair.
  rewrite Zplus_mod.
  rewrite Zmult_mod_idemp_r.
  rewrite Zmult_mod_idemp_r.
  rewrite <- Zplus_mod.
  f_equal.
  rewrite (Z.mul_add_distr_l m0 (a * x0) (b * y0)).
  rewrite (Z.mul_add_distr_l m1 (a * x1) (b * y1)).
  rewrite (Z.mul_sub_distr_l a (m0 * x0) (m1 * x1)).
  rewrite (Z.mul_sub_distr_l b (m0 * y0) (m1 * y1)).
  rewrite (mul_swap_left m0 a x0).
  rewrite (mul_swap_left m0 b y0).
  rewrite (mul_swap_left m1 a x1).
  rewrite (mul_swap_left m1 b y1).
  lia.
Qed.

Theorem ajtai_2x2_module_homomorphism :
  forall (m00 m01 m10 m11 a b : Z) (x y : Mod2Vec),
    com2x2 m00 m01 m10 m11 (mod2_lin_comb a x b y) =
    mod2_lin_comb a (com2x2 m00 m01 m10 m11 x) b (com2x2 m00 m01 m10 m11 y).
Proof.
  intros m00 m01 m10 m11 a b [x0 x1] [y0 y1].
  unfold com2x2, mod2_lin_comb; simpl.
  f_equal.
  - rewrite (mod_reduce_lin_comb a x0 b y0).
    rewrite (mod_reduce_lin_comb a x1 b y1).
    rewrite (mod_reduce_lin_comb a (com2d_row m00 m01 x0 x1) b (com2d_row m00 m01 y0 y1)).
    unfold com2d_row at 1.
    rewrite Zplus_mod.
    rewrite Zmult_mod_idemp_r.
    rewrite Zmult_mod_idemp_r.
    rewrite <- Zplus_mod.
    exact (ajtai_2d_row_linear_homomorphism m00 m01 a x0 x1 b y0 y1).
  - rewrite (mod_reduce_lin_comb a x0 b y0).
    rewrite (mod_reduce_lin_comb a x1 b y1).
    rewrite (mod_reduce_lin_comb a (com2d_row m10 m11 x0 x1) b (com2d_row m10 m11 y0 y1)).
    unfold com2d_row at 1.
    rewrite Zplus_mod.
    rewrite Zmult_mod_idemp_r.
    rewrite Zmult_mod_idemp_r.
    rewrite <- Zplus_mod.
    exact (ajtai_2d_row_linear_homomorphism m10 m11 a x0 x1 b y0 y1).
Qed.

Theorem base16_3digit_decomposition_exact :
  forall c : Z,
    0 <= c < RING_Q ->
    0 <= decomp_d0 c < DECOMP_BASIS_B /\
    0 <= decomp_d1 c < DECOMP_BASIS_B /\
    0 <= decomp_d2 c < DECOMP_BASIS_B /\
    recompose_base16 (decomp_d0 c) (decomp_d1 c) (decomp_d2 c) = c.
Proof.
  intros c Hc.
  unfold decomp_d0, decomp_d1, decomp_d2, recompose_base16, RING_Q, DECOMP_BASIS_B in *.
  pose proof (Z.div_mod c 16 ltac:(lia)) as Hdm0.
  pose proof (Z.mod_pos_bound c 16 ltac:(lia)) as Hmb0.
  pose proof (Z.div_mod (c / 16) 16 ltac:(lia)) as Hdm1.
  pose proof (Z.mod_pos_bound (c / 16) 16 ltac:(lia)) as Hmb1.
  pose proof (Z.div_mod c 256 ltac:(lia)) as Hdm2.
  pose proof (Z.mod_pos_bound c 256 ltac:(lia)) as Hmb2.
  lia.
Qed.

Theorem centered_linf_norm_bound_1664 :
  forall c : Z,
    0 <= c < RING_Q ->
    0 <= linf_centered c <= 1664 /\ RING_Q / 2 = 1664.
Proof.
  intros c Hc.
  unfold linf_centered, RING_Q in *.
  change (3329 / 2) with 1664.
  destruct (Z_le_dec c 1664); lia.
Qed.

Theorem lattice_pcd_wire_mtu_fit :
  72 + 1048 <= 1120 /\ 32 + 1120 <= 1152 /\ 1152 < 1280.
Proof.
  lia.
Qed.

Theorem lattice_pcd_wire_constants_mtu_fit :
  LATTICE_PCD_PAYLOAD_HEADER_BYTES + LATTICE_PCD_MAX_BODY_BYTES <= WIRE_MAX_PAYLOAD_BYTES /\
  WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES <= WIRE_MAX_FRAME_BYTES /\
  WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES.
Proof.
  unfold LATTICE_PCD_PAYLOAD_HEADER_BYTES, LATTICE_PCD_MAX_BODY_BYTES,
         WIRE_MAX_PAYLOAD_BYTES, WIRE_HEADER_BYTES,
         WIRE_MAX_FRAME_BYTES, IPV6_MIN_MTU_BYTES.
  lia.
Qed.

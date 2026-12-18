Require Import ZArith.
Require Import Lia.

Open Scope Z_scope.

Definition MLKEM_Q : Z := 3329.
Definition MLKEM_N : Z := 256.
Definition MLKEM_K : Z := 3.
Definition MLKEM_ZETA : Z := 17.
Definition BARRETT_V : Z := 20159.
Definition MONT_QINV : Z := -3327.

Theorem mlkem768_q_eq_3329 : MLKEM_Q = 3329.
Proof.
  reflexivity.
Qed.

Theorem mlkem768_zeta_pow_128_eq_neg1 :
  (Z.pow MLKEM_ZETA 128) mod MLKEM_Q = 3328.
Proof.
  unfold MLKEM_ZETA, MLKEM_Q.
  vm_compute.
  reflexivity.
Qed.

Theorem mlkem768_zeta_pow_256_eq_1 :
  (Z.pow MLKEM_ZETA 256) mod MLKEM_Q = 1.
Proof.
  replace 256 with (128 + 128) by lia.
  rewrite Z.pow_add_r; [| lia | lia].
  rewrite Zmult_mod.
  rewrite mlkem768_zeta_pow_128_eq_neg1.
  unfold MLKEM_Q.
  vm_compute.
  reflexivity.
Qed.

Theorem mlkem768_montgomery_qinv_identity :
  (MLKEM_Q * MONT_QINV) mod 65536 = 1.
Proof.
  unfold MLKEM_Q, MONT_QINV.
  vm_compute.
  reflexivity.
Qed.

Theorem mlkem768_montgomery_divisibility :
  forall a : Z,
    let t := (a * MONT_QINV) mod 65536 in
    (a - t * MLKEM_Q) mod 65536 = 0.
Proof.
  intros a t.
  unfold t, MONT_QINV, MLKEM_Q.
  rewrite Zminus_mod.
  rewrite Zmult_mod_idemp_l.
  rewrite <- Zminus_mod.
  replace (a - a * (-3327) * 3329) with ((a * 169) * 65536) by ring.
  apply Z_mod_mult.
Qed.

Definition barrett_reduce_z (a : Z) : Z :=
  let t := (BARRETT_V * a + 33554432) / 67108864 in
  a - t * MLKEM_Q.

Theorem mlkem768_barrett_congruence :
  forall a : Z,
    (barrett_reduce_z a) mod MLKEM_Q = a mod MLKEM_Q.
Proof.
  intro a.
  unfold barrett_reduce_z.
  set (t := (BARRETT_V * a + 33554432) / 67108864).
  replace (a - t * MLKEM_Q) with (a + (-t) * MLKEM_Q) by ring.
  apply Z_mod_plus_full.
Qed.

Theorem mlkem768_barrett_range_all_i16 :
  forall a : Z,
    -32768 <= a <= 32767 ->
    -1664 <= barrett_reduce_z a <= 1664.
Proof.
  intros a Ha.
  unfold barrett_reduce_z, BARRETT_V, MLKEM_Q.
  pose proof (Z.div_mod (20159 * a + 33554432) 67108864 ltac:(lia)) as Hdm.
  pose proof (Z.mod_pos_bound (20159 * a + 33554432) 67108864 ltac:(lia)) as Hmb.
  lia.
Qed.

Theorem mlkem768_single_datagram_mtu_fit :
  1088 + 24 <= 1120 /\ 32 + 1088 + 24 <= 1152 /\ 1152 < 1280.
Proof.
  lia.
Qed.

Theorem sphinx_3hop_40_shares_single_datagram_fit :
  24 + 128 + 40 * 24 <= 1120 /\ 32 + 24 + 128 + 40 * 24 <= 1152 /\ 1152 < 1280.
Proof.
  lia.
Qed.
From Coq Require Import ZArith Lia.

Open Scope Z_scope.

Definition Q_MLDSA : Z := 8380417.
Definition ZETA_MLDSA : Z := 1753.
Definition QINV_MLDSA : Z := 58728449.
Definition R32 : Z := 4294967296.

Lemma q_mldsa_pos : Q_MLDSA > 0.
Proof.
  unfold Q_MLDSA. lia.
Qed.

Lemma r32_pos : R32 > 0.
Proof.
  unfold R32. lia.
Qed.

Lemma mod_cong_add : forall a b c m : Z,
  a mod m = b mod m -> (a + c) mod m = (b + c) mod m.
Proof.
  intros a b c m Hab.
  rewrite Zplus_mod, Hab, <- Zplus_mod.
  reflexivity.
Qed.

Lemma mod_cong_mul : forall a b c m : Z,
  a mod m = b mod m -> (a * c) mod m = (b * c) mod m.
Proof.
  intros a b c m Hab.
  rewrite Zmult_mod, Hab, <- Zmult_mod.
  reflexivity.
Qed.

Lemma pow_double_mod : forall a e m : Z,
  e >= 0 ->
  (a ^ (2 * e)) mod m = (((a ^ e) mod m) * ((a ^ e) mod m)) mod m.
Proof.
  intros a e m He.
  replace (2 * e) with (e + e) by lia.
  rewrite Z.pow_add_r by lia.
  rewrite Zmult_mod.
  reflexivity.
Qed.

Theorem mldsa65_mont_inv_exact :
  (Q_MLDSA * QINV_MLDSA) mod R32 = 1.
Proof.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow2_mod : (ZETA_MLDSA ^ 2) mod Q_MLDSA = 3073009.
Proof.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow4_mod : (ZETA_MLDSA ^ 4) mod Q_MLDSA = 3602218.
Proof.
  replace 4 with (2 * 2) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow2_mod.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow8_mod : (ZETA_MLDSA ^ 8) mod Q_MLDSA = 5010068.
Proof.
  replace 8 with (2 * 4) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow4_mod.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow16_mod : (ZETA_MLDSA ^ 16) mod Q_MLDSA = 7778734.
Proof.
  replace 16 with (2 * 8) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow8_mod.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow32_mod : (ZETA_MLDSA ^ 32) mod Q_MLDSA = 5178923.
Proof.
  replace 32 with (2 * 16) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow16_mod.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow64_mod : (ZETA_MLDSA ^ 64) mod Q_MLDSA = 3765607.
Proof.
  replace 64 with (2 * 32) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow32_mod.
  vm_compute. reflexivity.
Qed.

Lemma zeta_pow128_mod : (ZETA_MLDSA ^ 128) mod Q_MLDSA = 4808194.
Proof.
  replace 128 with (2 * 64) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow64_mod.
  vm_compute. reflexivity.
Qed.

Theorem mldsa65_zeta_pow256_eq_neg1 :
  (ZETA_MLDSA ^ 256) mod Q_MLDSA = 8380416.
Proof.
  replace 256 with (2 * 128) by lia.
  rewrite pow_double_mod by lia.
  rewrite zeta_pow128_mod.
  vm_compute. reflexivity.
Qed.

Theorem mldsa65_zeta_pow512_eq_1 :
  (ZETA_MLDSA ^ 512) mod Q_MLDSA = 1.
Proof.
  replace 512 with (2 * 256) by lia.
  rewrite pow_double_mod by lia.
  rewrite mldsa65_zeta_pow256_eq_neg1.
  vm_compute. reflexivity.
Qed.

Theorem mldsa65_mont_reduce_exact : forall a : Z,
  let t := (a * QINV_MLDSA) mod R32 in
  let r := (a - t * Q_MLDSA) / R32 in
  (a - t * Q_MLDSA) mod R32 = 0 /\
  (r * R32) mod Q_MLDSA = a mod Q_MLDSA.
Proof.
  intros a t r.
  assert (Hdiv0 : (a - t * Q_MLDSA) mod R32 = 0).
  {
    unfold t.
    rewrite Zminus_mod.
    rewrite Zmult_mod.
    rewrite Zmod_mod.
    rewrite <- Zmult_mod.
    replace (a * QINV_MLDSA * Q_MLDSA) with (a * (Q_MLDSA * QINV_MLDSA)) by ring.
    rewrite Zmult_mod.
    rewrite mldsa65_mont_inv_exact.
    rewrite Z.mul_1_r.
    rewrite Zmod_mod.
    rewrite Z.sub_diag.
    apply Z.mod_0_l.
    unfold R32. lia.
  }
  split.
  - exact Hdiv0.
  - assert (Hdiv_eq : a - t * Q_MLDSA = R32 * r + (a - t * Q_MLDSA) mod R32).
    { unfold r. apply Z_div_mod_eq_full. }
    rewrite Hdiv0 in Hdiv_eq.
    assert (Hrel : r * R32 = a + (- t) * Q_MLDSA) by lia.
    rewrite Hrel.
    apply Z_mod_plus_full.
Qed.

Theorem mldsa65_butterfly_energy : forall u v w : Z,
  let t := w * v in
  (u + t) + (u - t) = 2 * u /\
  (u + t) - (u - t) = 2 * w * v.
Proof.
  intros u v w t.
  unfold t.
  split; ring.
Qed.
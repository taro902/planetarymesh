From Coq Require Import ZArith Lia.

Open Scope Z_scope.

Definition P61 : Z := 2305843009213693951.
Definition DOM14 : Z := 16384.

Definition ind_lt (a b : Z) : Z := if Z_lt_dec a b then 1 else 0.
Definition ind_ge (a b : Z) : Z := if Z_ge_dec a b then 1 else 0.

Lemma p61_pos : P61 > 0.
Proof.
  unfold P61. lia.
Qed.

Lemma mod_cong_add : forall a b c : Z,
  a mod P61 = b mod P61 -> (a + c) mod P61 = (b + c) mod P61.
Proof.
  intros a b c Hab.
  rewrite Zplus_mod, Hab, <- Zplus_mod.
  reflexivity.
Qed.

Lemma mod_cong_mul : forall a b c : Z,
  a mod P61 = b mod P61 -> (a * c) mod P61 = (b * c) mod P61.
Proof.
  intros a b c Hab.
  rewrite Zmult_mod, Hab, <- Zmult_mod.
  reflexivity.
Qed.

Lemma z_mod_add_k_p61 : forall a k : Z,
  (a + k * P61) mod P61 = a mod P61.
Proof.
  intros a k.
  apply Z_mod_plus_full.
Qed.

Theorem dcf_bgi_lose_reconstruction_t1_zero : forall v0 v1 v_alpha target : Z,
  let v_cw := (v1 - v0 - v_alpha + target) mod P61 in
  let p0 := v0 + v_cw in
  let p1 := v1 in
  (v_alpha + p0 - p1) mod P61 = target mod P61.
Proof.
  intros v0 v1 v_alpha target v_cw p0 p1.
  unfold p0, p1, v_cw.
  assert (Hrew : v_alpha + (v0 + (v1 - v0 - v_alpha + target) mod P61) - v1 =
                 (v1 - v0 - v_alpha + target) mod P61 + (v_alpha + v0 - v1)) by lia.
  rewrite Hrew.
  rewrite Zplus_mod.
  rewrite Zmod_mod.
  rewrite <- Zplus_mod.
  f_equal.
  lia.
Qed.

Theorem dcf_bgi_lose_reconstruction_t1_one : forall v0 v1 v_alpha target : Z,
  let v_cw := (-(v1 - v0 - v_alpha + target)) mod P61 in
  let p0 := v0 in
  let p1 := v1 + v_cw in
  (v_alpha + p0 - p1) mod P61 = target mod P61.
Proof.
  intros v0 v1 v_alpha target v_cw p0 p1.
  unfold p0, p1, v_cw.
  assert (Hrew : v_alpha + v0 - (v1 + (- (v1 - v0 - v_alpha + target)) mod P61) =
                 (v_alpha + v0 - v1) - (- (v1 - v0 - v_alpha + target)) mod P61) by lia.
  rewrite Hrew.
  rewrite Zminus_mod.
  rewrite Zmod_mod.
  rewrite <- Zminus_mod.
  f_equal.
  lia.
Qed.

Theorem dcf_bgi_post_diverge_cancel : forall v_shared : Z,
  (v_shared - v_shared) mod P61 = 0.
Proof.
  intros v_shared.
  replace (v_shared - v_shared) with 0 by lia.
  apply Z.mod_0_l.
  unfold P61. lia.
Qed.

Lemma shift_mod14_cases : forall a r : Z,
  0 <= a < DOM14 ->
  0 <= r < DOM14 ->
  (a + r < DOM14 -> (a + r) mod DOM14 = a + r) /\
  (a + r >= DOM14 -> (a + r) mod DOM14 = a + r - DOM14).
Proof.
  intros a r Ha Hr.
  split; intro Hc.
  - apply Z.mod_small. unfold DOM14 in *. lia.
  - assert (Heq : a + r = (a + r - DOM14) + 1 * DOM14) by lia.
    rewrite Heq at 1.
    rewrite Z_mod_plus_full.
    apply Z.mod_small.
    unfold DOM14 in *. lia.
Qed.

Theorem dcf_mod14_shifted_wrap_exact : forall x t r : Z,
  0 <= x < DOM14 ->
  0 <= t < DOM14 ->
  0 <= r < DOM14 ->
  ind_lt x t =
    ind_lt ((x + r) mod DOM14) ((t + r) mod DOM14)
    - ind_lt ((x + r) mod DOM14) r
    + ind_ge (t + r) DOM14.
Proof.
  intros x t r Hx Ht Hr.
  destruct (shift_mod14_cases x r Hx Hr) as [Hx_lo Hx_hi].
  destruct (shift_mod14_cases t r Ht Hr) as [Ht_lo Ht_hi].
  destruct (Z_lt_dec (x + r) DOM14) as [Hx1 | Hx2];
  destruct (Z_lt_dec (t + r) DOM14) as [Ht1 | Ht2].
  - rewrite Hx_lo by lia. rewrite Ht_lo by lia.
    unfold ind_lt, ind_ge, DOM14 in *.
    repeat destruct Z_lt_dec; repeat destruct Z_ge_dec; lia.
  - rewrite Hx_lo by lia. rewrite Ht_hi by lia.
    unfold ind_lt, ind_ge, DOM14 in *.
    repeat destruct Z_lt_dec; repeat destruct Z_ge_dec; lia.
  - rewrite Hx_hi by lia. rewrite Ht_lo by lia.
    unfold ind_lt, ind_ge, DOM14 in *.
    repeat destruct Z_lt_dec; repeat destruct Z_ge_dec; lia.
  - rewrite Hx_hi by lia. rewrite Ht_hi by lia.
    unfold ind_lt, ind_ge, DOM14 in *.
    repeat destruct Z_lt_dec; repeat destruct Z_ge_dec; lia.
Qed.

Theorem dcf_mod14_unmask_exact : forall x r : Z,
  0 <= x < DOM14 ->
  0 <= r < DOM14 ->
  x = ((x + r) mod DOM14) - r + DOM14 * ind_lt ((x + r) mod DOM14) r.
Proof.
  intros x r Hx Hr.
  destruct (shift_mod14_cases x r Hx Hr) as [Hx_lo Hx_hi].
  destruct (Z_lt_dec (x + r) DOM14) as [Hx1 | Hx2].
  - rewrite Hx_lo by lia.
    unfold ind_lt, DOM14 in *. destruct Z_lt_dec; lia.
  - rewrite Hx_hi by lia.
    unfold ind_lt, DOM14 in *. destruct Z_lt_dec; lia.
Qed.

Theorem spline_4interval_homomorphism_and_mac : forall k1 k2 k3 m0 m1 m2 m3 c0 c1 c2 c3 x r mac : Z,
  0 < k1 -> k1 < k2 -> k2 < k3 -> k3 < DOM14 ->
  0 <= x < DOM14 -> 0 <= r < DOM14 ->
  let x_hat := (x + r) mod DOM14 in
  let off := -r + DOM14 * ind_lt x_hat r in
  let m_sel := m3 + (m2 - m3) * ind_lt x k3 + (m1 - m2) * ind_lt x k2 + (m0 - m1) * ind_lt x k1 in
  let c_sel := c3 + (c2 - c3) * ind_lt x k3 + (c1 - c2) * ind_lt x k2 + (c0 - c1) * ind_lt x k1 in
  let c_tilde := c_sel + m_sel * off in
  let y_online := x_hat * m_sel + c_tilde in
  y_online mod P61 = (m_sel * x + c_sel) mod P61 /\
  ((x_hat * (m_sel * mac) + c_tilde * mac) mod P61 = (y_online * mac) mod P61).
Proof.
  intros k1 k2 k3 m0 m1 m2 m3 c0 c1 c2 c3 x r mac Hk1 Hk2 Hk3 Hk4 Hx Hr
         x_hat off m_sel c_sel c_tilde y_online.
  assert (Hunmask : x = x_hat + off).
  { unfold off, x_hat. transitivity (((x + r) mod DOM14) - r + DOM14 * ind_lt ((x + r) mod DOM14) r); [exact (dcf_mod14_unmask_exact x r Hx Hr) | ring]. }
  split.
  - unfold y_online, c_tilde.
    f_equal.
    rewrite Hunmask.
    ring.
  - unfold y_online.
    f_equal.
    ring.
Qed.

Theorem topk_pairwise_dcf_rank_additive : forall s0 s1 rank_exact : Z,
  (s0 + s1) mod P61 = rank_exact mod P61 ->
  0 <= rank_exact < P61 ->
  (s0 + s1) mod P61 = rank_exact.
Proof.
  intros s0 s1 rank_exact Heq Hrng.
  rewrite Heq.
  apply Z.mod_small.
  lia.
Qed.
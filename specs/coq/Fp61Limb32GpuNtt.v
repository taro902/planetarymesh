From Coq Require Import ZArith Lia.

Open Scope Z_scope.

Definition B16 : Z := 65536.
Definition B30 : Z := 1073741824.
Definition B31 : Z := 2147483648.
Definition B32 : Z := 4294967296.
Definition B48 : Z := 281474976710656.
Definition B61 : Z := 2305843009213693952.
Definition B64 : Z := 18446744073709551616.
Definition P61 : Z := 2305843009213693951.

Definition limb_val (lo hi : Z) : Z := lo + hi * B31.

Definition canonical_limb (lo hi : Z) : Prop :=
  0 <= lo < B31 /\ 0 <= hi < B30 /\ limb_val lo hi < P61.

Lemma p61_pos : P61 > 0.
Proof.
  unfold P61. lia.
Qed.

Lemma b61_eq_p61_plus_1 : B61 = P61 + 1.
Proof.
  unfold B61, P61. lia.
Qed.

Lemma b64_eq_8_p61_plus_8 : B64 = 8 * P61 + 8.
Proof.
  unfold B64, P61. lia.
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

Lemma mersenne_fold_b61 : forall lo hi : Z,
  (lo + hi * B61) mod P61 = (lo + hi) mod P61.
Proof.
  intros lo hi.
  replace (lo + hi * B61) with ((lo + hi) + hi * P61).
  - rewrite Z_mod_plus_full. reflexivity.
  - unfold B61, P61. lia.
Qed.

Lemma mersenne_fold_b64 : forall lo hi : Z,
  (lo + hi * B64) mod P61 = (lo + 8 * hi) mod P61.
Proof.
  intros lo hi.
  replace (lo + hi * B64) with ((lo + 8 * hi) + (8 * hi) * P61).
  - rewrite Z_mod_plus_full. reflexivity.
  - unfold B64, P61. lia.
Qed.

Theorem limb_canonical_bounds : forall lo hi : Z,
  canonical_limb lo hi -> 0 <= limb_val lo hi < P61.
Proof.
  intros lo hi [Hlo [Hhi Hlt]].
  unfold limb_val, B31 in *.
  lia.
Qed.

Theorem limb_unique_encoding : forall lo1 hi1 lo2 hi2 : Z,
  0 <= lo1 < B31 ->
  0 <= lo2 < B31 ->
  limb_val lo1 hi1 = limb_val lo2 hi2 ->
  lo1 = lo2 /\ hi1 = hi2.
Proof.
  intros lo1 hi1 lo2 hi2 H1 H2 Heq.
  unfold limb_val, B31 in *.
  lia.
Qed.

Theorem limb_from_z_roundtrip : forall x : Z,
  0 <= x < P61 ->
  let lo := x mod B31 in
  let hi := x / B31 in
  canonical_limb lo hi /\ limb_val lo hi = x.
Proof.
  intros x Hx lo hi.
  assert (Hpos : B31 > 0) by (unfold B31; lia).
  assert (Hdiv : x = B31 * (x / B31) + x mod B31) by (apply Z_div_mod_eq_full).
  assert (Hmod : 0 <= x mod B31 < B31) by (apply Z_mod_lt; lia).
  assert (Hhi_lo : 0 <= x / B31).
  { apply Z_div_pos; lia. }
  assert (Hhi_ub : x / B31 < B30).
  { unfold B30, B31, P61 in *. lia. }
  unfold lo, hi, canonical_limb, limb_val in *.
  repeat split; lia.
Qed.

Theorem quad16_limb_equivalence : forall lo hi : Z,
  0 <= lo < B31 ->
  0 <= hi < B30 ->
  let l0 := lo mod B16 in
  let lo_hi := lo / B16 in
  let hi_bit := hi mod 2 in
  let l1 := lo_hi + hi_bit * 32768 in
  let hi_shr1 := hi / 2 in
  let l2 := hi_shr1 mod B16 in
  let l3 := hi_shr1 / B16 in
  0 <= l0 < B16 /\
  0 <= l1 < B16 /\
  0 <= l2 < B16 /\
  0 <= l3 < 8192 /\
  l0 + l1 * B16 + l2 * B32 + l3 * B48 = limb_val lo hi.
Proof.
  intros lo hi Hlo Hhi l0 lo_hi hi_bit l1 hi_shr1 l2 l3.
  assert (H16pos : B16 > 0) by (unfold B16; lia).
  assert (Hlo_eq : lo = B16 * (lo / B16) + lo mod B16) by (apply Z_div_mod_eq_full).
  assert (Hlo_mod : 0 <= lo mod B16 < B16) by (apply Z_mod_lt; lia).
  assert (Hhi_eq : hi = 2 * (hi / 2) + hi mod 2) by (apply Z_div_mod_eq_full).
  assert (Hhi_mod : 0 <= hi mod 2 < 2) by (apply Z_mod_lt; lia).
  assert (Hs_eq : hi / 2 = B16 * ((hi / 2) / B16) + (hi / 2) mod B16) by (apply Z_div_mod_eq_full).
  assert (Hs_mod : 0 <= (hi / 2) mod B16 < B16) by (apply Z_mod_lt; lia).
  subst l0 lo_hi hi_bit l1 hi_shr1 l2 l3.
  unfold limb_val, B16, B30, B31, B32, B48 in *.
  repeat split; lia.
Qed.

Theorem limb_add_fold_correct : forall a_lo a_hi b_lo b_hi : Z,
  canonical_limb a_lo a_hi ->
  canonical_limb b_lo b_hi ->
  let s_lo := a_lo + b_lo in
  let carry := s_lo / B31 in
  let r_lo := s_lo mod B31 in
  let s_hi := a_hi + b_hi + carry in
  let fold := s_hi / B30 in
  let r_hi := s_hi mod B30 in
  (r_lo + fold + r_hi * B31) mod P61 = (limb_val a_lo a_hi + limb_val b_lo b_hi) mod P61.
Proof.
  intros a_lo a_hi b_lo b_hi Ha Hb s_lo carry r_lo s_hi fold r_hi.
  assert (H31 : B31 > 0) by (unfold B31; lia).
  assert (H30 : B30 > 0) by (unfold B30; lia).
  assert (Hlo_eq : s_lo = B31 * carry + r_lo) by (unfold carry, r_lo; apply Z_div_mod_eq_full).
  assert (Hhi_eq : s_hi = B30 * fold + r_hi) by (unfold fold, r_hi; apply Z_div_mod_eq_full).
  assert (Htot : limb_val a_lo a_hi + limb_val b_lo b_hi = (r_lo + r_hi * B31) + fold * B61).
  { unfold limb_val, s_lo, s_hi, B30, B31, B61 in *. lia. }
  rewrite Htot.
  rewrite mersenne_fold_b61.
  f_equal.
  lia.
Qed.

Theorem quad16_mul_fold_correct : forall a0 a1 a2 a3 b0 b1 b2 b3 : Z,
  let a := a0 + a1 * B16 + a2 * B32 + a3 * B48 in
  let b := b0 + b1 * B16 + b2 * B32 + b3 * B48 in
  let c0 := a0 * b0 in
  let c1 := a0 * b1 + a1 * b0 in
  let c2 := a0 * b2 + a1 * b1 + a2 * b0 in
  let c3 := a0 * b3 + a1 * b2 + a2 * b1 + a3 * b0 in
  let c4 := a1 * b3 + a2 * b2 + a3 * b1 in
  let c5 := a2 * b3 + a3 * b2 in
  let c6 := a3 * b3 in
  let lo_sum := c0 + c1 * B16 + c2 * B32 + c3 * B48 in
  let hi_sum := c4 + c5 * B16 + c6 * B32 in
  (a * b) mod P61 = (lo_sum + 8 * hi_sum) mod P61.
Proof.
  intros a0 a1 a2 a3 b0 b1 b2 b3 a b c0 c1 c2 c3 c4 c5 c6 lo_sum hi_sum.
  assert (Hexp : a * b = lo_sum + hi_sum * B64).
  { subst a b lo_sum hi_sum c0 c1 c2 c3 c4 c5 c6. unfold B16, B32, B48, B64. ring. }
  rewrite Hexp.
  apply mersenne_fold_b64.
Qed.

Theorem ntt_butterfly_energy_identity : forall u v w : Z,
  let t := w * v in
  let out_u := u + t in
  let out_v := u - t in
  (out_u + out_v) mod P61 = (2 * u) mod P61 /\
  (out_u - out_v) mod P61 = (2 * w * v) mod P61.
Proof.
  intros u v w t out_u out_v.
  unfold out_u, out_v, t.
  split; f_equal; ring.
Qed.
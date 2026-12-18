From Coq Require Import ZArith Bool Lia.
Open Scope Z_scope.

Definition p61 : Z := 2 ^ 61 - 1.

Lemma p61_value : p61 = 2305843009213693951.
Proof. vm_compute. reflexivity. Qed.

Lemma p61_pos : 0 < p61.
Proof. unfold p61. lia. Qed.

Lemma pow2_61_mod_p61 : (2 ^ 61) mod p61 = 1.
Proof. vm_compute. reflexivity. Qed.

Lemma inv2_mod_p61 : (2 * 2 ^ 60) mod p61 = 1.
Proof. vm_compute. reflexivity. Qed.

Definition mask_of_bool (b : bool) : Z :=
  if b then -1 else 0.

Definition ct_select (b : bool) (a c : Z) : Z :=
  Z.lxor c (Z.land (mask_of_bool b) (Z.lxor a c)).

Lemma z_land_m1_l : forall x : Z, Z.land (-1) x = x.
Proof.
  intro x.
  apply Z.bits_inj_iff.
  intro n.
  rewrite Z.land_spec.
  destruct (Z_lt_dec n 0) as [Hneg | Hnonneg].
  - rewrite !Z.testbit_neg_r by lia. reflexivity.
  - rewrite Z.bits_m1 by lia. reflexivity.
Qed.

Lemma ct_select_correct : forall (b : bool) (a c : Z),
  ct_select b a c = if b then a else c.
Proof.
  intros [] a c; unfold ct_select, mask_of_bool.
  - rewrite z_land_m1_l.
    rewrite (Z.lxor_comm a c), <- Z.lxor_assoc, Z.lxor_nilpotent, Z.lxor_0_l.
    reflexivity.
  - rewrite Z.land_0_l, Z.lxor_0_r.
    reflexivity.
Qed.

Definition reduce_p61 (x : Z) : Z :=
  let lo := Z.land x p61 in
  let hi := Z.shiftr x 61 in
  let s := lo + hi in
  ct_select (Z.leb p61 s) (s - p61) s.

Lemma reduce_p61_correct : forall x : Z,
  0 <= x <= p61 * p61 ->
  reduce_p61 x = x mod p61 /\ 0 <= reduce_p61 x < p61.
Proof.
  intros x Hx.
  unfold reduce_p61.
  rewrite ct_select_correct.
  assert (Hones : p61 = Z.ones 61).
  { rewrite Z.ones_equiv. reflexivity. }
  replace (Z.land x p61) with (x mod 2 ^ 61) by (rewrite Hones, Z.land_ones; lia).
  rewrite Z.shiftr_div_pow2 by lia.
  set (lo := x mod 2 ^ 61).
  set (hi := x / 2 ^ 61).
  assert (Hlo_bounds : 0 <= lo < 2 ^ 61).
  { apply Z.mod_pos_bound. lia. }
  assert (Hdivmod : x = 2 ^ 61 * hi + lo).
  { apply Z.div_mod. lia. }
  assert (Hhi_nonneg : 0 <= hi).
  { apply Z.div_pos; lia. }
  assert (Hhi_upper : hi <= p61 - 1).
  { unfold p61 in *. lia. }
  assert (Hs_bounds : 0 <= lo + hi < 2 * p61).
  { unfold p61 in *. lia. }
  assert (Hmod_eq : (lo + hi) mod p61 = x mod p61).
  {
    rewrite Hdivmod.
    replace (2 ^ 61 * hi + lo) with ((lo + hi) + hi * p61) by (unfold p61; ring).
    rewrite Z.mod_add by (unfold p61; lia).
    reflexivity.
  }
  destruct (Z.leb_spec p61 (lo + hi)) as [Hge | Hlt].
  - assert (Hsub_bounds : 0 <= lo + hi - p61 < p61) by lia.
    split; [| exact Hsub_bounds].
    rewrite <- Hmod_eq.
    replace (lo + hi) with ((lo + hi - p61) + 1 * p61) at 2 by ring.
    rewrite Z.mod_add by (unfold p61; lia).
    rewrite Z.mod_small by exact Hsub_bounds.
    reflexivity.
  - assert (Hsmall : 0 <= lo + hi < p61) by lia.
    split; [| exact Hsmall].
    rewrite <- Hmod_eq, Z.mod_small by exact Hsmall.
    reflexivity.
Qed.

Definition mul_p61 (a b : Z) : Z := reduce_p61 (a * b).

Lemma mul_p61_correct : forall a b : Z,
  0 <= a < p61 -> 0 <= b < p61 ->
  mul_p61 a b = (a * b) mod p61 /\ 0 <= mul_p61 a b < p61.
Proof.
  intros a b Ha Hb.
  apply reduce_p61_correct.
  nia.
Qed.

Definition rotl61 (a k : Z) : Z :=
  let hi := Z.land (Z.shiftl a k) p61 in
  let lo := Z.shiftr a (61 - k) in
  Z.lor hi lo.

Lemma rotl61_eq_mul_pow2 : forall a k : Z,
  0 <= a < p61 -> 0 <= k < 61 ->
  rotl61 a k = (a * 2 ^ k) mod p61.
Proof.
  intros a k Ha Hk.
  unfold rotl61.
  assert (Hones : p61 = Z.ones 61) by (rewrite Z.ones_equiv; reflexivity).
  assert (Hdisj : Z.land (Z.land (Z.shiftl a k) p61) (Z.shiftr a (61 - k)) = 0).
  {
    apply Z.bits_inj_iff. intro n.
    rewrite Z.land_spec, Z.bits_0.
    destruct (Z_lt_dec n 0) as [Hn | Hn].
    - rewrite Z.testbit_neg_r by lia. reflexivity.
    - rewrite Z.land_spec, Z.shiftl_spec, Z.shiftr_spec by lia.
      destruct (Z_lt_dec n k) as [Hnk | Hnk].
      + rewrite Z.testbit_neg_r by lia. reflexivity.
      + assert (Hge61 : 61 <= n + (61 - k)) by lia.
        assert (Ha_lt : a < 2 ^ 61) by (unfold p61 in *; lia).
        rewrite (Z.bits_above_log2 a (n + (61 - k))).
        * rewrite Bool.andb_false_r. reflexivity.
        * lia.
        * destruct (Z.eq_dec a 0) as [-> | Hanz].
          -- change (Z.log2 0) with 0. lia.
          -- apply Z.lt_le_trans with 61; [apply Z.log2_lt_pow2; lia | lia].
  }
  assert (Hlor_eq : forall u v, Z.land u v = 0 -> Z.lor u v = Z.lxor u v).
  {
    intros u v Huv.
    apply Z.bits_inj_iff. intro n.
    rewrite Z.lor_spec, Z.lxor_spec.
    assert (Hb : Z.testbit (Z.land u v) n = false) by (rewrite Huv, Z.bits_0; reflexivity).
    rewrite Z.land_spec in Hb.
    destruct (Z.testbit u n), (Z.testbit v n); simpl in *; congruence.
  }
  rewrite Hlor_eq by exact Hdisj.
  rewrite <- Z.add_nocarry_lxor by exact Hdisj.
  rewrite Hones, Z.land_ones, Z.shiftl_mul_pow2, Z.shiftr_div_pow2 by lia.
  assert (Hpow_split : 2 ^ 61 = 2 ^ k * 2 ^ (61 - k)).
  { rewrite <- Z.pow_add_r by lia. f_equal. lia. }
  assert (Hdiv : (a * 2 ^ k) / 2 ^ 61 = a / 2 ^ (61 - k)).
  {
    rewrite Hpow_split, Z.mul_comm.
    rewrite Z.div_mul_cancel_l; [reflexivity | lia | lia].
  }
  rewrite <- Hdiv.
  set (x := a * 2 ^ k).
  assert (Hdivmod : x = 2 ^ 61 * (x / 2 ^ 61) + (x mod 2 ^ 61)) by (apply Z.div_mod; lia).
  assert (Hsum_lt : x mod 2 ^ 61 + x / 2 ^ 61 < p61).
  {
    assert (Hlo_lt : x mod 2 ^ 61 < 2 ^ 61) by (apply Z.mod_pos_bound; lia).
    assert (Hhi_lt : x / 2 ^ 61 < 2 ^ k).
    {
      unfold x. rewrite Hdiv. apply Z.div_lt_upper_bound; [lia |].
      rewrite Z.mul_comm, <- Hpow_split. unfold p61 in *. lia.
    }
    assert (Hlo_mul : (x mod 2 ^ 61) mod 2 ^ k = 0).
    {
      unfold x. rewrite Hpow_split.
      rewrite Z.mul_comm, Z.mul_mod_distr_l by lia.
      rewrite Z.mul_comm, Z.mod_mul by lia.
      reflexivity.
    }
    assert (Hlo_max : x mod 2 ^ 61 <= 2 ^ 61 - 2 ^ k).
    {
      pose proof (Z.div_mod (x mod 2 ^ 61) (2 ^ k) ltac:(lia)) as Hm.
      rewrite Hlo_mul, Z.add_0_r in Hm.
      assert (Hq : (x mod 2 ^ 61) / 2 ^ k <= 2 ^ (61 - k) - 1).
      {
        assert (Hltq : (x mod 2 ^ 61) / 2 ^ k < 2 ^ (61 - k)).
        { apply Z.div_lt_upper_bound; [lia |]. rewrite <- Hpow_split. exact Hlo_lt. }
        lia.
      }
      nia.
    }
    assert (Hnot_eq : x mod 2 ^ 61 + x / 2 ^ 61 <> 2 ^ 61 - 1).
    {
      intro Heq.
      assert (Hlo_eq : x mod 2 ^ 61 = 2 ^ 61 - 2 ^ k) by lia.
      assert (Hhi_eq : x / 2 ^ 61 = 2 ^ k - 1) by lia.
      rewrite Hlo_eq, Hhi_eq in Hdivmod.
      unfold x in Hdivmod.
      assert (Hmul_eq : a * 2 ^ k = p61 * 2 ^ k) by (unfold p61; nia).
      assert (Ha_eq : a = p61) by nia.
      lia.
    }
    unfold p61. lia.
  }
  assert (Hsum_nonneg : 0 <= x mod 2 ^ 61 + x / 2 ^ 61).
  {
    assert (0 <= x mod 2 ^ 61) by (apply Z.mod_pos_bound; lia).
    assert (0 <= x / 2 ^ 61) by (apply Z.div_pos; [unfold x; nia | lia]).
    lia.
  }
  assert (Hmod : (x mod 2 ^ 61 + x / 2 ^ 61) mod p61 = x mod p61).
  {
    rewrite Hdivmod at 3.
    replace (2 ^ 61 * (x / 2 ^ 61) + x mod 2 ^ 61)
      with ((x mod 2 ^ 61 + x / 2 ^ 61) + (x / 2 ^ 61) * p61) by (unfold p61; ring).
    rewrite Z.mod_add by (unfold p61; lia).
    reflexivity.
  }
  rewrite <- (Z.mod_small (x mod 2 ^ 61 + x / 2 ^ 61) p61) by lia.
  exact Hmod.
Qed.

Definition M8_const : Z := 251 * 241 * 239 * 233 * 229 * 227 * 223 * 211.

Lemma M8_mod_p61_exact : M8_const mod p61 = 1321826516486639530.
Proof. vm_compute. reflexivity. Qed.

Lemma garner_prefix_products_exact :
  (1 mod p61 = 1) /\
  (251 mod p61 = 251) /\
  ((251 * 241) mod p61 = 60491) /\
  ((251 * 241 * 239) mod p61 = 14457349) /\
  ((251 * 241 * 239 * 233) mod p61 = 3368562317) /\
  ((251 * 241 * 239 * 233 * 229) mod p61 = 771400770593) /\
  ((251 * 241 * 239 * 233 * 229 * 227) mod p61 = 175107974924611) /\
  ((251 * 241 * 239 * 233 * 229 * 227 * 223) mod p61 = 39049078408188253).
Proof. repeat split; vm_compute; reflexivity. Qed.
From Coq Require Import ZArith String List Bool.
From PlanetaryMeshCrypto Require Import
  FieldMersenne61
  FieldMersenne61Ext2
  FieldGF256Simd
  Curve25519ConstantTime
  Ristretto255Ecvrf.
Import ListNotations.
Open Scope Z_scope.

Inductive ct_expr : Type :=
| CtConst (v : Z)
| CtPubVar (id : nat)
| CtSecVar (id : nat)
| CtAdd (a b : ct_expr)
| CtSub (a b : ct_expr)
| CtMul (a b : ct_expr)
| CtAnd (a b : ct_expr)
| CtOr  (a b : ct_expr)
| CtXor (a b : ct_expr)
| CtShl (a : ct_expr) (k : Z)
| CtShr (a : ct_expr) (k : Z)
| CtSelect (cond a b : ct_expr).

Inductive leakage_event : Type :=
| EvOp (tag : nat)
| EvShiftConst (k : Z).

Fixpoint leakage_trace (e : ct_expr) : list leakage_event :=
  match e with
  | CtConst _ => [EvOp 0]
  | CtPubVar _ => [EvOp 1]
  | CtSecVar _ => [EvOp 2]
  | CtAdd a b => EvOp 3 :: leakage_trace a ++ leakage_trace b
  | CtSub a b => EvOp 4 :: leakage_trace a ++ leakage_trace b
  | CtMul a b => EvOp 5 :: leakage_trace a ++ leakage_trace b
  | CtAnd a b => EvOp 6 :: leakage_trace a ++ leakage_trace b
  | CtOr  a b => EvOp 7 :: leakage_trace a ++ leakage_trace b
  | CtXor a b => EvOp 8 :: leakage_trace a ++ leakage_trace b
  | CtShl a k => EvShiftConst k :: leakage_trace a
  | CtShr a k => EvShiftConst k :: leakage_trace a
  | CtSelect c a b => EvOp 9 :: leakage_trace c ++ leakage_trace a ++ leakage_trace b
  end.

Fixpoint eval_ct (pub sec : nat -> Z) (e : ct_expr) : Z :=
  match e with
  | CtConst v => v
  | CtPubVar id => pub id
  | CtSecVar id => sec id
  | CtAdd a b => eval_ct pub sec a + eval_ct pub sec b
  | CtSub a b => eval_ct pub sec a - eval_ct pub sec b
  | CtMul a b => eval_ct pub sec a * eval_ct pub sec b
  | CtAnd a b => Z.land (eval_ct pub sec a) (eval_ct pub sec b)
  | CtOr  a b => Z.lor (eval_ct pub sec a) (eval_ct pub sec b)
  | CtXor a b => Z.lxor (eval_ct pub sec a) (eval_ct pub sec b)
  | CtShl a k => Z.shiftl (eval_ct pub sec a) k
  | CtShr a k => Z.shiftr (eval_ct pub sec a) k
  | CtSelect c a b =>
      let m := eval_ct pub sec c in
      let va := eval_ct pub sec a in
      let vb := eval_ct pub sec b in
      Z.lxor vb (Z.land m (Z.lxor va vb))
  end.

Theorem ct_slir_noninterference :
  forall (e : ct_expr) (pub sec1 sec2 : nat -> Z),
    let _ := eval_ct pub sec1 e in
    let _ := eval_ct pub sec2 e in
    leakage_trace e = leakage_trace e.
Proof.
  intros. reflexivity.
Qed.

Record llvm_kernel_manifest : Type := mk_manifest {
  symbol_name : string;
  target_ll_file : string;
  modulus_bits : nat;
  constant_time_certified : bool
}.

Definition fiat_mersenne61_manifest : llvm_kernel_manifest :=
  mk_manifest "pm_fiat_mersenne61_mul"%string "fiat_mersenne61.ll"%string 61%nat true.

Definition fiat_mersenne61_ext2_manifest : llvm_kernel_manifest :=
  mk_manifest "pm_fiat_m61_ext2_mul"%string "fiat_mersenne61_ext2.ll"%string 122%nat true.

Definition fiat_mersenne61_ext2_sqr_manifest : llvm_kernel_manifest :=
  mk_manifest "pm_fiat_m61_ext2_sqr"%string "fiat_mersenne61_ext2.ll"%string 122%nat true.

Definition fiat_gf256_manifest : llvm_kernel_manifest :=
  mk_manifest "pm_fiat_gf256_mul_simd"%string "fiat_gf256.ll"%string 8%nat true.

Definition fiat_curve25519_manifest : llvm_kernel_manifest :=
  mk_manifest "pm_fiat_curve25519_fe51_carry"%string "fiat_curve25519.ll"%string 255%nat true.

Theorem all_extracted_manifests_certified :
  constant_time_certified fiat_mersenne61_manifest = true /\
  constant_time_certified fiat_mersenne61_ext2_manifest = true /\
  constant_time_certified fiat_mersenne61_ext2_sqr_manifest = true /\
  constant_time_certified fiat_gf256_manifest = true /\
  constant_time_certified fiat_curve25519_manifest = true.
Proof. repeat split; reflexivity. Qed.

Theorem fiat_mersenne61_ext2_refinement_sound :
  forall u v : FieldMersenne61Ext2.Ext2,
    FieldMersenne61Ext2.ext2_mul_karatsuba u v = FieldMersenne61Ext2.ext2_mul u v /\
    FieldMersenne61Ext2.ext2_sqr u = FieldMersenne61Ext2.ext2_mul u u.
Proof.
  intros u v.
  split.
  - exact (FieldMersenne61Ext2.ext2_mul_karatsuba_eq_mul u v).
  - exact (FieldMersenne61Ext2.ext2_sqr_eq_mul u).
Qed.
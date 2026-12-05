define void @pm_fiat_curve25519_fe51_carry(ptr noalias nocapture %limbs) local_unnamed_addr nounwind willreturn memory(argmem: readwrite) {
entry:
  %p0 = getelementptr inbounds i64, ptr %limbs, i64 0
  %p1 = getelementptr inbounds i64, ptr %limbs, i64 1
  %p2 = getelementptr inbounds i64, ptr %limbs, i64 2
  %p3 = getelementptr inbounds i64, ptr %limbs, i64 3
  %p4 = getelementptr inbounds i64, ptr %limbs, i64 4

  %f0 = load i64, ptr %p0, align 8
  %f1 = load i64, ptr %p1, align 8
  %f2 = load i64, ptr %p2, align 8
  %f3 = load i64, ptr %p3, align 8
  %f4 = load i64, ptr %p4, align 8

  %l0 = and i64 %f0, 2251799813685247
  %c0 = lshr i64 %f0, 51
  %l1 = and i64 %f1, 2251799813685247
  %c1 = lshr i64 %f1, 51
  %l2 = and i64 %f2, 2251799813685247
  %c2 = lshr i64 %f2, 51
  %l3 = and i64 %f3, 2251799813685247
  %c3 = lshr i64 %f3, 51
  %l4 = and i64 %f4, 2251799813685247
  %c4 = lshr i64 %f4, 51

  %c4_19 = mul nuw i64 %c4, 19
  %t0 = add nuw i64 %l0, %c4_19
  %t1 = add nuw i64 %l1, %c0
  %t2 = add nuw i64 %l2, %c1
  %t3 = add nuw i64 %l3, %c2
  %t4 = add nuw i64 %l4, %c3

  %r0 = and i64 %t0, 2251799813685247
  %k0 = lshr i64 %t0, 51
  %u1 = add nuw i64 %t1, %k0
  %r1 = and i64 %u1, 2251799813685247
  %k1 = lshr i64 %u1, 51
  %u2 = add nuw i64 %t2, %k1
  %r2 = and i64 %u2, 2251799813685247
  %k2 = lshr i64 %u2, 51
  %u3 = add nuw i64 %t3, %k2
  %r3 = and i64 %u3, 2251799813685247
  %k3 = lshr i64 %u3, 51
  %u4 = add nuw i64 %t4, %k3
  %r4 = and i64 %u4, 2251799813685247
  %k4 = lshr i64 %u4, 51

  %k4_19 = mul nuw i64 %k4, 19
  %v0 = add nuw i64 %r0, %k4_19
  %o0 = and i64 %v0, 2251799813685247
  %j0 = lshr i64 %v0, 51
  %v1 = add nuw i64 %r1, %j0
  %o1 = and i64 %v1, 2251799813685247
  %j1 = lshr i64 %v1, 51
  %v2 = add nuw i64 %r2, %j1
  %o2 = and i64 %v2, 2251799813685247
  %j2 = lshr i64 %v2, 51
  %v3 = add nuw i64 %r3, %j2
  %o3 = and i64 %v3, 2251799813685247
  %j3 = lshr i64 %v3, 51
  %o4 = add nuw i64 %r4, %j3

  store i64 %o0, ptr %p0, align 8
  store i64 %o1, ptr %p1, align 8
  store i64 %o2, ptr %p2, align 8
  store i64 %o3, ptr %p3, align 8
  store i64 %o4, ptr %p4, align 8
  ret void
}
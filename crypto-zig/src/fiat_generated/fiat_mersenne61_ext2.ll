define internal fastcc i64 @m61_red_u128(i128 %x) nounwind {
entry:
  %lo1 = and i128 %x, 2305843009213693951
  %hi1 = lshr i128 %x, 61
  %s1 = add i128 %lo1, %hi1
  %lo2 = and i128 %s1, 2305843009213693951
  %hi2 = lshr i128 %s1, 61
  %s2 = add i128 %lo2, %hi2
  %s2_64 = trunc i128 %s2 to i64
  %p1 = add i64 %s2_64, 1
  %carry = lshr i64 %p1, 61
  %s3 = add i64 %s2_64, %carry
  %res = and i64 %s3, 2305843009213693951
  ret i64 %res
}

define internal fastcc i64 @m61_red_u64(i64 %x) nounwind {
entry:
  %lo = and i64 %x, 2305843009213693951
  %hi = lshr i64 %x, 61
  %s1 = add i64 %lo, %hi
  %p1 = add i64 %s1, 1
  %carry = lshr i64 %p1, 61
  %s2 = add i64 %s1, %carry
  %res = and i64 %s2, 2305843009213693951
  ret i64 %res
}

define internal fastcc i64 @m61_add_ct(i64 %x, i64 %y) nounwind {
entry:
  %s = add i64 %x, %y
  %res = call fastcc i64 @m61_red_u64(i64 %s)
  ret i64 %res
}

define internal fastcc i64 @m61_sub_ct(i64 %x, i64 %y) nounwind {
entry:
  %xp = add i64 %x, 2305843009213693951
  %s = sub i64 %xp, %y
  %res = call fastcc i64 @m61_red_u64(i64 %s)
  ret i64 %res
}

define internal fastcc i64 @m61_mul_ct(i64 %x, i64 %y) nounwind {
entry:
  %x128 = zext i64 %x to i128
  %y128 = zext i64 %y to i128
  %prod = mul i128 %x128, %y128
  %res = call fastcc i64 @m61_red_u128(i128 %prod)
  ret i64 %res
}

define void @pm_fiat_m61_ext2_mul(ptr nocapture writeonly %out_c0, ptr nocapture writeonly %out_c1, i64 %a0_in, i64 %a1_in, i64 %b0_in, i64 %b1_in) local_unnamed_addr nounwind {
entry:
  %a0 = call fastcc i64 @m61_red_u64(i64 %a0_in)
  %a1 = call fastcc i64 @m61_red_u64(i64 %a1_in)
  %b0 = call fastcc i64 @m61_red_u64(i64 %b0_in)
  %b1 = call fastcc i64 @m61_red_u64(i64 %b1_in)
  %t0 = call fastcc i64 @m61_mul_ct(i64 %a0, i64 %b0)
  %t1 = call fastcc i64 @m61_mul_ct(i64 %a1, i64 %b1)
  %sa = call fastcc i64 @m61_add_ct(i64 %a0, i64 %a1)
  %sb = call fastcc i64 @m61_add_ct(i64 %b0, i64 %b1)
  %t2 = call fastcc i64 @m61_mul_ct(i64 %sa, i64 %sb)
  %c0 = call fastcc i64 @m61_sub_ct(i64 %t0, i64 %t1)
  %t01 = call fastcc i64 @m61_add_ct(i64 %t0, i64 %t1)
  %c1 = call fastcc i64 @m61_sub_ct(i64 %t2, i64 %t01)
  store i64 %c0, ptr %out_c0, align 8
  store i64 %c1, ptr %out_c1, align 8
  ret void
}

define void @pm_fiat_m61_ext2_sqr(ptr nocapture writeonly %out_c0, ptr nocapture writeonly %out_c1, i64 %a0_in, i64 %a1_in) local_unnamed_addr nounwind {
entry:
  %a0 = call fastcc i64 @m61_red_u64(i64 %a0_in)
  %a1 = call fastcc i64 @m61_red_u64(i64 %a1_in)
  %sa = call fastcc i64 @m61_add_ct(i64 %a0, i64 %a1)
  %da = call fastcc i64 @m61_sub_ct(i64 %a0, i64 %a1)
  %c0 = call fastcc i64 @m61_mul_ct(i64 %sa, i64 %da)
  %p01 = call fastcc i64 @m61_mul_ct(i64 %a0, i64 %a1)
  %c1 = call fastcc i64 @m61_add_ct(i64 %p01, i64 %p01)
  store i64 %c0, ptr %out_c0, align 8
  store i64 %c1, ptr %out_c1, align 8
  ret void
}

define i64 @pm_fiat_mersenne61_mul(i64 %a, i64 %b) local_unnamed_addr nounwind willreturn memory(none) {
entry:
  %a_lo = and i64 %a, 2305843009213693951
  %a_hi = lshr i64 %a, 61
  %a1 = add nuw i64 %a_lo, %a_hi
  %a1_lo = and i64 %a1, 2305843009213693951
  %a1_hi = lshr i64 %a1, 61
  %a2 = add nuw i64 %a1_lo, %a1_hi

  %b_lo = and i64 %b, 2305843009213693951
  %b_hi = lshr i64 %b, 61
  %b1 = add nuw i64 %b_lo, %b_hi
  %b1_lo = and i64 %b1, 2305843009213693951
  %b1_hi = lshr i64 %b1, 61
  %b2 = add nuw i64 %b1_lo, %b1_hi

  %a_wide = zext i64 %a2 to i128
  %b_wide = zext i64 %b2 to i128
  %prod = mul nuw i128 %a_wide, %b_wide

  %prod_lo_w = and i128 %prod, 2305843009213693951
  %prod_lo = trunc i128 %prod_lo_w to i64
  %prod_hi_w = lshr i128 %prod, 61
  %prod_hi = trunc i128 %prod_hi_w to i64

  %sum = add nuw i64 %prod_lo, %prod_hi
  %sum_lo = and i64 %sum, 2305843009213693951
  %sum_hi = lshr i64 %sum, 61
  %r = add nuw i64 %sum_lo, %sum_hi

  %r_plus_one = add nuw i64 %r, 1
  %carry = lshr i64 %r_plus_one, 61
  %r_canon = add nuw i64 %r, %carry
  %res = and i64 %r_canon, 2305843009213693951
  ret i64 %res
}
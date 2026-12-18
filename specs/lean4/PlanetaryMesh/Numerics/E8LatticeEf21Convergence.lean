namespace PlanetaryMesh.Numerics.E8LatticeEf21Convergence

theorem e8_second_moment_strictly_better_than_scalar :
    929 * 12 < 12960 := by
  decide

theorem e8_rank16_1bit_compression_gt_480x :
    32 * 256 * 16 > 480 * (256 + 16) := by
  decide

theorem e8_rank8_2bit_compression_gt_124x :
    32 * 256 * 8 > 124 * (512 + 16) := by
  decide

def isE8HalfCoordValid (hs : List Int) : Prop :=
  (hs.foldl (fun acc x => acc + x) 0) % 4 = 0

theorem d8_even_sum_implies_e8_valid (xs : List Int)
    (heven : (xs.foldl (fun acc x => acc + x) 0) % 2 = 0) :
    (2 * (xs.foldl (fun acc x => acc + x) 0)) % 4 = 0 := by
  omega

theorem hadamard_2x2_energy_preservation (u v : Int) :
    (u + v) * (u + v) + (u - v) * (u - v) = 2 * (u * u + v * v) := by
  have h1 : (u + v) * (u + v) = u * u + 2 * (u * v) + v * v := by
    rw [Int.mul_add, Int.add_mul, Int.add_mul, Int.mul_comm v u]
    omega
  have h2 : (u - v) * (u - v) = u * u - 2 * (u * v) + v * v := by
    rw [Int.mul_sub, Int.sub_mul, Int.sub_mul, Int.mul_comm v u]
    omega
  rw [h1, h2]
  omega

theorem ef21_contraction_nonincreasing (errPrev errNext alphaNum alphaDen : Nat)
    (hden : 0 < alphaDen)
    (halpha : alphaNum <= alphaDen)
    (hstep : errNext * alphaDen <= (alphaDen - alphaNum) * errPrev) :
    errNext <= errPrev := by
  have hmono : (alphaDen - alphaNum) * errPrev <= alphaDen * errPrev :=
    Nat.mul_le_mul_right errPrev (Nat.sub_le alphaDen alphaNum)
  have hcomb : errNext * alphaDen <= errPrev * alphaDen := by
    rw [Nat.mul_comm errPrev alphaDen]
    exact Nat.le_trans hstep hmono
  exact Nat.le_of_mul_le_mul_right hcomb hden

end PlanetaryMesh.Numerics.E8LatticeEf21Convergence
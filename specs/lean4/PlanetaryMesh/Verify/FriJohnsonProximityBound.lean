namespace PlanetaryMesh.Verify.FriJohnsonProximityBound

def p61 : Nat := 2305843009213693951
def ext2Card : Nat := p61 * p61
def ext2GroupOrder : Nat := ext2Card - 1
def blowupFactor : Nat := 8
def powGrindingBits : Nat := 16
def johnsonQueries : Nat := 56

theorem ext2_multiplicative_group_2_adicity_62 :
    ext2GroupOrder = (2 ^ 62) * (2 ^ 60 - 1) := by
  decide

theorem ext2_has_radix2_subgroup_for_all_k_le_62 (k : Nat) (hk : k <= 62) :
    (2 ^ k) ∣ ext2GroupOrder := by
  have h1 : (2 ^ k) ∣ (2 ^ 62) := Nat.pow_dvd_pow 2 hk
  have h2 : (2 ^ 62) ∣ ext2GroupOrder := by
    rw [ext2_multiplicative_group_2_adicity_62]
    exact Nat.dvd_mul_right (2 ^ 62) (2 ^ 60 - 1)
  exact Nat.dvd_trans h1 h2

theorem fri_johnson_bound_rate_1_8_with_16bit_grinding :
    (2 ^ powGrindingBits) * (blowupFactor ^ (johnsonQueries / 2)) = 2 ^ 100 := by
  decide

theorem fri_johnson_bound_rate_1_16_with_16bit_grinding :
    (2 ^ 16) * (16 ^ 21) = 2 ^ 100 := by
  decide

theorem fri_coset_size_divides_domain (deg : Nat) (h : 4 <= deg) :
    4 ∣ (deg * blowupFactor) := by
  have h8 : 4 ∣ blowupFactor := by decide
  exact Nat.dvd_mul_left_of_dvd h8 deg

theorem fri_4_to_1_fold_reduces_domain (n : Nat) (h : 8 < n) :
    n / 4 < n := by
  omega

end PlanetaryMesh.Verify.FriJohnsonProximityBound
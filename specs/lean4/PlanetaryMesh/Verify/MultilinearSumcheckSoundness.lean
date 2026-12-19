namespace PlanetaryMesh.Verify.MultilinearSumcheckSoundness

def p61 : Nat := 2305843009213693951
def ext2Card : Nat := p61 * p61
def maxWirePayloadBytes : Nat := 1120

def sumcheckProofBytes (numVars : Nat) : Nat :=
  32 * numVars + 32

theorem sumcheck_proof_4096_bytes : sumcheckProofBytes 12 = 416 := by
  decide

theorem sumcheck_proof_65536_bytes : sumcheckProofBytes 16 = 544 := by
  decide

theorem sumcheck_proof_1m_bytes : sumcheckProofBytes 20 = 672 := by
  decide

theorem sumcheck_fits_single_wire_packet (numVars : Nat) (h : numVars <= 34) :
    sumcheckProofBytes numVars <= maxWirePayloadBytes := by
  unfold sumcheckProofBytes maxWirePayloadBytes
  omega

theorem matmul_sumcheck_4096_soundness_lt_2_neg117 :
    (2 * 12) * (2 ^ 117) < ext2Card := by
  decide

theorem matmul_sumcheck_65536_soundness_lt_2_neg116 :
    (2 * 16) * (2 ^ 116) < ext2Card := by
  decide

theorem sumcheck_round_error_bound (d numVars : Nat) (h : d * numVars <= 32) :
    (d * numVars) * (2 ^ 116) < ext2Card := by
  have hbase : 32 * (2 ^ 116) < ext2Card := matmul_sumcheck_65536_soundness_lt_2_neg116
  have hmul : (d * numVars) * (2 ^ 116) <= 32 * (2 ^ 116) := Nat.mul_le_mul_right (2 ^ 116) h
  exact Nat.lt_of_le_of_lt hmul hbase

theorem inv2_mod_p61_exact : (2 * (2 ^ 60)) % p61 = 1 := by
  decide

theorem inv4_mod_p61_exact : (4 * (2 ^ 59)) % p61 = 1 := by
  decide

theorem bisection_16ary_covers_2pow20_in_5_rounds : 16 ^ 5 = 2 ^ 20 := by
  decide

end PlanetaryMesh.Verify.MultilinearSumcheckSoundness
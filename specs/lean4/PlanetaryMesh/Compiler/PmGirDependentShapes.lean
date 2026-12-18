namespace PlanetaryMesh.Compiler

def padUp64 (x : Nat) : Nat := ((x + 63) / 64) * 64

theorem padUp64_ge (x : Nat) : x ≤ padUp64 x := by
  unfold padUp64
  omega

theorem padUp64_divisible (x : Nat) : padUp64 x % 64 = 0 := by
  unfold padUp64
  omega

theorem padUp64_tight (x : Nat) : padUp64 x < x + 64 := by
  unfold padUp64
  omega

structure PaddedTensorDesc (m n : Nat) where
  logicalM : Nat
  logicalN : Nat
  hPadM : m = padUp64 logicalM
  hPadN : n = padUp64 logicalN

structure VerifiedGemmOp (m n k : Nat) where
  lhs : PaddedTensorDesc m k
  rhs : PaddedTensorDesc k n
  out : PaddedTensorDesc m n
  splitK : Nat
  hSplitPos : 0 < splitK
  hSplitSafe : splitK ≤ 8192

theorem inner_loop_bounds_free (logicalDim tileIdx lane : Nat)
    (htile : tileIdx * 64 + 64 ≤ padUp64 logicalDim)
    (hlane : lane < 64) :
    tileIdx * 64 + lane < padUp64 logicalDim := by
  omega

theorem padded_dim_exact_tile_count (logicalDim : Nat) :
    ∃ tiles : Nat, padUp64 logicalDim = tiles * 64 := by
  exact ⟨(logicalDim + 63) / 64, rfl⟩

end PlanetaryMesh.Compiler
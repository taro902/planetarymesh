namespace PlanetaryMesh.Compiler

def swizzleShift (tk : Nat) : Nat :=
  if tk == 16 then 1 else 0

def swizzleMask (tk : Nat) : Nat :=
  Nat.min 8 (tk / 4) - 1

def xorSwizzleV4 (tk r cV4 : Nat) : Nat :=
  cV4 ^^^ ((r >>> swizzleShift tk) &&& swizzleMask tk)

def bankGroupV4 (tk r cV4 : Nat) : Nat :=
  (r * (tk / 4) + xorSwizzleV4 tk r cV4) % 8

theorem xor_swizzle_in_bounds_16 :
    ∀ (r : Fin 8) (c : Fin 4), xorSwizzleV4 16 r.val c.val < 4 := by
  decide

theorem xor_swizzle_in_bounds_32 :
    ∀ (r : Fin 8) (c : Fin 8), xorSwizzleV4 32 r.val c.val < 8 := by
  decide

theorem xor_swizzle_in_bounds_64 :
    ∀ (r : Fin 8) (c : Fin 16), xorSwizzleV4 64 r.val c.val < 16 := by
  decide

theorem xor_swizzle_involution_16 :
    ∀ (r : Fin 8) (c : Fin 4), xorSwizzleV4 16 r.val (xorSwizzleV4 16 r.val c.val) = c.val := by
  decide

theorem xor_swizzle_involution_32 :
    ∀ (r : Fin 8) (c : Fin 8), xorSwizzleV4 32 r.val (xorSwizzleV4 32 r.val c.val) = c.val := by
  decide

theorem xor_swizzle_involution_64 :
    ∀ (r : Fin 8) (c : Fin 16), xorSwizzleV4 64 r.val (xorSwizzleV4 64 r.val c.val) = c.val := by
  decide

theorem xor_swizzle_conflict_free_16 :
    ∀ (c : Fin 4) (r1 r2 : Fin 8), r1 ≠ r2 →
      bankGroupV4 16 r1.val c.val ≠ bankGroupV4 16 r2.val c.val := by
  decide

theorem xor_swizzle_conflict_free_32 :
    ∀ (c : Fin 8) (r1 r2 : Fin 8), r1 ≠ r2 →
      bankGroupV4 32 r1.val c.val ≠ bankGroupV4 32 r2.val c.val := by
  decide

theorem xor_swizzle_conflict_free_64 :
    ∀ (c : Fin 16) (r1 r2 : Fin 8), r1 ≠ r2 →
      bankGroupV4 64 r1.val c.val ≠ bankGroupV4 64 r2.val c.val := by
  decide

end PlanetaryMesh.Compiler
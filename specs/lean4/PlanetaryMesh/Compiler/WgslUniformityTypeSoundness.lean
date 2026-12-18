namespace PlanetaryMesh.Compiler.WgslUniformityTypeSoundness

inductive Uniformity where
  | uniform
  | nonUniform
  deriving DecidableEq

def joinUniformity : Uniformity -> Uniformity -> Uniformity
  | Uniformity.uniform, Uniformity.uniform => Uniformity.uniform
  | _, _ => Uniformity.nonUniform

inductive WgslStmt where
  | localOp
  | barrier
  | branch : Uniformity -> WgslStmt -> WgslStmt -> WgslStmt
  | loop : Uniformity -> WgslStmt -> WgslStmt
  | seq : WgslStmt -> WgslStmt -> WgslStmt

def checkStmt (ctx : Uniformity) : WgslStmt -> Bool
  | WgslStmt.localOp => true
  | WgslStmt.barrier => decide (ctx = Uniformity.uniform)
  | WgslStmt.branch cu t e =>
      let nextCtx := joinUniformity ctx cu
      checkStmt nextCtx t && checkStmt nextCtx e
  | WgslStmt.loop bu b =>
      checkStmt (joinUniformity ctx bu) b
  | WgslStmt.seq s1 s2 =>
      checkStmt ctx s1 && checkStmt ctx s2

def containsBarrier : WgslStmt -> Bool
  | WgslStmt.localOp => false
  | WgslStmt.barrier => true
  | WgslStmt.branch _ t e => containsBarrier t || containsBarrier e
  | WgslStmt.loop _ b => containsBarrier b
  | WgslStmt.seq s1 s2 => containsBarrier s1 || containsBarrier s2

def noNonUniformBarrier (ctx : Uniformity) : WgslStmt -> Prop
  | WgslStmt.localOp => True
  | WgslStmt.barrier => ctx = Uniformity.uniform
  | WgslStmt.branch cu t e =>
      let nextCtx := joinUniformity ctx cu
      noNonUniformBarrier nextCtx t /\ noNonUniformBarrier nextCtx e
  | WgslStmt.loop bu b =>
      noNonUniformBarrier (joinUniformity ctx bu) b
  | WgslStmt.seq s1 s2 =>
      noNonUniformBarrier ctx s1 /\ noNonUniformBarrier ctx s2

theorem checkStmt_sound (ctx : Uniformity) (s : WgslStmt)
    (h : checkStmt ctx s = true) :
    noNonUniformBarrier ctx s := by
  induction s generalizing ctx with
  | localOp =>
      trivial
  | barrier =>
      simp [checkStmt] at h
      exact h
  | branch cu t e iht ihe =>
      simp [checkStmt, Bool.and_eq_true] at h
      exact ⟨iht (joinUniformity ctx cu) h.1, ihe (joinUniformity ctx cu) h.2⟩
  | loop bu b ihb =>
      simp [checkStmt] at h
      exact ihb (joinUniformity ctx bu) h
  | seq s1 s2 ih1 ih2 =>
      simp [checkStmt, Bool.and_eq_true] at h
      exact ⟨ih1 ctx h.1, ih2 ctx h.2⟩

theorem nonUniform_checked_has_no_barrier (s : WgslStmt)
    (h : checkStmt Uniformity.nonUniform s = true) :
    containsBarrier s = false := by
  induction s with
  | localOp => rfl
  | barrier =>
      simp [checkStmt] at h
  | branch cu t e iht ihe =>
      have hjoin : joinUniformity Uniformity.nonUniform cu = Uniformity.nonUniform := by
        cases cu <;> rfl
      simp [checkStmt, hjoin, Bool.and_eq_true] at h
      simp [containsBarrier, iht h.1, ihe h.2]
  | loop bu b ihb =>
      have hjoin : joinUniformity Uniformity.nonUniform bu = Uniformity.nonUniform := by
        cases bu <;> rfl
      simp [checkStmt, hjoin] at h
      simp [containsBarrier, ihb h]
  | seq s1 s2 ih1 ih2 =>
      simp [checkStmt, Bool.and_eq_true] at h
      simp [containsBarrier, ih1 h.1, ih2 h.2]

theorem swizzle_tk16_in_bounds_all :
    ∀ (r : Fin 64) (c : Fin 4),
      Nat.xor c.val (Nat.land (Nat.shiftRight r.val 1) 3) < 4 := by
  decide

theorem swizzle_tk32_in_bounds_all :
    ∀ (r : Fin 64) (c : Fin 8),
      Nat.xor c.val (Nat.land r.val 7) < 8 := by
  decide

theorem swizzle_tk64_in_bounds_all :
    ∀ (r : Fin 64) (c : Fin 16),
      Nat.xor c.val (Nat.land r.val 7) < 16 := by
  decide

end PlanetaryMesh.Compiler.WgslUniformityTypeSoundness
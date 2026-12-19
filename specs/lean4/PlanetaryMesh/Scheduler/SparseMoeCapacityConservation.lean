namespace PlanetaryMesh.Scheduler.SparseMoe

def numExperts : Nat := 64
def topK : Nat := 2
def flopReduction : Nat := numExperts / topK
def q824One : Nat := 16777216
def maxHedgeRatioDen : Nat := 10
def maxWirePayloadBytes : Nat := 1120
def wireHeaderBytes : Nat := 32
def ipv6MinMtuBytes : Nat := 1280

theorem ffn_flop_reduction_32x :
    flopReduction = 32 ∧ topK * flopReduction = numExperts := by
  constructor <;> decide

theorem expert_vram_footprint_dual_and_single :
    (2 * 10000) / numExperts = 312 ∧
    (2 * 100000) / numExperts = 3125 ∧
    (1 * 1000000) / numExperts = 15625 := by
  refine ⟨by decide, by decide, by decide⟩

theorem q824_gating_weight_conservation (w0 : Nat) (h : w0 ≤ q824One) :
    let w1 := q824One - w0
    w0 + w1 = q824One ∧ w1 ≤ q824One := by
  omega

theorem uniform_capacity_feasible (batchSize : Nat) :
    let capPerExpert := (topK * batchSize + numExperts - 1) / numExperts
    numExperts * capPerExpert ≥ topK * batchSize := by
  dsimp only [topK, numExperts]
  omega

def updateFn (f : Nat → Nat) (idx val : Nat) : Nat → Nat :=
  fun i => if i = idx then val else f i

def sumRange (f : Nat → Nat) : Nat → Nat
  | 0 => 0
  | n + 1 => sumRange f n + f n

theorem sumRange_congr (f g : Nat → Nat) (n : Nat) (h : ∀ i, i < n → f i = g i) :
    sumRange f n = sumRange g n := by
  induction n with
  | zero => rfl
  | succ k ih =>
      simp only [sumRange]
      have htail : sumRange f k = sumRange g k :=
        ih (fun i hi => h i (by omega))
      have hlast : f k = g k := h k (by omega)
      omega

theorem sumRange_inc (f : Nat → Nat) (idx n : Nat) (hlt : idx < n) :
    sumRange (updateFn f idx (f idx + 1)) n = sumRange f n + 1 := by
  induction n with
  | zero => omega
  | succ k ih =>
      simp only [sumRange]
      by_cases hEq : k = idx
      · subst hEq
        have htail : sumRange (updateFn f k (f k + 1)) k = sumRange f k := by
          apply sumRange_congr
          intro i hi
          unfold updateFn
          have hne : i ≠ k := by omega
          simp [hne]
        have hhead : updateFn f k (f k + 1) k = f k + 1 := by
          unfold updateFn
          simp
        omega
      · have hlt' : idx < k := by omega
        have htail := ih hlt'
        have hhead : updateFn f idx (f idx + 1) k = f k := by
          unfold updateFn
          simp [hEq]
        omega

theorem sumRange_zero (n : Nat) : sumRange (fun _ => 0) n = 0 := by
  induction n with
  | zero => rfl
  | succ k ih =>
      simp only [sumRange]
      omega

inductive MoeAssignTrace (cap : Nat → Nat) :
    (Nat → Nat) → Nat → Nat → Prop where
  | empty :
      MoeAssignTrace cap (fun _ => 0) 0 0
  | assignBoth (load : Nat → Nat) (tokens dropped e0 e1 : Nat) :
      MoeAssignTrace cap load tokens dropped →
      e0 < numExperts →
      e1 < numExperts →
      e0 ≠ e1 →
      load e0 < cap e0 →
      load e1 < cap e1 →
      MoeAssignTrace cap
        (updateFn (updateFn load e0 (load e0 + 1)) e1 (load e1 + 1))
        (tokens + 1)
        dropped
  | assignOneDropOne (load : Nat → Nat) (tokens dropped e0 : Nat) :
      MoeAssignTrace cap load tokens dropped →
      e0 < numExperts →
      load e0 < cap e0 →
      MoeAssignTrace cap
        (updateFn load e0 (load e0 + 1))
        (tokens + 1)
        (dropped + 1)
  | dropBoth (load : Nat → Nat) (tokens dropped : Nat) :
      MoeAssignTrace cap load tokens dropped →
      MoeAssignTrace cap load (tokens + 1) (dropped + 2)
  | augmentingSwap (load : Nat → Nat) (tokens dropped eFree : Nat) :
      MoeAssignTrace cap load tokens (dropped + 1) →
      eFree < numExperts →
      load eFree < cap eFree →
      MoeAssignTrace cap
        (updateFn load eFree (load eFree + 1))
        tokens
        dropped

theorem moe_capacity_and_slot_conservation
    {cap load : Nat → Nat} {tokens dropped : Nat}
    (h : MoeAssignTrace cap load tokens dropped) :
    (∀ e, e < numExperts → load e ≤ cap e) ∧
    sumRange load numExperts + dropped = topK * tokens := by
  induction h with
  | empty =>
      constructor
      · intro e _
        exact Nat.zero_le (cap e)
      · rw [sumRange_zero]
        rfl
  | assignBoth load tokens dropped e0 e1 _ he0 he1 hne hcap0 hcap1 ih =>
      rcases ih with ⟨hbound, hcons⟩
      let load1 := updateFn load e0 (load e0 + 1)
      have hl1_e1 : load1 e1 = load e1 := by
        dsimp only [load1]; unfold updateFn
        have hne' : e1 ≠ e0 := fun eq => hne eq.symm
        simp [hne']
      have hsum1 : sumRange load1 numExperts = sumRange load numExperts + 1 :=
        sumRange_inc load e0 numExperts he0
      have hsum2 : sumRange (updateFn load1 e1 (load1 e1 + 1)) numExperts =
          sumRange load1 numExperts + 1 :=
        sumRange_inc load1 e1 numExperts he1
      have hEqFn : updateFn load1 e1 (load e1 + 1) = updateFn load1 e1 (load1 e1 + 1) := by
        rw [hl1_e1]
      constructor
      · intro e he
        unfold updateFn
        by_cases h1 : e = e1
        · subst h1
          simp only [↓reduceIte]
          omega
        · by_cases h0 : e = e0
          · subst h0
            simp only [h1, ↓reduceIte]
            omega
          · simp only [h1, h0, ↓reduceIte]
            exact hbound e he
      · rw [hEqFn, hsum2, hsum1]
        dsimp only [topK] at hcons ⊢
        omega
  | assignOneDropOne load tokens dropped e0 _ he0 hcap0 ih =>
      rcases ih with ⟨hbound, hcons⟩
      have hsum1 : sumRange (updateFn load e0 (load e0 + 1)) numExperts =
          sumRange load numExperts + 1 :=
        sumRange_inc load e0 numExperts he0
      constructor
      · intro e he
        unfold updateFn
        by_cases h0 : e = e0
        · subst h0
          simp only [↓reduceIte]
          omega
        · simp only [h0, ↓reduceIte]
          exact hbound e he
      · rw [hsum1]
        dsimp only [topK] at hcons ⊢
        omega
  | dropBoth load tokens dropped _ ih =>
      rcases ih with ⟨hbound, hcons⟩
      constructor
      · exact hbound
      · dsimp only [topK] at hcons ⊢
        omega
  | augmentingSwap load tokens dropped eFree _ heFree hcapFree ih =>
      rcases ih with ⟨hbound, hcons⟩
      have hsum1 : sumRange (updateFn load eFree (load eFree + 1)) numExperts =
          sumRange load numExperts + 1 :=
        sumRange_inc load eFree numExperts heFree
      constructor
      · intro e he
        unfold updateFn
        by_cases h0 : e = eFree
        · subst h0
          simp only [↓reduceIte]
          omega
        · simp only [h0, ↓reduceIte]
          exact hbound e he
      · rw [hsum1]
        omega

theorem vivaldi_height_triangle_inequality
    (dAB dBC dAC hA hB hC : Nat)
    (htri : dAC ≤ dAB + dBC) :
    dAC + hA + hC ≤ (dAB + hA + hB) + (dBC + hB + hC) := by
  omega

theorem hedge_amplification_bounded_10pct (dispatches hedges : Nat)
    (hb : maxHedgeRatioDen * hedges ≤ dispatches) :
    maxHedgeRatioDen * (dispatches + hedges) ≤ (maxHedgeRatioDen + 1) * dispatches := by
  dsimp only [maxHedgeRatioDen] at hb ⊢
  omega

theorem moe_wire_frame_within_ipv6_mtu :
    wireHeaderBytes + maxWirePayloadBytes = 1152 ∧
    wireHeaderBytes + maxWirePayloadBytes < ipv6MinMtuBytes := by
  constructor <;> decide

end PlanetaryMesh.Scheduler.SparseMoe

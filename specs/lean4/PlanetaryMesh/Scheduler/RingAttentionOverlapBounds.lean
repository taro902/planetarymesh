namespace PlanetaryMesh.Scheduler.RingAttentionOverlapBounds

def ringBlockFlops : Nat := 4 * 64 * 4096 * 4096 * 128

def ringKvQ2Bytes : Nat := 2 * 8 * 4096 * 128 / 4

def tCompUs (flopsPerSec : Nat) : Nat :=
  ringBlockFlops * 1000000 / flopsPerSec

def tCommUs (bitsPerSec latUs : Nat) : Nat :=
  latUs + ringKvQ2Bytes * 8 * 1000000 / bitsPerSec

def geomNum (p q : Nat) : Nat -> Nat
  | 0 => 1
  | k + 1 => q ^ (k + 1) + p * geomNum p q k

def treeP : Nat := 1000000 - 28 * 28 * 28

def treeSpeedupX100 : Nat :=
  let q : Nat := 1000000
  let p2 : Nat := treeP * treeP / q
  let p3 : Nat := p2 * treeP / q
  let p4 : Nat := p3 * treeP / q
  let p5 : Nat := p4 * treeP / q
  let e_tree : Nat := q + treeP + p2 + p3 + p4 + p5
  (e_tree * 100 + 625000) / 1250000

theorem ring_context_32_x_4096_eq_128k : 32 * 4096 = 131072 := by
  omega

theorem mobile_5g_100pct_overlap :
    tCommUs 50000000 25000 < tCompUs 500000000000 := by
  unfold tCommUs tCompUs ringBlockFlops ringKvQ2Bytes
  omega

theorem laptop_fiber_100pct_overlap :
    tCommUs 100000000 15000 < tCompUs 1000000000000 := by
  unfold tCommUs tCompUs ringBlockFlops ringKvQ2Bytes
  omega

theorem desktop_fiber_100pct_overlap :
    tCommUs 200000000 15000 < tCompUs 2000000000000 := by
  unfold tCommUs tCompUs ringBlockFlops ringKvQ2Bytes
  omega

theorem all_three_device_classes_overlap :
    And (tCommUs 50000000 25000 < tCompUs 500000000000)
      (And (tCommUs 100000000 15000 < tCompUs 1000000000000)
        (tCommUs 200000000 15000 < tCompUs 2000000000000)) :=
  And.intro mobile_5g_100pct_overlap
    (And.intro laptop_fiber_100pct_overlap desktop_fiber_100pct_overlap)

theorem tree_geom_ge_chain_geom
    {p_chain p_tree q : Nat}
    (h : p_chain <= p_tree)
    (gamma : Nat) :
    geomNum p_chain q gamma <= geomNum p_tree q gamma := by
  induction gamma with
  | zero =>
    exact Nat.le_refl 1
  | succ k ih =>
    unfold geomNum
    let hm := Nat.mul_le_mul h ih
    omega

theorem tree_3branch_accept_ge_chain (alpha q : Nat) (h : alpha <= q) :
    alpha * q * q <= q * q * q - (q - alpha) * (q - alpha) * (q - alpha) := by
  let r := q - alpha
  let hr : r <= q := by omega
  let hrr : r * r <= q * q := Nat.mul_le_mul hr hr
  let hr3 : r * (r * r) <= r * (q * q) := Nat.mul_le_mul_left r hrr
  let h_r3_assoc : r * r * r = r * (r * r) := Nat.mul_assoc r r r
  let h_q3_assoc : q * q * q = q * (q * q) := Nat.mul_assoc q q q
  let h_aq2_assoc : alpha * q * q = alpha * (q * q) := Nat.mul_assoc alpha q q
  let h_split : alpha + r = q := by omega
  let h_dist : alpha * (q * q) + r * (q * q) = q * (q * q) := by
    rw [(Nat.add_mul alpha r (q * q)).symm, h_split]
  rw [h_aq2_assoc, h_q3_assoc]
  change alpha * (q * q) <= q * (q * q) - r * r * r
  rw [h_r3_assoc]
  omega

theorem tree_specdec_454x_at_alpha_072_c_005 : treeSpeedupX100 = 454 := by
  decide

end PlanetaryMesh.Scheduler.RingAttentionOverlapBounds
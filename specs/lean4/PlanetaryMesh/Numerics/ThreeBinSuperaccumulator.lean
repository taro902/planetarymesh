namespace PlanetaryMesh.Numerics

structure Bin3 where
  b0 : Int
  b1 : Int
  b2 : Int
  deriving Repr, DecidableEq

def binZero : Bin3 := { b0 := 0, b1 := 0, b2 := 0 }

def binAdd (x y : Bin3) : Bin3 :=
  { b0 := x.b0 + y.b0, b1 := x.b1 + y.b1, b2 := x.b2 + y.b2 }

theorem binAdd_comm (x y : Bin3) : binAdd x y = binAdd y x := by
  cases x; cases y; simp [binAdd]; omega

theorem binAdd_assoc (x y z : Bin3) :
    binAdd (binAdd x y) z = binAdd x (binAdd y z) := by
  cases x; cases y; cases z; simp [binAdd]; omega

theorem binAdd_zero_left (x : Bin3) : binAdd binZero x = x := by
  cases x; simp [binAdd, binZero]

def foldBin3 (xs : List Bin3) : Bin3 :=
  xs.foldr binAdd binZero

theorem foldBin3_perm_invariant {l1 l2 : List Bin3} (h : List.Perm l1 l2) :
    foldBin3 l1 = foldBin3 l2 := by
  induction h with
  | nil => rfl
  | cons x _ ih =>
      simp only [foldBin3, List.foldr_cons] at ih ⊢
      rw [ih]
  | swap x y l =>
      simp only [foldBin3, List.foldr_cons]
      rw [← binAdd_assoc, binAdd_comm y x, binAdd_assoc]
  | trans _ _ ih1 ih2 =>
      exact Eq.trans ih1 ih2

end PlanetaryMesh.Numerics
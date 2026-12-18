namespace PlanetaryMesh.Compiler

inductive BarrierKind where
  | none
  | workgroupLocal
  | crossWorkgroupSpin
  deriving Repr, DecidableEq

structure PassNode where
  id : Nat
  barrier : BarrierKind
  deriving Repr, DecidableEq

structure PassEdge where
  src : Nat
  dst : Nat
  deriving Repr, DecidableEq

def passBarrierValid (p : PassNode) : Bool :=
  p.barrier != BarrierKind.crossWorkgroupSpin

def edgeTopological (e : PassEdge) : Bool :=
  decide (e.src < e.dst)

structure ValidatedPassDag where
  passes : List PassNode
  edges : List PassEdge
  hNoSpin : ∀ p ∈ passes, passBarrierValid p = true
  hTopo : ∀ e ∈ edges, edgeTopological e = true

theorem no_self_loop_in_validated_dag (dag : ValidatedPassDag) (e : PassEdge)
    (he : e ∈ dag.edges) : e.src ≠ e.dst := by
  have ht := dag.hTopo e he
  unfold edgeTopological at ht
  simp only [decide_eq_true_eq] at ht
  omega

theorem validated_dag_no_two_cycle (dag : ValidatedPassDag) (e1 e2 : PassEdge)
    (h1 : e1 ∈ dag.edges) (h2 : e2 ∈ dag.edges)
    (hc : e1.dst = e2.src) : e2.dst ≠ e1.src := by
  have ht1 := dag.hTopo e1 h1
  have ht2 := dag.hTopo e2 h2
  unfold edgeTopological at ht1 ht2
  simp only [decide_eq_true_eq] at ht1 ht2
  omega

theorem validated_passes_forbid_cross_workgroup_spin (dag : ValidatedPassDag)
    (p : PassNode) (hp : p ∈ dag.passes) :
    p.barrier ≠ BarrierKind.crossWorkgroupSpin := by
  have hv := dag.hNoSpin p hp
  unfold passBarrierValid at hv
  intro heq
  rw [heq] at hv
  simp at hv

def splitKPassCount (k : Nat) : Nat :=
  (k + 8191) / 8192 + 1

theorem split_k_pass_count_positive (k : Nat) : 0 < splitKPassCount k := by
  unfold splitKPassCount
  omega

end PlanetaryMesh.Compiler
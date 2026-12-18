namespace PlanetaryMesh.Compiler.MegakernelFusionEquivalence

def fusedPipelineStages : Nat := 5
def fusedDispatchCount : Nat := 1
def launchReductionBps : Nat := 8000
def megakernelMaxShmemBytes : Nat := 16384
def megakernelWgSize : Nat := 128
def coopTileM : Nat := 16
def coopTileN : Nat := 16
def coopTileK : Nat := 32
def xorSwizzleBanks : Nat := 8

structure DecoderState where
  actQ : Int
  actK : Int
  actV : Int
  kvSlotK : Int
  kvSlotV : Int
  deriving DecidableEq

structure LayerParams where
  invRms : Int
  rmsGamma : Int
  wQTrits : Int
  wKTrits : Int
  wVTrits : Int
  ropeCos : Int
  ropeSin : Int
  attnWeight : Int
  deriving DecidableEq

structure LayerStepOut where
  state : DecoderState
  attnOut : Int
  deriving DecidableEq

def compStage {A B C : Type} (g : B -> C) (f : A -> B) (x : A) : C :=
  g (f x)

def stage1RmsNorm (p : LayerParams) (x : Int) : Int :=
  (x * p.invRms) * p.rmsGamma

def stage2QkvTernaryLut4 (p : LayerParams) (xNorm : Int) : DecoderState :=
  { actQ := p.wQTrits * xNorm
  , actK := p.wKTrits * xNorm
  , actV := p.wVTrits * xNorm
  , kvSlotK := 0
  , kvSlotV := 0
  }

def stage3Rope (p : LayerParams) (st : DecoderState) : DecoderState :=
  { actQ := st.actQ * p.ropeCos - st.actK * p.ropeSin
  , actK := st.actK * p.ropeCos + st.actQ * p.ropeSin
  , actV := st.actV
  , kvSlotK := st.kvSlotK
  , kvSlotV := st.kvSlotV
  }

def stage4PagedKvAppend (prevKvK prevKvV : Int) (st : DecoderState) : DecoderState :=
  { actQ := st.actQ
  , actK := st.actK
  , actV := st.actV
  , kvSlotK := prevKvK + st.actK
  , kvSlotV := prevKvV + st.actV
  }

def stage5FlashRingAttention (p : LayerParams) (st : DecoderState) : LayerStepOut :=
  { state := st
  , attnOut := (st.actQ * st.kvSlotK) * p.attnWeight + st.kvSlotV
  }

def unfused5DispatchLayer (p : LayerParams) (prevKvK prevKvV x : Int) : LayerStepOut :=
  let f12 : Int -> DecoderState :=
    compStage (stage2QkvTernaryLut4 p) (stage1RmsNorm p)
  let f123 : Int -> DecoderState :=
    compStage (stage3Rope p) f12
  let f1234 : Int -> DecoderState :=
    compStage (stage4PagedKvAppend prevKvK prevKvV) f123
  compStage (stage5FlashRingAttention p) f1234 x

def fused1DispatchMegakernel (p : LayerParams) (prevKvK prevKvV x : Int) : LayerStepOut :=
  let xNorm : Int := (x * p.invRms) * p.rmsGamma
  let q0 : Int := p.wQTrits * xNorm
  let k0 : Int := p.wKTrits * xNorm
  let v0 : Int := p.wVTrits * xNorm
  let qRot : Int := q0 * p.ropeCos - k0 * p.ropeSin
  let kRot : Int := k0 * p.ropeCos + q0 * p.ropeSin
  let kvK : Int := prevKvK + kRot
  let kvV : Int := prevKvV + v0
  let st : DecoderState :=
    { actQ := qRot, actK := kRot, actV := v0, kvSlotK := kvK, kvSlotV := kvV }
  { state := st, attnOut := (qRot * kvK) * p.attnWeight + kvV }

def runUnfusedStack : List LayerParams -> Int -> Int -> Int -> LayerStepOut
  | [], kvK, kvV, x =>
      { state := { actQ := 0, actK := 0, actV := 0, kvSlotK := kvK, kvSlotV := kvV }
      , attnOut := x
      }
  | p :: rest, kvK, kvV, x =>
      let step : LayerStepOut := unfused5DispatchLayer p kvK kvV x
      runUnfusedStack rest step.state.kvSlotK step.state.kvSlotV step.attnOut

def runFusedStack : List LayerParams -> Int -> Int -> Int -> LayerStepOut
  | [], kvK, kvV, x =>
      { state := { actQ := 0, actK := 0, actV := 0, kvSlotK := kvK, kvSlotV := kvV }
      , attnOut := x
      }
  | p :: rest, kvK, kvV, x =>
      let step : LayerStepOut := fused1DispatchMegakernel p kvK kvV x
      runFusedStack rest step.state.kvSlotK step.state.kvSlotV step.attnOut

def megakernelShmemBytes (headDim tileM tileN tileK : Nat) : Nat :=
  81 * 4 + 6 * headDim * 4 + (tileM * tileN + tileM * tileK) * 4

theorem stage_composition_assoc
    {A B C D : Type} (h : C -> D) (g : B -> C) (f : A -> B) (x : A) :
    compStage h (compStage g f) x = compStage (compStage h g) f x := by
  rfl

theorem pipeline_5stage_right_left_assoc
    (p : LayerParams) (prevKvK prevKvV x : Int) :
    compStage (stage5FlashRingAttention p)
      (compStage (stage4PagedKvAppend prevKvK prevKvV)
        (compStage (stage3Rope p)
          (compStage (stage2QkvTernaryLut4 p) (stage1RmsNorm p)))) x =
    compStage
      (compStage
        (compStage
          (compStage (stage5FlashRingAttention p) (stage4PagedKvAppend prevKvK prevKvV))
          (stage3Rope p))
        (stage2QkvTernaryLut4 p))
      (stage1RmsNorm p) x := by
  rfl

theorem megakernel_5stage_fusion_equivalence
    (p : LayerParams) (prevKvK prevKvV x : Int) :
    fused1DispatchMegakernel p prevKvK prevKvV x =
      unfused5DispatchLayer p prevKvK prevKvV x := by
  rfl

theorem multi_layer_stack_fusion_equivalence
    (layers : List LayerParams) (kvK kvV x : Int) :
    runFusedStack layers kvK kvV x = runUnfusedStack layers kvK kvV x := by
  induction layers generalizing kvK kvV x with
  | nil =>
      rfl
  | cons p rest ih =>
      simp only [runFusedStack, runUnfusedStack, megakernel_5stage_fusion_equivalence]
      exact ih
        (unfused5DispatchLayer p kvK kvV x).state.kvSlotK
        (unfused5DispatchLayer p kvK kvV x).state.kvSlotV
        (unfused5DispatchLayer p kvK kvV x).attnOut

theorem lut4_hilo_limb_fusion_distributive
    (w xHi xLo limbBase : Nat) :
    w * (xHi * limbBase + xLo) = (w * xHi) * limbBase + w * xLo := by
  rw [Nat.mul_add, (Nat.mul_assoc w xHi limbBase).symm]

theorem launch_reduction_5_to_1_eq_8000_bps :
    ((fusedPipelineStages - fusedDispatchCount) * 10000) / fusedPipelineStages =
      launchReductionBps := by
  decide

theorem decoder_80_layer_400_to_80_reduction :
    And (80 * fusedPipelineStages = 400)
      (And (80 * fusedDispatchCount = 80)
        (And (400 - 80 = 320)
          (((400 - 80) * 10000) / 400 = launchReductionBps))) := by
  decide

theorem decoder_n_layer_proportional_reduction_bps
    (numLayers : Nat) :
    (numLayers * fusedPipelineStages - numLayers * fusedDispatchCount) * 10000 =
      (numLayers * fusedPipelineStages) * launchReductionBps := by
  unfold fusedPipelineStages fusedDispatchCount launchReductionBps
  omega

theorem megakernel_shmem_within_16384 :
    And (megakernelShmemBytes 128 coopTileM coopTileN coopTileK = 6468)
      (And (megakernelShmemBytes 128 coopTileM coopTileN coopTileK <= megakernelMaxShmemBytes)
        (And (megakernelShmemBytes 256 32 32 32 <= megakernelMaxShmemBytes)
          (And (3396 <= megakernelMaxShmemBytes)
            (2372 <= megakernelMaxShmemBytes)))) := by
  decide

end PlanetaryMesh.Compiler.MegakernelFusionEquivalence

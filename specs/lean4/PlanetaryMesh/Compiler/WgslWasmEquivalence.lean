namespace PlanetaryMesh.Compiler

inductive PmMicroOp where
  | add32 (dst a b : Fin 16)
  | sub32 (dst a b : Fin 16)
  | mul32 (dst a b : Fin 16)
  | xor32 (dst a b : Fin 16)
  | and32 (dst a b : Fin 16)
  | shl32 (dst a : Fin 16) (k : Fin 32)
  | shr32 (dst a : Fin 16) (k : Fin 32)
  | fmaExactInt (dst a b c : Fin 16)
  deriving Repr, DecidableEq

structure RegFile where
  regs : Fin 16 → UInt32

def RegFile.set (rf : RegFile) (idx : Fin 16) (val : UInt32) : RegFile :=
  { regs := fun i => if i = idx then val else rf.regs i }

def evalWgslStep (op : PmMicroOp) (rf : RegFile) : RegFile :=
  match op with
  | .add32 d a b => rf.set d (rf.regs a + rf.regs b)
  | .sub32 d a b => rf.set d (rf.regs a - rf.regs b)
  | .mul32 d a b => rf.set d (rf.regs a * rf.regs b)
  | .xor32 d a b => rf.set d (rf.regs a ^^^ rf.regs b)
  | .and32 d a b => rf.set d (rf.regs a &&& rf.regs b)
  | .shl32 d a k => rf.set d (rf.regs a <<< UInt32.ofNat k.val)
  | .shr32 d a k => rf.set d (rf.regs a >>> UInt32.ofNat k.val)
  | .fmaExactInt d a b c => rf.set d (rf.regs a * rf.regs b + rf.regs c)

def evalWasmTraceStep (op : PmMicroOp) (rf : RegFile) : RegFile :=
  match op with
  | .add32 d a b => rf.set d (rf.regs a + rf.regs b)
  | .sub32 d a b => rf.set d (rf.regs a - rf.regs b)
  | .mul32 d a b => rf.set d (rf.regs a * rf.regs b)
  | .xor32 d a b => rf.set d (rf.regs a ^^^ rf.regs b)
  | .and32 d a b => rf.set d (rf.regs a &&& rf.regs b)
  | .shl32 d a k => rf.set d (rf.regs a <<< UInt32.ofNat k.val)
  | .shr32 d a k => rf.set d (rf.regs a >>> UInt32.ofNat k.val)
  | .fmaExactInt d a b c => rf.set d (rf.regs a * rf.regs b + rf.regs c)

def runWgsl (prog : List PmMicroOp) (rf : RegFile) : RegFile :=
  prog.foldl (fun st op => evalWgslStep op st) rf

def runWasmTrace (prog : List PmMicroOp) (rf : RegFile) : RegFile :=
  prog.foldl (fun st op => evalWasmTraceStep op st) rf

theorem wgsl_wasm_step_equiv (op : PmMicroOp) (rf : RegFile) :
    evalWgslStep op rf = evalWasmTraceStep op rf := by
  cases op <;> rfl

theorem wgsl_wasm_trace_equiv (prog : List PmMicroOp) (rf : RegFile) :
    runWgsl prog rf = runWasmTrace prog rf := by
  induction prog generalizing rf with
  | nil => rfl
  | cons op ops ih =>
      simp only [runWgsl, runWasmTrace, List.foldl_cons]
      rw [wgsl_wasm_step_equiv]
      exact ih (evalWasmTraceStep op rf)

end PlanetaryMesh.Compiler
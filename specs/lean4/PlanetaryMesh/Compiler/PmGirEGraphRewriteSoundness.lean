namespace PlanetaryMesh.Compiler.PmGirEGraphRewriteSoundness

inductive KernelExpr where
  | matmul : Int -> Int -> KernelExpr
  | biasAdd : KernelExpr -> Int -> KernelExpr
  | scaleShift : KernelExpr -> Int -> Int -> KernelExpr
  | fusedMatmulBias : Int -> Int -> Int -> KernelExpr
  | idWrap : KernelExpr -> KernelExpr
  deriving DecidableEq

def evalExpr : KernelExpr -> Int
  | KernelExpr.matmul a b => a * b
  | KernelExpr.biasAdd e c => evalExpr e + c
  | KernelExpr.scaleShift e s d => evalExpr e * s + d
  | KernelExpr.fusedMatmulBias a b c => a * b + c
  | KernelExpr.idWrap e => evalExpr e

inductive RewriteRule where
  | fuseMatmulBias
  | elideIdWrap
  | assocBiasShift
  deriving DecidableEq

def applyRule (r : RewriteRule) (e : KernelExpr) : KernelExpr :=
  match r, e with
  | RewriteRule.fuseMatmulBias, KernelExpr.biasAdd (KernelExpr.matmul a b) c =>
      KernelExpr.fusedMatmulBias a b c
  | RewriteRule.elideIdWrap, KernelExpr.idWrap inner => inner
  | RewriteRule.assocBiasShift, KernelExpr.biasAdd (KernelExpr.biasAdd inner c1) c2 =>
      KernelExpr.biasAdd inner (c1 + c2)
  | _, other => other

theorem applyRule_sound (r : RewriteRule) (e : KernelExpr) :
    evalExpr (applyRule r e) = evalExpr e := by
  cases r with
  | fuseMatmulBias =>
      cases e with
      | biasAdd inner c =>
          cases inner <;> simp [applyRule, evalExpr]
      | _ => simp [applyRule, evalExpr]
  | elideIdWrap =>
      cases e <;> simp [applyRule, evalExpr]
  | assocBiasShift =>
      cases e with
      | biasAdd inner c2 =>
          cases inner with
          | biasAdd e0 c1 =>
              simp [applyRule, evalExpr]
              omega
          | _ => simp [applyRule, evalExpr]
      | _ => simp [applyRule, evalExpr]

def applyCertChain (rules : List RewriteRule) (e : KernelExpr) : KernelExpr :=
  match rules with
  | [] => e
  | r :: rest => applyCertChain rest (applyRule r e)

theorem certChain_sound (rules : List RewriteRule) (e : KernelExpr) :
    evalExpr (applyCertChain rules e) = evalExpr e := by
  induction rules generalizing e with
  | nil => rfl
  | cons r rest ih =>
      simp [applyCertChain]
      rw [ih (applyRule r e)]
      exact applyRule_sound r e

def m4Half : Nat := (251 * 241 * 239 * 233 - 1) / 2
def m8Half : Nat := (251 * 241 * 239 * 233 * 229 * 227 * 223 * 211 - 1) / 2

theorem rns4_promotion_subset_of_rns8 :
    102800 * (128 * 128) <= m4Half /\ m4Half < m8Half := by
  decide

end PlanetaryMesh.Compiler.PmGirEGraphRewriteSoundness
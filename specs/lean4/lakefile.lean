import Lake
open Lake DSL

package planetarymesh where
  leanOptions := #[
    ⟨`autoImplicit, false⟩,
    ⟨`relaxedAutoImplicit, false⟩,
    ⟨`pp.unicode.fun, true⟩
  ]

@[default_target]
lean_lib PlanetaryMesh where
  globs := #[.submodules `PlanetaryMesh]
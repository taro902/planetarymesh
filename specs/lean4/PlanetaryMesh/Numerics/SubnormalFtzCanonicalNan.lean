namespace PlanetaryMesh.Numerics

def f32PosZero : UInt32 := 0x00000000
def f32CanonicalNan : UInt32 := 0x7FC00000

def f32BiasedExp (bits : UInt32) : UInt32 :=
  (bits >>> 23) &&& 0xFF

def f32Mantissa (bits : UInt32) : UInt32 :=
  bits &&& 0x7FFFFF

def sanitizeF32 (bits : UInt32) : UInt32 :=
  let e := f32BiasedExp bits
  let m := f32Mantissa bits
  if e == 0 then f32PosZero
  else if e == 255 && m != 0 then f32CanonicalNan
  else bits

theorem sanitize_subnormal_is_pos_zero (bits : UInt32)
    (h : f32BiasedExp bits == 0) :
    sanitizeF32 bits = f32PosZero := by
  unfold sanitizeF32
  simp [h]

theorem sanitize_nan_is_canonical (bits : UInt32)
    (he : f32BiasedExp bits == 255) (hm : f32Mantissa bits != 0) :
    sanitizeF32 bits = f32CanonicalNan := by
  unfold sanitizeF32
  have hne0 : (f32BiasedExp bits == 0) = false := by
    have : f32BiasedExp bits = 255 := eq_of_beq he
    rw [this]
    decide
  simp [hne0, he, hm]

theorem sanitize_pos_zero_fixed : sanitizeF32 f32PosZero = f32PosZero := by decide

theorem sanitize_canonical_nan_fixed : sanitizeF32 f32CanonicalNan = f32CanonicalNan := by decide

theorem sanitize_idempotent (bits : UInt32) :
    sanitizeF32 (sanitizeF32 bits) = sanitizeF32 bits := by
  by_cases h1 : (f32BiasedExp bits == 0) = true
  · have h : sanitizeF32 bits = f32PosZero := by
      unfold sanitizeF32
      simp [h1]
    rw [h]
    exact sanitize_pos_zero_fixed
  · by_cases h2 : (f32BiasedExp bits == 255 && f32Mantissa bits != 0) = true
    · have h : sanitizeF32 bits = f32CanonicalNan := by
        unfold sanitizeF32
        simp [h1, h2]
      rw [h]
      exact sanitize_canonical_nan_fixed
    · have h : sanitizeF32 bits = bits := by
        unfold sanitizeF32
        simp [h1, h2]
      rw [h, h]

end PlanetaryMesh.Numerics
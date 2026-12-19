namespace PlanetaryMesh.Verify.GlobalAbiAndBudgetInvariants

def sabHeaderBytes : Nat := 4096
def sabSpscBytes : Nat := 131072
def sabFlightBytes : Nat := 1048576
def sabPlaneBytes : Nat := 1310720
def sabTotalBytes : Nat := 5115904
def cacheLineBytes : Nat := 128
def cacheLineWords : Nat := 32

def sabCl0Cl16Start : Nat := 0
def sabCl0Cl16End : Nat := 2175

def sabCl17Start : Nat := 2176
def sabCl18Start : Nat := 2304
def sabCl19Start : Nat := 2432
def sabCl20Start : Nat := 2560
def sabCl21Start : Nat := 2688
def sabCl22Start : Nat := 2816
def sabCl23Start : Nat := 2944
def sabCl24Start : Nat := 3072
def sabCl24End : Nat := 3199

def sabCl17WordStart : Nat := 544
def sabCl18WordStart : Nat := 576
def sabCl19WordStart : Nat := 608
def sabCl20WordStart : Nat := 640
def sabCl21WordStart : Nat := 672
def sabCl22WordStart : Nat := 704
def sabCl23WordStart : Nat := 736
def sabCl24WordStart : Nat := 768
def sabCl24WordEnd : Nat := 799

def sabCl25Cl31Start : Nat := 3200
def sabCl25Cl31End : Nat := 4095
def sabCl25Cl31FreeBytes : Nat := 896

def sabSpscStart : Nat := 4096
def sabSpscEnd : Nat := 135167

def sabFlightFrames : Nat := 16384
def sabFlightFrameBytes : Nat := 64
def sabFlightStart : Nat := 135168
def sabFlightEnd : Nat := 1183743

def sabPlane0Start : Nat := 1183744
def sabPlane0End : Nat := 2494463
def sabPlane1Start : Nat := 2494464
def sabPlane1End : Nat := 3805183
def sabPlane2Start : Nat := 3805184
def sabPlane2End : Nat := 5115903

def magicCl17 : Nat := 0x504D4D4C
def magicCl18 : Nat := 0x504D4750
def magicCl19 : Nat := 0x504D4547
def magicCl20 : Nat := 0x504D4653
def magicCl21 : Nat := 0x504D4453
def magicCl22 : Nat := 0x504D524C
def magicCl23 : Nat := 0x504D4C46
def magicCl24 : Nat := 0x504D4C50

def wireHeaderBytes : Nat := 32
def wirePayloadBytes : Nat := 1120
def wireTotalBytes : Nat := 1152
def ipv6MinMtuBytes : Nat := 1280

def proversCoq : Nat := 15
def proversLean4 : Nat := 31
def proversProVerif : Nat := 15
def proversTla : Nat := 15
def proversQuint : Nat := 12
def proversVerus : Nat := 21
def proversKani : Nat := 23
def proversTotal : Nat := 132

def wasmExportsBase : Nat := 51
def wasmExportsExtended : Nat := 16
def wasmExportsTotal : Nat := 67

def fmeaBase : Nat := 30
def fmeaExtended : Nat := 16
def fmeaTotal : Nat := 46

def docsBase : Nat := 13
def docsExtended : Nat := 6
def docsTotal : Nat := 19

def wgslBase : Nat := 45
def wgslExtended : Nat := 1
def wgslTotal : Nat := 46

def workspaceCrates : Nat := 32

abbrev disjointRanges (s1 e1 s2 e2 : Nat) : Prop :=
  Or (e1 < s2) (e2 < s1)

theorem sab_partition_sum_exact :
    sabHeaderBytes + sabSpscBytes + sabFlightBytes + 3 * sabPlaneBytes = sabTotalBytes := by
  decide

theorem cl17_to_cl24_bounds_and_alignment :
    And (sabCl17Start = 17 * cacheLineBytes)
      (And (sabCl24Start = 24 * cacheLineBytes)
        (And (sabCl24End = sabCl24Start + cacheLineBytes - 1)
          (And (sabCl17Start % 128 = 0)
            (And (sabCl18Start % 128 = 0)
              (And (sabCl19Start % 128 = 0)
                (And (sabCl20Start % 128 = 0)
                  (And (sabCl21Start % 128 = 0)
                    (And (sabCl22Start % 128 = 0)
                      (And (sabCl23Start % 128 = 0)
                        (And (sabCl24Start % 128 = 0)
                          (And (sabCl17WordStart * 4 = sabCl17Start)
                            (And (sabCl18WordStart * 4 = sabCl18Start)
                              (And (sabCl19WordStart * 4 = sabCl19Start)
                                (And (sabCl20WordStart * 4 = sabCl20Start)
                                  (And (sabCl21WordStart * 4 = sabCl21Start)
                                    (And (sabCl22WordStart * 4 = sabCl22Start)
                                      (And (sabCl23WordStart * 4 = sabCl23Start)
                                        (And (sabCl24WordStart * 4 = sabCl24Start)
                                          (And ((sabCl24WordEnd + 1) * 4 = sabCl24End + 1)
                                            (sabCl24WordEnd - sabCl17WordStart + 1 = 8 * cacheLineWords)))))))))))))))))))) := by
  decide

theorem cl17_to_cl24_pairwise_disjoint_with_all_sab_regions :
    And (disjointRanges sabCl17Start sabCl24End sabCl0Cl16Start sabCl0Cl16End)
      (And (disjointRanges sabCl17Start sabCl24End sabCl25Cl31Start sabCl25Cl31End)
        (And (disjointRanges sabCl17Start sabCl24End sabSpscStart sabSpscEnd)
          (And (disjointRanges sabCl17Start sabCl24End sabFlightStart sabFlightEnd)
            (And (disjointRanges sabCl17Start sabCl24End sabPlane0Start sabPlane0End)
              (And (disjointRanges sabCl17Start sabCl24End sabPlane1Start sabPlane1End)
                (And (disjointRanges sabCl17Start sabCl24End sabPlane2Start sabPlane2End)
                  (And (sabCl25Cl31End - sabCl25Cl31Start + 1 = sabCl25Cl31FreeBytes)
                    (And (sabFlightFrames * sabFlightFrameBytes = sabFlightBytes)
                      (sabPlane2End + 1 = sabTotalBytes))))))))) := by
  decide

theorem sab_all_major_regions_contiguous :
    And (sabCl0Cl16End + 1 = sabCl17Start)
      (And (sabCl24End + 1 = sabCl25Cl31Start)
        (And (sabCl25Cl31End + 1 = sabSpscStart)
          (And (sabSpscEnd + 1 = sabFlightStart)
            (And (sabFlightEnd + 1 = sabPlane0Start)
              (And (sabPlane0End + 1 = sabPlane1Start)
                (And (sabPlane1End + 1 = sabPlane2Start)
                  (sabPlane2End + 1 = sabTotalBytes))))))) := by
  decide

theorem cl_offset_injective (a b : Nat) (h : a * 128 = b * 128) : a = b := by
  omega

def magicAtFin (i : Fin 8) : Nat :=
  match i.val with
  | 0 => magicCl17
  | 1 => magicCl18
  | 2 => magicCl19
  | 3 => magicCl20
  | 4 => magicCl21
  | 5 => magicCl22
  | 6 => magicCl23
  | _ => magicCl24

theorem magic_cl17_to_cl24_injective :
    forall i j : Fin 8, magicAtFin i = magicAtFin j -> i = j := by
  decide

theorem wire_mtu_bound_strict :
    And (wireHeaderBytes + wirePayloadBytes = wireTotalBytes)
      (And (wireTotalBytes = 1152)
        (wireTotalBytes < ipv6MinMtuBytes)) := by
  decide

theorem global_inventory_closures :
    And (proversCoq + proversLean4 + proversProVerif + proversTla + proversQuint + proversVerus + proversKani = proversTotal)
      (And (wasmExportsBase + wasmExportsExtended = wasmExportsTotal)
        (And (fmeaBase + fmeaExtended = fmeaTotal)
          (And (docsBase + docsExtended = docsTotal)
            (And (wgslBase + wgslExtended = wgslTotal)
              (workspaceCrates = 32))))) := by
  decide

end PlanetaryMesh.Verify.GlobalAbiAndBudgetInvariants

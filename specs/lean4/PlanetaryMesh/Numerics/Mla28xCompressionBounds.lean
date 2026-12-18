namespace PlanetaryMesh.Numerics.Mla28xCompressionBounds

def gqaValuesPerTokenLayer : Nat := 2048
def fp16BytesPerValue : Nat := 2
def gqaBytesPerTokenLayer : Nat := gqaValuesPerTokenLayer * fp16BytesPerValue
def mlaLatentDim : Nat := 512
def mlaRopeDim : Nat := 64
def mlaValuesPerTokenLayer : Nat := mlaLatentDim + mlaRopeDim
def q2ValuesPerByte : Nat := 4
def mlaQ2BytesPerTokenLayer : Nat := mlaValuesPerTokenLayer / q2ValuesPerByte
def defaultLayers : Nat := 80
def bytesPerGiB : Nat := 1073741824
def blockTokens : Nat := 4096
def blockBytes : Nat := blockTokens * mlaQ2BytesPerTokenLayer
def blockBits : Nat := blockBytes * 8
def tCompUs : Nat := 1099511
def rttMobileUs : Nat := 25000
def tabVramBytes : Nat := 536870912
def moe671bParams : Nat := 671000000000
def moe1200bParams : Nat := 1200000000000
def wireHeaderBytes : Nat := 32
def wireMaxPayloadBytes : Nat := 1120
def ipv6MinMtuBytes : Nat := 1280

theorem mla_q2_exact_integer_ratio :
    gqaValuesPerTokenLayer * fp16BytesPerValue * q2ValuesPerByte * 9 = mlaValuesPerTokenLayer * 256 := by
  rfl

theorem mla_q2_bytes_exact_ratio :
    gqaBytesPerTokenLayer * 9 = mlaQ2BytesPerTokenLayer * 256 := by
  rfl

theorem mla_q2_parametric_ratio (tokens layers : Nat) :
    (tokens * layers * gqaBytesPerTokenLayer) * 9 = (tokens * layers * mlaQ2BytesPerTokenLayer) * 256 := by
  calc
    (tokens * layers * gqaBytesPerTokenLayer) * 9
      = (tokens * layers) * (gqaBytesPerTokenLayer * 9) :=
        Nat.mul_assoc (tokens * layers) gqaBytesPerTokenLayer 9
    _ = (tokens * layers) * (mlaQ2BytesPerTokenLayer * 256) :=
        congrArg (fun x => (tokens * layers) * x) mla_q2_bytes_exact_ratio
    _ = (tokens * layers * mlaQ2BytesPerTokenLayer) * 256 :=
        (Nat.mul_assoc (tokens * layers) mlaQ2BytesPerTokenLayer 256).symm

theorem context_footprints_exact :
    And
      (131072 * defaultLayers * mlaQ2BytesPerTokenLayer = 1509949440)
      (And
        (1048576 * defaultLayers * mlaQ2BytesPerTokenLayer * 4 = 45 * bytesPerGiB)
        (And
          (4194304 * defaultLayers * mlaQ2BytesPerTokenLayer = 45 * bytesPerGiB)
          (10485760 * defaultLayers * mlaQ2BytesPerTokenLayer * 2 = 225 * bytesPerGiB))) := by
  exact And.intro rfl (And.intro rfl (And.intro rfl rfl))

theorem block_4096_exact_bytes : blockBytes = 589824 := by
  rfl

theorem mobile_5g_50mbps_overlap_and_headroom :
    let tComm50 := rttMobileUs + (blockBits * 1000000 + 50000000 - 1) / 50000000
    And (tComm50 = 119372) (And (tComm50 < tCompUs) (tCompUs * 100 / tComm50 = 921)) := by
  decide

theorem mobile_10mbps_overlap_exact :
    let tComm10 := rttMobileUs + (blockBits * 1000000 + 10000000 - 1) / 10000000
    And (tComm10 = 496860) (tComm10 < tCompUs) := by
  decide

theorem mobile_10mbps_plus_parametric_overlap
    (bwMbps rttUs : Nat)
    (hBw : 10 <= bwMbps)
    (hRtt : rttUs <= rttMobileUs) :
    blockBits < bwMbps * (tCompUs - rttUs) := by
  have hRem : 1074511 <= tCompUs - rttUs := by
    dsimp [rttMobileUs] at hRtt
    dsimp [tCompUs]
    omega
  have h1 : 10 * 1074511 <= bwMbps * 1074511 := Nat.mul_le_mul_right 1074511 hBw
  have h2 : bwMbps * 1074511 <= bwMbps * (tCompUs - rttUs) := Nat.mul_le_mul_left bwMbps hRem
  have h3 : blockBits < 10 * 1074511 := by
    decide
  exact Nat.lt_of_lt_of_le h3 (Nat.le_trans h1 h2)

theorem e8p_16x_vs_fp16 (blocks8 : Nat) :
    (blocks8 * 8) * 2 = blocks8 * 16 := by
  exact Nat.mul_assoc blocks8 8 2

theorem e8p_moe_671b_and_1200b_tab_bounds :
    And
      (moe671bParams / 8 = 83875000000)
      (And
        ((moe671bParams / 8 + tabVramBytes - 1) / tabVramBytes = 157)
        (And
          (moe1200bParams / 8 = 150000000000)
          ((moe1200bParams / 8 + tabVramBytes - 1) / tabVramBytes = 280))) := by
  decide

theorem wire_ipv6_mtu_and_sab_cl17_safe
    (chunkLen : Nat)
    (hChunk : chunkLen <= 1104) :
    And (wireHeaderBytes + 16 + chunkLen <= 1152) (1152 < ipv6MinMtuBytes) := by
  constructor
  dsimp [wireHeaderBytes]
  omega
  decide

end PlanetaryMesh.Numerics.Mla28xCompressionBounds
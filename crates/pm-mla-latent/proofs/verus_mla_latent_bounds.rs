use vstd::prelude::*;

verus! {

#[derive(Copy, Clone)]
pub struct MlaCompressionSpec {
    pub gqa_bytes_per_token_layer: u64,
    pub mla_q2_bytes_per_token_layer: u64,
    pub ratio_num: u64,
    pub ratio_den: u64,
}

pub open spec fn gqa_fp16_bytes_spec(tokens: nat, layers: nat) -> nat {
    tokens * layers * 4096nat
}

pub open spec fn mla_q2_bytes_spec(tokens: nat, layers: nat) -> nat {
    tokens * layers * 144nat
}

pub open spec fn fp16_model_bits_spec(params: nat) -> nat {
    params * 16nat
}

pub open spec fn e8p_model_bits_spec(params: nat) -> nat {
    params * 1nat
}

pub proof fn lemma_mla_q2_exact_256_over_9_ratio(tokens: nat, layers: nat)
    ensures
        gqa_fp16_bytes_spec(tokens, layers) * 9nat == mla_q2_bytes_spec(tokens, layers) * 256nat,
{
    let tl: nat = tokens * layers;
    assert(4096nat * 9nat == 144nat * 256nat);
    assert((tl * 4096nat) * 9nat == (tl * 144nat) * 256nat) by (nonlinear_arith);
}

pub proof fn lemma_context_footprints_128k_1m_4m_10m()
    ensures
        mla_q2_bytes_spec(131_072nat, 80nat) == 1_509_949_440nat,
        mla_q2_bytes_spec(1_048_576nat, 80nat) * 4nat == 45nat * 1_073_741_824nat,
        mla_q2_bytes_spec(4_194_304nat, 80nat) == 45nat * 1_073_741_824nat,
        mla_q2_bytes_spec(10_485_760nat, 80nat) * 2nat == 225nat * 1_073_741_824nat,
{
    assert(131_072nat * 80nat * 144nat == 1_509_949_440nat);
    assert(1_048_576nat * 80nat * 144nat * 4nat == 45nat * 1_073_741_824nat);
    assert(4_194_304nat * 80nat * 144nat == 45nat * 1_073_741_824nat);
    assert(10_485_760nat * 80nat * 144nat * 2nat == 225nat * 1_073_741_824nat);
}

pub proof fn lemma_ring_overlap_universal(bw_mbps: nat, rtt_us: nat)
    requires
        bw_mbps >= 10nat,
        rtt_us <= 25_000nat,
    ensures
        bw_mbps * ((1_099_511nat - rtt_us) as nat) > 4_718_592nat,
{
    let rem: nat = (1_099_511nat - rtt_us) as nat;
    assert(rem >= 1_074_511nat);
    assert((bw_mbps >= 10nat && rem >= 1_074_511nat) ==> bw_mbps * rem >= 10nat * 1_074_511nat) by (nonlinear_arith);
    assert(10nat * 1_074_511nat > 4_718_592nat);
}

pub proof fn lemma_ring_50mbps_and_10mbps_exact()
    ensures
        (25_000nat + ((4_718_592nat * 1_000_000nat + 50_000_000nat - 1nat) as nat) / 50_000_000nat) == 119_372nat,
        (1_099_511nat * 100nat) / 119_372nat == 921nat,
        (25_000nat + ((4_718_592nat * 1_000_000nat + 10_000_000nat - 1nat) as nat) / 10_000_000nat) == 496_860nat,
        496_860nat < 1_099_511nat,
{
    assert(4_718_592nat * 1_000_000nat == 4_718_592_000_000nat);
    assert((4_718_592_000_000nat + 49_999_999nat) / 50_000_000nat == 94_372nat);
    assert((4_718_592_000_000nat + 9_999_999nat) / 10_000_000nat == 471_860nat);
    assert(109_951_100nat / 119_372nat == 921nat);
}

pub proof fn lemma_e8p_16x_and_moe_swarm_tabs(params: nat)
    ensures
        fp16_model_bits_spec(params) == 16nat * e8p_model_bits_spec(params),
        671_000_000_000nat / 8nat == 83_875_000_000nat,
        156nat * 536_870_912nat < 83_875_000_000nat,
        83_875_000_000nat <= 157nat * 536_870_912nat,
        1_200_000_000_000nat / 8nat == 150_000_000_000nat,
        279nat * 536_870_912nat < 150_000_000_000nat,
        150_000_000_000nat <= 280nat * 536_870_912nat,
{
    assert(params * 16nat == 16nat * (params * 1nat));
    assert(156nat * 536_870_912nat == 83_751_862_272nat);
    assert(157nat * 536_870_912nat == 84_288_733_184nat);
    assert(279nat * 536_870_912nat == 149_786_984_448nat);
    assert(280nat * 536_870_912nat == 150_323_855_360nat);
}

pub fn pack_q2_quad_verified(q0: u8, q1: u8, q2: u8, q3: u8) -> (packed: u8)
    requires
        q0 < 4u8,
        q1 < 4u8,
        q2 < 4u8,
        q3 < 4u8,
    ensures
        (packed & 3u8) == q0,
        ((packed >> 2u8) & 3u8) == q1,
        ((packed >> 4u8) & 3u8) == q2,
        ((packed >> 6u8) & 3u8) == q3,
{
    let packed: u8 = q0 | (q1 << 2u8) | (q2 << 4u8) | (q3 << 6u8);
    assert((q0 < 4u8 && q1 < 4u8 && q2 < 4u8 && q3 < 4u8) ==> (
        ((q0 | (q1 << 2u8) | (q2 << 4u8) | (q3 << 6u8)) & 3u8) == q0
        && (((q0 | (q1 << 2u8) | (q2 << 4u8) | (q3 << 6u8)) >> 2u8) & 3u8) == q1
        && (((q0 | (q1 << 2u8) | (q2 << 4u8) | (q3 << 6u8)) >> 4u8) & 3u8) == q2
        && (((q0 | (q1 << 2u8) | (q2 << 4u8) | (q3 << 6u8)) >> 6u8) & 3u8) == q3
    )) by (bit_vector);
    packed
}

pub fn decode_e8p_half_root_neg_count(code: u8) -> (neg_count: u8)
    requires
        code < 128u8,
    ensures
        neg_count <= 8u8,
        neg_count % 2 == 0,
{
    let b0: u8 = code & 1u8;
    let b1: u8 = (code >> 1u8) & 1u8;
    let b2: u8 = (code >> 2u8) & 1u8;
    let b3: u8 = (code >> 3u8) & 1u8;
    let b4: u8 = (code >> 4u8) & 1u8;
    let b5: u8 = (code >> 5u8) & 1u8;
    let b6: u8 = (code >> 6u8) & 1u8;
    assert((code & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 1u8) & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 2u8) & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 3u8) & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 4u8) & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 5u8) & 1u8) <= 1u8) by (bit_vector);
    assert(((code >> 6u8) & 1u8) <= 1u8) by (bit_vector);
    let sum7: u8 = b0 + b1 + b2 + b3 + b4 + b5 + b6;
    let b7: u8 = sum7 % 2u8;
    let neg_count: u8 = sum7 + b7;
    neg_count
}

pub fn verify_wire_frame_and_cl17_layout(chunk_len: u16) -> (frame_bytes: u16)
    requires
        chunk_len <= 1104u16,
    ensures
        frame_bytes <= 1152u16,
        frame_bytes < 1280u16,
        2176int % 128int == 0int,
        544int * 4int == 2176int,
        2176int + 128int == 2304int,
{
    let payload_len: u16 = 16u16 + chunk_len;
    let frame_bytes: u16 = 32u16 + payload_len;
    frame_bytes
}

}
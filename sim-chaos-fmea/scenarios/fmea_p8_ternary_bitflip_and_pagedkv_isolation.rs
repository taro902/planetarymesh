use pm_ternary_kv::paged_kv_tlsf::{
    Kv128kFootprint, PagedKvTlsfArena, SabCl15TernaryKvTelemetry,
};
use pm_ternary_kv::subgroup_specializer::{
    GpuSubgroupCaps, ReductionPath, specialize_ternary_gemv_wgsl,
};
use pm_ternary_kv::ternary_5trit_codec::{
    ModelVramFootprint, Trit, decode_5trits, encode_5trits, pack_trit_slice,
};
use pm_ternary_kv::tmac_lut4_gemv::{
    packed_5trit_row_to_lut4_indices, reference_ternary_dot_i32, tmac_lut4_gemv_i32,
};
use pm_ternary_kv::{
    KV_BLOCK_TOKENS, LUT4_ENTRIES, SAB_CL15_MAGIC, SAB_CL15_VERSION, SAB_CL15_WORD_COUNT,
    SAB_CL15_WORD_OFFSET, TRITS_PER_BYTE, TernaryKvError,
};

pub fn run_scenario() -> Result<(), &'static str> {
    if !ModelVramFootprint::compute_70b().matches_locked_70b_target() {
        return Err("70b vram footprint mismatch");
    }
    if !Kv128kFootprint::compute_128k().matches_locked_128k_target() {
        return Err("128k kv footprint mismatch");
    }

    let mut bad = 243u16;
    while bad <= 255 {
        if decode_5trits(bad as u8) != Err(TernaryKvError::NonCanonicalTritByte) {
            return Err("non-canonical trit byte accepted");
        }
        bad += 1;
    }

    let sample = [Trit::Neg, Trit::Pos, Trit::Zero, Trit::Pos, Trit::Neg];
    let enc = encode_5trits(sample);
    if decode_5trits(enc).map_err(|_| "decode")? != sample {
        return Err("5-trit roundtrip failed");
    }

    let cols = 32usize;
    let mut act = Vec::with_capacity(cols);
    let mut weights = Vec::with_capacity(cols);
    let mut i = 0usize;
    while i < cols {
        act.push(((i as i32) * 19 - 200) % 120);
        weights.push(Trit::from_digit((i % 3) as u8).map_err(|_| "trit")?);
        i += 1;
    }
    let packed = pack_trit_slice(&weights);
    let lut_idx = packed_5trit_row_to_lut4_indices(&packed, cols).map_err(|_| "lut idx")?;
    let got = tmac_lut4_gemv_i32(1, cols, &lut_idx, &act).map_err(|_| "gemv")?;
    let expected = reference_ternary_dot_i32(&weights, &act).map_err(|_| "ref dot")?;
    if got[0] != expected {
        return Err("tmac lut4 mismatch");
    }

    let mut arena = PagedKvTlsfArena::new(32).map_err(|_| "arena")?;
    arena.create_sequence(1).map_err(|_| "seq1")?;
    arena.create_sequence(2).map_err(|_| "seq2")?;
    let _ = arena
        .append_tokens(1, 48, &[-4, -1, 2, 5, -3, 0, 1, 4])
        .map_err(|_| "append1")?;
    let _ = arena
        .append_tokens(2, 64, &[3, -3, 1, -1, 2, -2, 4, -4])
        .map_err(|_| "append2")?;
    arena.verify_no_aliasing().map_err(|_| "aliasing")?;

    let sg = specialize_ternary_gemv_wgsl(GpuSubgroupCaps {
        supports_subgroups: true,
        subgroup_size: 32,
    });
    if sg.path != ReductionPath::SubgroupsNative || sg.barriers_per_reduction != 1 {
        return Err("subgroup path mismatch");
    }

    let tele = SabCl15TernaryKvTelemetry {
        magic: SAB_CL15_MAGIC,
        version: SAB_CL15_VERSION,
        trits_per_byte: TRITS_PER_BYTE as u32,
        lut4_entries: LUT4_ENTRIES as u32,
        kv_block_tokens: KV_BLOCK_TOKENS as u32,
        total_kv_blocks: arena.total_blocks() as u32,
        allocated_kv_blocks: arena.allocated_blocks() as u32,
        active_sequences: arena.active_sequences() as u32,
        weight_reduction_x100: 1_000,
        kv_reduction_x100: 800,
        subgroups_enabled: 1,
        active_barriers: sg.barriers_per_reduction,
        active_shmem_elems: sg.shmem_elements,
        aliasing_checks_passed: 1,
    };
    let mut sab = vec![0i32; SAB_CL15_WORD_OFFSET + SAB_CL15_WORD_COUNT];
    tele.write_to_sab_cl15(&mut sab).map_err(|_| "cl15 write")?;
    let back = SabCl15TernaryKvTelemetry::read_from_sab_cl15(&sab).map_err(|_| "cl15 read")?;
    if back != tele {
        return Err("cl15 roundtrip mismatch");
    }
    Ok(())
}

#[test]
fn fmea_p8_ternary_bitflip_and_pagedkv_isolation() -> Result<(), &'static str> {
    run_scenario()
}
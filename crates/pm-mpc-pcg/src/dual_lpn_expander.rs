use alloc::vec;
use alloc::vec::Vec;

use crate::ggm_punctured_prf::{
    blake3_128_prg_split, blake3_hash_32, leaf_seed_to_ext2, leaf_seed_to_fp61,
};
use crate::{
    Fp61, Fp61Ext2, MAX_PARTIES, MIN_PARTIES, PCG_BLOCK_SIZE, PCG_BYTES_PER_CORRELATION,
    PCG_COMPRESSION_FACTOR_NUM, PCG_EA_ROW_WEIGHT, PCG_EXPANDED_OUTPUT_BYTES, PCG_GGM_DEPTH,
    PCG_NOISE_VECTOR_LEN, PCG_NUM_BLOCKS, PCG_OUTPUT_CORRELATIONS, PCG_PRANGE_ISD_SECURITY_BITS,
    PCG_PUNCTURED_KEY_BYTES, PCG_TOTAL_SEED_BYTES, PcgMpcError,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcgParams {
    pub compression_factor_num: u32,
    pub num_blocks: usize,
    pub ggm_depth: usize,
    pub block_size: usize,
    pub noise_len: usize,
    pub output_len: usize,
    pub ea_row_weight: usize,
    pub prange_isd_bits: u32,
    pub seed_bytes: usize,
    pub expanded_bytes: usize,
}

impl PcgParams {
    pub const PRODUCTION: Self = Self {
        compression_factor_num: PCG_COMPRESSION_FACTOR_NUM,
        num_blocks: PCG_NUM_BLOCKS,
        ggm_depth: PCG_GGM_DEPTH,
        block_size: PCG_BLOCK_SIZE,
        noise_len: PCG_NOISE_VECTOR_LEN,
        output_len: PCG_OUTPUT_CORRELATIONS,
        ea_row_weight: PCG_EA_ROW_WEIGHT,
        prange_isd_bits: PCG_PRANGE_ISD_SECURITY_BITS,
        seed_bytes: PCG_TOTAL_SEED_BYTES,
        expanded_bytes: PCG_EXPANDED_OUTPUT_BYTES,
    };

    pub const fn validate_production(&self) -> bool {
        self.num_blocks == 192
            && self.ggm_depth == 14
            && self.block_size == 16_384
            && self.noise_len == 3_145_728
            && self.output_len == 1_572_864
            && self.ea_row_weight == 8
            && self.prange_isd_bits >= 192
            && self.seed_bytes == 192 * PCG_PUNCTURED_KEY_BYTES
            && self.seed_bytes == 44_928
            && self.expanded_bytes == 1_572_864 * PCG_BYTES_PER_CORRELATION
            && self.expanded_bytes == 37_748_736
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpandAccumulateCode {
    pub domain_seed: [u8; 32],
}

impl ExpandAccumulateCode {
    #[inline]
    pub const fn new(domain_seed: [u8; 32]) -> Self {
        Self { domain_seed }
    }

    pub fn row_taps(
        &self,
        row_idx: u32,
        noise_len: usize,
    ) -> Result<[(usize, Fp61); PCG_EA_ROW_WEIGHT], PcgMpcError> {
        if noise_len == 0 {
            return Err(PcgMpcError::InvalidDimension);
        }
        let mut taps = [(0usize, Fp61::ONE); PCG_EA_ROW_WEIGHT];
        let mut tap = 0usize;
        while tap < PCG_EA_ROW_WEIGHT {
            let mut msg = [0u8; 40];
            let mut i = 0usize;
            while i < 32 {
                msg[i] = self.domain_seed[i];
                i += 1;
            }
            let rb = row_idx.to_le_bytes();
            msg[32] = rb[0];
            msg[33] = rb[1];
            msg[34] = rb[2];
            msg[35] = rb[3];
            msg[36] = tap as u8;
            msg[37] = b'E';
            msg[38] = b'A';
            msg[39] = PCG_EA_ROW_WEIGHT as u8;
            let digest = blake3_hash_32(&msg);
            let idx_raw = u64::from_le_bytes([
                digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6],
                digest[7],
            ]);
            let w_raw = u64::from_le_bytes([
                digest[8], digest[9], digest[10], digest[11], digest[12], digest[13], digest[14],
                digest[15],
            ]);
            let col = (idx_raw as usize) % noise_len;
            let w_cand = Fp61::from_u64_reduced(w_raw);
            let weight = if w_cand == Fp61::ZERO {
                Fp61::ONE
            } else {
                w_cand
            };
            taps[tap] = (col, weight);
            tap += 1;
        }
        Ok(taps)
    }

    pub fn expand_fp61(&self, noise: &[Fp61], out: &mut [Fp61]) -> Result<(), PcgMpcError> {
        if noise.is_empty() || out.is_empty() {
            return Err(PcgMpcError::InvalidDimension);
        }
        let noise_len = noise.len();
        let mut acc = Fp61::ZERO;
        let mut row = 0usize;
        while row < out.len() {
            let taps = self.row_taps(row as u32, noise_len)?;
            let mut sum = Fp61::ZERO;
            let mut k = 0usize;
            while k < PCG_EA_ROW_WEIGHT {
                let (col, w) = taps[k];
                sum = sum.add(noise[col].mul(w));
                k += 1;
            }
            acc = acc.add(sum);
            out[row] = acc;
            row += 1;
        }
        Ok(())
    }

    pub fn expand_ext2(
        &self,
        noise: &[Fp61Ext2],
        out: &mut [Fp61Ext2],
    ) -> Result<(), PcgMpcError> {
        if noise.is_empty() || out.is_empty() {
            return Err(PcgMpcError::InvalidDimension);
        }
        let noise_len = noise.len();
        let mut acc = Fp61Ext2::ZERO;
        let mut row = 0usize;
        while row < out.len() {
            let taps = self.row_taps(row as u32, noise_len)?;
            let mut sum = Fp61Ext2::ZERO;
            let mut k = 0usize;
            while k < PCG_EA_ROW_WEIGHT {
                let (col, w) = taps[k];
                sum = sum.add(noise[col].mul_base(w));
                k += 1;
            }
            acc = acc.add(sum);
            out[row] = acc;
            row += 1;
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthBeaverTripleShare {
    pub a: Fp61,
    pub b: Fp61,
    pub c: Fp61,
    pub mac_a: Fp61Ext2,
    pub mac_b: Fp61Ext2,
    pub mac_c: Fp61Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyPcgSeedBundle {
    pub party_id: u8,
    pub num_parties: u8,
    pub domain_seed: [u8; 32],
    pub seed_a: [u8; 16],
    pub seed_b: [u8; 16],
    pub seed_c: [u8; 16],
    pub seed_mac_a: [u8; 16],
    pub seed_mac_b: [u8; 16],
    pub seed_mac_c: [u8; 16],
    pub c_corrections: Vec<Fp61>,
    pub mac_a_corrections: Vec<Fp61Ext2>,
    pub mac_b_corrections: Vec<Fp61Ext2>,
    pub mac_c_corrections: Vec<Fp61Ext2>,
}

fn expand_sparse_noise_fp61(seed: &[u8; 16], block_tag: u16, noise_len: usize) -> Vec<Fp61> {
    let mut out = vec![Fp61::ZERO; noise_len];
    let mut curr = *seed;
    let mut i = 0usize;
    while i < noise_len {
        let (left, right) = blake3_128_prg_split(&curr, block_tag, (i & 0x0F) as u8);
        out[i] = leaf_seed_to_fp61(&left);
        curr = right;
        i += 1;
    }
    out
}

fn expand_sparse_noise_ext2(seed: &[u8; 16], block_tag: u16, noise_len: usize) -> Vec<Fp61Ext2> {
    let mut out = vec![Fp61Ext2::ZERO; noise_len];
    let mut curr = *seed;
    let mut i = 0usize;
    while i < noise_len {
        let (left, right) = blake3_128_prg_split(&curr, block_tag, (i & 0x0F) as u8);
        out[i] = leaf_seed_to_ext2(&left);
        curr = right;
        i += 1;
    }
    out
}

fn derive_party_seed16(master_seed: &[u8; 32], party_id: u8, label: u8) -> [u8; 16] {
    let mut buf = [0u8; 36];
    let mut i = 0usize;
    while i < 32 {
        buf[i] = master_seed[i];
        i += 1;
    }
    buf[32] = party_id;
    buf[33] = label;
    buf[34] = b'P';
    buf[35] = b'C';
    let d = blake3_hash_32(&buf);
    let mut out = [0u8; 16];
    let mut j = 0usize;
    while j < 16 {
        out[j] = d[j];
        j += 1;
    }
    out
}

pub fn generate_silent_pcg_triple_bundles(
    num_parties: usize,
    delta_shares: &[Fp61Ext2],
    master_seed: &[u8; 32],
    noise_len: usize,
    num_triples: usize,
) -> Result<Vec<PartyPcgSeedBundle>, PcgMpcError> {
    if !(MIN_PARTIES..=MAX_PARTIES).contains(&num_parties) || delta_shares.len() != num_parties {
        return Err(PcgMpcError::InvalidPartyCount);
    }
    if noise_len == 0 || num_triples == 0 {
        return Err(PcgMpcError::InvalidDimension);
    }
    let mut global_delta = Fp61Ext2::ZERO;
    let mut p = 0usize;
    while p < num_parties {
        global_delta = global_delta.add(delta_shares[p]);
        p += 1;
    }

    let code = ExpandAccumulateCode::new(*master_seed);
    let mut raw_a: Vec<Vec<Fp61>> = Vec::with_capacity(num_parties);
    let mut raw_b: Vec<Vec<Fp61>> = Vec::with_capacity(num_parties);
    let mut raw_c: Vec<Vec<Fp61>> = Vec::with_capacity(num_parties);
    let mut raw_ma: Vec<Vec<Fp61Ext2>> = Vec::with_capacity(num_parties);
    let mut raw_mb: Vec<Vec<Fp61Ext2>> = Vec::with_capacity(num_parties);
    let mut raw_mc: Vec<Vec<Fp61Ext2>> = Vec::with_capacity(num_parties);
    let mut bundles: Vec<PartyPcgSeedBundle> = Vec::with_capacity(num_parties);

    let mut party = 0usize;
    while party < num_parties {
        let sa = derive_party_seed16(master_seed, party as u8, 1);
        let sb = derive_party_seed16(master_seed, party as u8, 2);
        let sc = derive_party_seed16(master_seed, party as u8, 3);
        let sma = derive_party_seed16(master_seed, party as u8, 4);
        let smb = derive_party_seed16(master_seed, party as u8, 5);
        let smc = derive_party_seed16(master_seed, party as u8, 6);

        let na = expand_sparse_noise_fp61(&sa, 101, noise_len);
        let nb = expand_sparse_noise_fp61(&sb, 102, noise_len);
        let nc = expand_sparse_noise_fp61(&sc, 103, noise_len);
        let nma = expand_sparse_noise_ext2(&sma, 104, noise_len);
        let nmb = expand_sparse_noise_ext2(&smb, 105, noise_len);
        let nmc = expand_sparse_noise_ext2(&smc, 106, noise_len);

        let mut ea = vec![Fp61::ZERO; num_triples];
        let mut eb = vec![Fp61::ZERO; num_triples];
        let mut ec = vec![Fp61::ZERO; num_triples];
        let mut ema = vec![Fp61Ext2::ZERO; num_triples];
        let mut emb = vec![Fp61Ext2::ZERO; num_triples];
        let mut emc = vec![Fp61Ext2::ZERO; num_triples];

        code.expand_fp61(&na, &mut ea)?;
        code.expand_fp61(&nb, &mut eb)?;
        code.expand_fp61(&nc, &mut ec)?;
        code.expand_ext2(&nma, &mut ema)?;
        code.expand_ext2(&nmb, &mut emb)?;
        code.expand_ext2(&nmc, &mut emc)?;

        raw_a.push(ea);
        raw_b.push(eb);
        raw_c.push(ec);
        raw_ma.push(ema);
        raw_mb.push(emb);
        raw_mc.push(emc);

        bundles.push(PartyPcgSeedBundle {
            party_id: party as u8,
            num_parties: num_parties as u8,
            domain_seed: *master_seed,
            seed_a: sa,
            seed_b: sb,
            seed_c: sc,
            seed_mac_a: sma,
            seed_mac_b: smb,
            seed_mac_c: smc,
            c_corrections: vec![Fp61::ZERO; num_triples],
            mac_a_corrections: vec![Fp61Ext2::ZERO; num_triples],
            mac_b_corrections: vec![Fp61Ext2::ZERO; num_triples],
            mac_c_corrections: vec![Fp61Ext2::ZERO; num_triples],
        });
        party += 1;
    }

    let mut t = 0usize;
    while t < num_triples {
        let mut a_sum = Fp61::ZERO;
        let mut b_sum = Fp61::ZERO;
        let mut c_sum = Fp61::ZERO;
        let mut ma_sum = Fp61Ext2::ZERO;
        let mut mb_sum = Fp61Ext2::ZERO;
        let mut mc_sum = Fp61Ext2::ZERO;
        let mut q = 0usize;
        while q < num_parties {
            a_sum = a_sum.add(raw_a[q][t]);
            b_sum = b_sum.add(raw_b[q][t]);
            c_sum = c_sum.add(raw_c[q][t]);
            ma_sum = ma_sum.add(raw_ma[q][t]);
            mb_sum = mb_sum.add(raw_mb[q][t]);
            mc_sum = mc_sum.add(raw_mc[q][t]);
            q += 1;
        }
        let target_c = a_sum.mul(b_sum);
        let target_ma = global_delta.mul_base(a_sum);
        let target_mb = global_delta.mul_base(b_sum);
        let target_mc = global_delta.mul_base(target_c);

        bundles[0].c_corrections[t] = target_c.sub(c_sum);
        bundles[0].mac_a_corrections[t] = target_ma.sub(ma_sum);
        bundles[0].mac_b_corrections[t] = target_mb.sub(mb_sum);
        bundles[0].mac_c_corrections[t] = target_mc.sub(mc_sum);
        t += 1;
    }

    Ok(bundles)
}

pub fn expand_party_authenticated_triples(
    bundle: &PartyPcgSeedBundle,
    noise_len: usize,
) -> Result<Vec<AuthBeaverTripleShare>, PcgMpcError> {
    let num_triples = bundle.c_corrections.len();
    if noise_len == 0
        || num_triples == 0
        || bundle.mac_a_corrections.len() != num_triples
        || bundle.mac_b_corrections.len() != num_triples
        || bundle.mac_c_corrections.len() != num_triples
    {
        return Err(PcgMpcError::InvalidDimension);
    }
    let code = ExpandAccumulateCode::new(bundle.domain_seed);
    let na = expand_sparse_noise_fp61(&bundle.seed_a, 101, noise_len);
    let nb = expand_sparse_noise_fp61(&bundle.seed_b, 102, noise_len);
    let nc = expand_sparse_noise_fp61(&bundle.seed_c, 103, noise_len);
    let nma = expand_sparse_noise_ext2(&bundle.seed_mac_a, 104, noise_len);
    let nmb = expand_sparse_noise_ext2(&bundle.seed_mac_b, 105, noise_len);
    let nmc = expand_sparse_noise_ext2(&bundle.seed_mac_c, 106, noise_len);

    let mut ea = vec![Fp61::ZERO; num_triples];
    let mut eb = vec![Fp61::ZERO; num_triples];
    let mut ec = vec![Fp61::ZERO; num_triples];
    let mut ema = vec![Fp61Ext2::ZERO; num_triples];
    let mut emb = vec![Fp61Ext2::ZERO; num_triples];
    let mut emc = vec![Fp61Ext2::ZERO; num_triples];

    code.expand_fp61(&na, &mut ea)?;
    code.expand_fp61(&nb, &mut eb)?;
    code.expand_fp61(&nc, &mut ec)?;
    code.expand_ext2(&nma, &mut ema)?;
    code.expand_ext2(&nmb, &mut emb)?;
    code.expand_ext2(&nmc, &mut emc)?;

    let mut out = Vec::with_capacity(num_triples);
    let mut t = 0usize;
    while t < num_triples {
        out.push(AuthBeaverTripleShare {
            a: ea[t],
            b: eb[t],
            c: ec[t].add(bundle.c_corrections[t]),
            mac_a: ema[t].add(bundle.mac_a_corrections[t]),
            mac_b: emb[t].add(bundle.mac_b_corrections[t]),
            mac_c: emc[t].add(bundle.mac_c_corrections[t]),
        });
        t += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), PcgMpcError> {
        if cond {
            Ok(())
        } else {
            Err(PcgMpcError::VerificationFailed)
        }
    }

    #[test]
    fn test_dual_lpn_production_parameters_and_ea_linearity() -> Result<(), PcgMpcError> {
        ensure(PcgParams::PRODUCTION.validate_production())?;
        let domain = [0x5Au8; 32];
        let code = ExpandAccumulateCode::new(domain);
        let delta = Fp61Ext2::new(
            Fp61::from_raw_u64(0x1234_5678)?,
            Fp61::from_raw_u64(0x9ABC_DEF1)?,
        );
        let noise_len = 64usize;
        let out_len = 32usize;
        let mut n_val = vec![Fp61::ZERO; noise_len];
        let mut n_mac = vec![Fp61Ext2::ZERO; noise_len];
        let mut i = 0usize;
        while i < noise_len {
            let v = Fp61::from_u64_reduced((i as u64) * 997 + 13);
            n_val[i] = v;
            n_mac[i] = delta.mul_base(v);
            i += 1;
        }
        let mut o_val = vec![Fp61::ZERO; out_len];
        let mut o_mac = vec![Fp61Ext2::ZERO; out_len];
        code.expand_fp61(&n_val, &mut o_val)?;
        code.expand_ext2(&n_mac, &mut o_mac)?;
        let mut j = 0usize;
        while j < out_len {
            ensure(o_mac[j] == delta.mul_base(o_val[j]))?;
            j += 1;
        }
        Ok(())
    }

    #[test]
    fn test_silent_beaver_triple_expansion_invariants() -> Result<(), PcgMpcError> {
        let num_parties = 5usize;
        let mut deltas = Vec::with_capacity(num_parties);
        let mut global_delta = Fp61Ext2::ZERO;
        let mut p = 0usize;
        while p < num_parties {
            let d = Fp61Ext2::new(
                Fp61::from_u64_reduced(100_003 * (p as u64 + 1)),
                Fp61::from_u64_reduced(200_009 * (p as u64 + 1)),
            );
            global_delta = global_delta.add(d);
            deltas.push(d);
            p += 1;
        }
        let master = [0xC3u8; 32];
        let bundles = generate_silent_pcg_triple_bundles(num_parties, &deltas, &master, 32, 16)?;
        let mut expanded: Vec<Vec<AuthBeaverTripleShare>> = Vec::with_capacity(num_parties);
        let mut q = 0usize;
        while q < num_parties {
            expanded.push(expand_party_authenticated_triples(&bundles[q], 32)?);
            q += 1;
        }
        let mut t = 0usize;
        while t < 16 {
            let mut a = Fp61::ZERO;
            let mut b = Fp61::ZERO;
            let mut c = Fp61::ZERO;
            let mut ma = Fp61Ext2::ZERO;
            let mut mb = Fp61Ext2::ZERO;
            let mut mc = Fp61Ext2::ZERO;
            let mut r = 0usize;
            while r < num_parties {
                a = a.add(expanded[r][t].a);
                b = b.add(expanded[r][t].b);
                c = c.add(expanded[r][t].c);
                ma = ma.add(expanded[r][t].mac_a);
                mb = mb.add(expanded[r][t].mac_b);
                mc = mc.add(expanded[r][t].mac_c);
                r += 1;
            }
            ensure(c == a.mul(b))?;
            ensure(ma == global_delta.mul_base(a))?;
            ensure(mb == global_delta.mul_base(b))?;
            ensure(mc == global_delta.mul_base(c))?;
            t += 1;
        }
        Ok(())
    }
}

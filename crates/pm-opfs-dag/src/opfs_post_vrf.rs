use alloc::vec;
use alloc::vec::Vec;

pub const OPFS_LEAF_BYTES: usize = 286_720;
pub const OPFS_PAGE_BYTES: usize = 4_096;
pub const OPFS_PAGES_PER_LEAF: usize = 70;
pub const OPFS_MERKLE_PADDED_LEAVES: usize = 128;
pub const OPFS_MERKLE_HEIGHT: usize = 7;
pub const POST_CHALLENGE_PAGES: usize = 16;
pub const POST_DEADLINE_US: u64 = 100_000;
pub const POST_MAX_SIBLINGS: usize = 64;

pub const WIRE_KIND_ZK_SUMCHECK: u8 = 10;
pub const WIRE_SUBKIND_OPFS_POST: u8 = 0x03;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1_120;
pub const POST_WIRE_SUBHEADER_BYTES: usize = 24;
pub const POST_WIRE_MAX_CHUNK_DATA: usize = MAX_WIRE_PAYLOAD_BYTES - POST_WIRE_SUBHEADER_BYTES;

const BLAKE3_IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];
const BLAKE3_MSG_PERM: [usize; 16] = [
    2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];
const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const PARENT: u32 = 1 << 2;
const ROOT: u32 = 1 << 3;
const CHUNK_LEN: usize = 1024;
const BLOCK_LEN: usize = 64;

fn g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

fn blake3_round(state: &mut [u32; 16], m: &[u32; 16]) {
    g(state, 0, 4, 8, 12, m[0], m[1]);
    g(state, 1, 5, 9, 13, m[2], m[3]);
    g(state, 2, 6, 10, 14, m[4], m[5]);
    g(state, 3, 7, 11, 15, m[6], m[7]);
    g(state, 0, 5, 10, 15, m[8], m[9]);
    g(state, 1, 6, 11, 12, m[10], m[11]);
    g(state, 2, 7, 8, 13, m[12], m[13]);
    g(state, 3, 4, 9, 14, m[14], m[15]);
}

fn permute_words(m: &[u32; 16]) -> [u32; 16] {
    let mut out = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = m[BLAKE3_MSG_PERM[i]];
        i += 1;
    }
    out
}

fn blake3_compress(
    cv: &[u32; 8],
    block_words: &[u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
) -> [u32; 16] {
    let mut state = [
        cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
        BLAKE3_IV[0], BLAKE3_IV[1], BLAKE3_IV[2], BLAKE3_IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut m = *block_words;
    let mut r = 0;
    while r < 7 {
        blake3_round(&mut state, &m);
        if r < 6 {
            m = permute_words(&m);
        }
        r += 1;
    }
    let mut i = 0;
    while i < 8 {
        state[i] ^= state[i + 8];
        state[i + 8] ^= cv[i];
        i += 1;
    }
    state
}

fn first_8_words(state: [u32; 16]) -> [u32; 8] {
    [
        state[0], state[1], state[2], state[3],
        state[4], state[5], state[6], state[7],
    ]
}

fn block_bytes_to_words(block: &[u8]) -> [u32; 16] {
    let mut padded = [0u8; BLOCK_LEN];
    let n = block.len().min(BLOCK_LEN);
    padded[..n].copy_from_slice(&block[..n]);
    let mut words = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let b = i * 4;
        words[i] = u32::from_le_bytes([padded[b], padded[b + 1], padded[b + 2], padded[b + 3]]);
        i += 1;
    }
    words
}

#[derive(Copy, Clone)]
struct Blake3Out {
    cv: [u32; 8],
    words: [u32; 16],
    ctr: u64,
    blen: u32,
    flags: u32,
}

impl Blake3Out {
    fn cv_next(&self) -> [u32; 8] {
        first_8_words(blake3_compress(&self.cv, &self.words, self.ctr, self.blen, self.flags))
    }

    fn root_32(&self) -> [u8; 32] {
        let w = blake3_compress(&self.cv, &self.words, 0, self.blen, self.flags | ROOT);
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let le = w[i].to_le_bytes();
            let b = i * 4;
            out[b] = le[0];
            out[b + 1] = le[1];
            out[b + 2] = le[2];
            out[b + 3] = le[3];
            i += 1;
        }
        out
    }
}

fn chunk_out(chunk: &[u8], chunk_ctr: u64) -> Blake3Out {
    let mut cv = BLAKE3_IV;
    if chunk.is_empty() {
        return Blake3Out {
            cv,
            words: [0u32; 16],
            ctr: chunk_ctr,
            blen: 0,
            flags: CHUNK_START | CHUNK_END,
        };
    }
    let mut pos = 0usize;
    let mut blocks = 0u32;
    while chunk.len().saturating_sub(pos) > BLOCK_LEN {
        let words = block_bytes_to_words(&chunk[pos..pos + BLOCK_LEN]);
        let fl = if blocks == 0 { CHUNK_START } else { 0 };
        cv = first_8_words(blake3_compress(&cv, &words, chunk_ctr, BLOCK_LEN as u32, fl));
        pos += BLOCK_LEN;
        blocks += 1;
    }
    let rem = &chunk[pos..];
    let words = block_bytes_to_words(rem);
    let fl = CHUNK_END | if blocks == 0 { CHUNK_START } else { 0 };
    Blake3Out {
        cv,
        words,
        ctr: chunk_ctr,
        blen: rem.len() as u32,
        flags: fl,
    }
}

fn parent_out(l: [u32; 8], r: [u32; 8]) -> Blake3Out {
    let mut words = [0u32; 16];
    let mut i = 0;
    while i < 8 {
        words[i] = l[i];
        words[i + 8] = r[i];
        i += 1;
    }
    Blake3Out {
        cv: BLAKE3_IV,
        words,
        ctr: 0,
        blen: BLOCK_LEN as u32,
        flags: PARENT,
    }
}

pub fn blake3_256(data: &[u8]) -> [u8; 32] {
    if data.is_empty() {
        return chunk_out(data, 0).root_32();
    }
    let mut stack = [[0u32; 8]; 54];
    let mut slen = 0usize;
    let mut chunk_ctr = 0u64;
    let mut pos = 0usize;
    while data.len().saturating_sub(pos) > CHUNK_LEN {
        let mut new_cv = chunk_out(&data[pos..pos + CHUNK_LEN], chunk_ctr).cv_next();
        chunk_ctr += 1;
        let mut total = chunk_ctr;
        while (total & 1) == 0 && slen > 0 {
            slen -= 1;
            new_cv = parent_out(stack[slen], new_cv).cv_next();
            total >>= 1;
        }
        if slen < stack.len() {
            stack[slen] = new_cv;
            slen += 1;
        }
        pos += CHUNK_LEN;
    }
    let mut out = chunk_out(&data[pos..], chunk_ctr);
    while slen > 0 {
        slen -= 1;
        out = parent_out(stack[slen], out.cv_next());
    }
    out.root_32()
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OpfsPostError {
    InvalidLeafSize,
    InvalidPageSize,
    PageIndexOutOfRange,
    SiblingCountExceeded,
    MalformedProof,
    InvalidWireSubKind,
    InvalidWireMsgType,
    WirePayloadTooShort,
    WirePayloadTooLarge,
    WireChunkOutOfRange,
    WireDuplicateChunk,
    WireIncomplete,
    WireSessionMismatch,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PostAuditDecision {
    Verified {
        latency_us: u64,
        consecutive_epochs_ok: u32,
    },
    SlashedTimeoutTriggerLrcRepair {
        latency_us: u64,
    },
    SlashedInvalidProofTriggerLrcRepair,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OpfsPostChallenge {
    pub epoch: u64,
    pub peer_id: u32,
    pub deadline_us: u64,
    pub vrf_seed: [u8; 32],
    pub leaf_merkle_root: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpfsPostProof {
    pub epoch: u64,
    pub peer_id: u32,
    pub reported_latency_us: u64,
    pub page_hashes: [[u8; 32]; POST_CHALLENGE_PAGES],
    pub siblings: Vec<[u8; 32]>,
    pub binding_tag: [u8; 32],
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct OpfsPostTelemetry {
    pub challenges_passed: u32,
    pub challenges_failed: u32,
    pub last_latency_us: u32,
    pub slashed_peers: u32,
    pub consecutive_epochs_ok: u32,
    pub lrc_repairs_triggered: u32,
}

impl OpfsPostTelemetry {
    pub const fn to_cl12_suffix_words(&self) -> [i32; 6] {
        [
            self.challenges_passed as i32,
            self.challenges_failed as i32,
            self.last_latency_us as i32,
            self.slashed_peers as i32,
            self.consecutive_epochs_ok as i32,
            self.lrc_repairs_triggered as i32,
        ]
    }
}

pub fn hash_opfs_page(page_idx: usize, page_bytes: &[u8]) -> Result<[u8; 32], OpfsPostError> {
    if page_idx >= OPFS_PAGES_PER_LEAF {
        return Err(OpfsPostError::PageIndexOutOfRange);
    }
    if page_bytes.len() != OPFS_PAGE_BYTES {
        return Err(OpfsPostError::InvalidPageSize);
    }
    let mut buf = Vec::with_capacity(3 + OPFS_PAGE_BYTES);
    buf.push(0x10);
    buf.extend_from_slice(&(page_idx as u16).to_le_bytes());
    buf.extend_from_slice(page_bytes);
    Ok(blake3_256(&buf))
}

fn hash_leaf_commitment(page_idx: usize, page_hash: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 35];
    buf[0] = 0x10;
    buf[1..3].copy_from_slice(&(page_idx as u16).to_le_bytes());
    buf[3..35].copy_from_slice(page_hash);
    blake3_256(&buf)
}

fn hash_pad_leaf(pad_idx: usize) -> [u8; 32] {
    let mut buf = [0u8; 3];
    buf[0] = 0x12;
    buf[1..3].copy_from_slice(&(pad_idx as u16).to_le_bytes());
    blake3_256(&buf)
}

fn hash_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x11;
    buf[1..33].copy_from_slice(left);
    buf[33..65].copy_from_slice(right);
    blake3_256(&buf)
}

fn compute_pad_subtree_hash(level: usize, node_idx: usize) -> [u8; 32] {
    if level == 0 {
        return hash_pad_leaf(node_idx);
    }
    let left = compute_pad_subtree_hash(level - 1, node_idx * 2);
    let right = compute_pad_subtree_hash(level - 1, node_idx * 2 + 1);
    hash_node(&left, &right)
}

pub fn sample_post_page_indices(challenge: &OpfsPostChallenge) -> [u8; POST_CHALLENGE_PAGES] {
    let mut pool = [0u8; OPFS_PAGES_PER_LEAF];
    let mut i = 0usize;
    while i < OPFS_PAGES_PER_LEAF {
        pool[i] = i as u8;
        i += 1;
    }

    let mut seed_in = [0u8; 20 + 8 + 4 + 64 + 4];
    seed_in[0..20].copy_from_slice(b"pm:opfs:post-vrf:v1!");
    seed_in[20..28].copy_from_slice(&challenge.epoch.to_le_bytes());
    seed_in[28..32].copy_from_slice(&challenge.peer_id.to_le_bytes());
    seed_in[32..64].copy_from_slice(&challenge.vrf_seed);
    seed_in[64..96].copy_from_slice(&challenge.leaf_merkle_root);

    let mut selected = [0u8; POST_CHALLENGE_PAGES];
    let mut step = 0usize;
    while step < POST_CHALLENGE_PAGES {
        seed_in[96..100].copy_from_slice(&(step as u32).to_le_bytes());
        let h = blake3_256(&seed_in);
        let rnd = u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
        let remaining = (OPFS_PAGES_PER_LEAF - step) as u64;
        let pick = step + ((rnd % remaining) as usize);
        pool.swap(step, pick);
        selected[step] = pool[step];
        step += 1;
    }
    selected.sort_unstable();
    selected
}

fn compute_binding_tag(
    challenge: &OpfsPostChallenge,
    indices: &[u8; POST_CHALLENGE_PAGES],
    page_hashes: &[[u8; 32]; POST_CHALLENGE_PAGES],
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(20 + 8 + 4 + 64 + 16 + 512);
    buf.extend_from_slice(b"pm:opfs:post-tag:v1!");
    buf.extend_from_slice(&challenge.epoch.to_le_bytes());
    buf.extend_from_slice(&challenge.peer_id.to_le_bytes());
    buf.extend_from_slice(&challenge.vrf_seed);
    buf.extend_from_slice(&challenge.leaf_merkle_root);
    buf.extend_from_slice(indices);
    for h in page_hashes {
        buf.extend_from_slice(h);
    }
    blake3_256(&buf)
}

#[derive(Clone, Debug)]
pub struct OpfsLeafMerkleTree {
    page_hashes: [[u8; 32]; OPFS_PAGES_PER_LEAF],
    levels: Vec<Vec<[u8; 32]>>,
}

impl OpfsLeafMerkleTree {
    pub fn build_from_page_hashes(page_hashes: [[u8; 32]; OPFS_PAGES_PER_LEAF]) -> Self {
        let mut levels = Vec::with_capacity(OPFS_MERKLE_HEIGHT + 1);
        let mut l0 = Vec::with_capacity(OPFS_MERKLE_PADDED_LEAVES);
        for i in 0..OPFS_PAGES_PER_LEAF {
            l0.push(hash_leaf_commitment(i, &page_hashes[i]));
        }
        for i in OPFS_PAGES_PER_LEAF..OPFS_MERKLE_PADDED_LEAVES {
            l0.push(hash_pad_leaf(i));
        }
        levels.push(l0);
        for _ in 0..OPFS_MERKLE_HEIGHT {
            let prev = &levels[levels.len() - 1];
            let next_len = prev.len() / 2;
            let mut nxt = Vec::with_capacity(next_len);
            for i in 0..next_len {
                nxt.push(hash_node(&prev[2 * i], &prev[2 * i + 1]));
            }
            levels.push(nxt);
        }
        Self {
            page_hashes,
            levels,
        }
    }

    pub fn build_from_leaf_bytes(leaf_bytes: &[u8]) -> Result<Self, OpfsPostError> {
        if leaf_bytes.len() != OPFS_LEAF_BYTES {
            return Err(OpfsPostError::InvalidLeafSize);
        }
        let mut hashes = [[0u8; 32]; OPFS_PAGES_PER_LEAF];
        for i in 0..OPFS_PAGES_PER_LEAF {
            let start = i * OPFS_PAGE_BYTES;
            hashes[i] = hash_opfs_page(i, &leaf_bytes[start..start + OPFS_PAGE_BYTES])?;
        }
        Ok(Self::build_from_page_hashes(hashes))
    }

    pub fn root(&self) -> [u8; 32] {
        self.levels[OPFS_MERKLE_HEIGHT][0]
    }

    pub fn prove_challenge(
        &self,
        challenge: &OpfsPostChallenge,
        elapsed_us: u64,
    ) -> Result<OpfsPostProof, OpfsPostError> {
        let indices = sample_post_page_indices(challenge);
        let mut page_hashes = [[0u8; 32]; POST_CHALLENGE_PAGES];
        let mut known: Vec<usize> = Vec::with_capacity(POST_CHALLENGE_PAGES);
        for (slot, &idx_u8) in indices.iter().enumerate() {
            let idx = usize::from(idx_u8);
            page_hashes[slot] = self.page_hashes[idx];
            known.push(idx);
        }

        let mut siblings: Vec<[u8; 32]> = Vec::new();
        for lv in 0..OPFS_MERKLE_HEIGHT {
            let mut next_known = Vec::with_capacity(known.len());
            let mut i = 0usize;
            while i < known.len() {
                let idx = known[i];
                let sib = idx ^ 1;
                if i + 1 < known.len() && known[i + 1] == sib {
                    next_known.push(idx >> 1);
                    i += 2;
                } else {
                    let sib_start_leaf = sib << lv;
                    if sib_start_leaf < OPFS_PAGES_PER_LEAF {
                        siblings.push(self.levels[lv][sib]);
                    }
                    next_known.push(idx >> 1);
                    i += 1;
                }
            }
            known = next_known;
        }
        if siblings.len() > POST_MAX_SIBLINGS {
            return Err(OpfsPostError::SiblingCountExceeded);
        }

        let binding_tag = compute_binding_tag(challenge, &indices, &page_hashes);
        Ok(OpfsPostProof {
            epoch: challenge.epoch,
            peer_id: challenge.peer_id,
            reported_latency_us: elapsed_us,
            page_hashes,
            siblings,
            binding_tag,
        })
    }
}

pub fn verify_post_proof(
    challenge: &OpfsPostChallenge,
    proof: &OpfsPostProof,
    observed_latency_us: u64,
    prev_consecutive_ok: u32,
) -> PostAuditDecision {
    let deadline = challenge.deadline_us.min(POST_DEADLINE_US);
    if observed_latency_us > deadline || proof.reported_latency_us > deadline {
        return PostAuditDecision::SlashedTimeoutTriggerLrcRepair {
            latency_us: observed_latency_us,
        };
    }
    if proof.epoch != challenge.epoch
        || proof.peer_id != challenge.peer_id
        || proof.siblings.len() > POST_MAX_SIBLINGS
    {
        return PostAuditDecision::SlashedInvalidProofTriggerLrcRepair;
    }

    let indices = sample_post_page_indices(challenge);
    let expected_tag = compute_binding_tag(challenge, &indices, &proof.page_hashes);
    if proof.binding_tag != expected_tag {
        return PostAuditDecision::SlashedInvalidProofTriggerLrcRepair;
    }

    let mut cur: Vec<(usize, [u8; 32])> = Vec::with_capacity(POST_CHALLENGE_PAGES);
    for (slot, &idx_u8) in indices.iter().enumerate() {
        let idx = usize::from(idx_u8);
        cur.push((idx, hash_leaf_commitment(idx, &proof.page_hashes[slot])));
    }

    let mut sib_pos = 0usize;
    for lv in 0..OPFS_MERKLE_HEIGHT {
        let mut nxt: Vec<(usize, [u8; 32])> = Vec::with_capacity(cur.len());
        let mut i = 0usize;
        while i < cur.len() {
            let (idx, h) = cur[i];
            let sib = idx ^ 1;
            if i + 1 < cur.len() && cur[i + 1].0 == sib {
                if (idx & 1) != 0 {
                    return PostAuditDecision::SlashedInvalidProofTriggerLrcRepair;
                }
                nxt.push((idx >> 1, hash_node(&h, &cur[i + 1].1)));
                i += 2;
            } else {
                let sib_start_leaf = sib << lv;
                let sh = if sib_start_leaf >= OPFS_PAGES_PER_LEAF {
                    compute_pad_subtree_hash(lv, sib)
                } else {
                    if sib_pos >= proof.siblings.len() {
                        return PostAuditDecision::SlashedInvalidProofTriggerLrcRepair;
                    }
                    let s = proof.siblings[sib_pos];
                    sib_pos += 1;
                    s
                };
                let parent = if (idx & 1) == 0 {
                    hash_node(&h, &sh)
                } else {
                    hash_node(&sh, &h)
                };
                nxt.push((idx >> 1, parent));
                i += 1;
            }
        }
        cur = nxt;
    }

    if sib_pos != proof.siblings.len() || cur.len() != 1 || cur[0].1 != challenge.leaf_merkle_root {
        return PostAuditDecision::SlashedInvalidProofTriggerLrcRepair;
    }

    PostAuditDecision::Verified {
        latency_us: observed_latency_us,
        consecutive_epochs_ok: prev_consecutive_ok.saturating_add(1),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostWirePayload {
    pub wire_kind: u8,
    pub len: usize,
    pub data: [u8; MAX_WIRE_PAYLOAD_BYTES],
}

impl PostWirePayload {
    pub fn as_slice(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

pub fn encode_post_challenge(ch: &OpfsPostChallenge) -> PostWirePayload {
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    data[0] = WIRE_SUBKIND_OPFS_POST;
    data[1] = 0x01;
    data[2..6].copy_from_slice(&ch.peer_id.to_be_bytes());
    data[6..14].copy_from_slice(&ch.epoch.to_be_bytes());
    data[14..22].copy_from_slice(&ch.deadline_us.to_be_bytes());
    data[22..24].copy_from_slice(&(64u16).to_be_bytes());
    data[24..56].copy_from_slice(&ch.vrf_seed);
    data[56..88].copy_from_slice(&ch.leaf_merkle_root);
    PostWirePayload {
        wire_kind: WIRE_KIND_ZK_SUMCHECK,
        len: 88,
        data,
    }
}

pub fn decode_post_challenge(payload: &[u8]) -> Result<OpfsPostChallenge, OpfsPostError> {
    if payload.len() < 88 {
        return Err(OpfsPostError::WirePayloadTooShort);
    }
    if payload.len() > MAX_WIRE_PAYLOAD_BYTES {
        return Err(OpfsPostError::WirePayloadTooLarge);
    }
    if payload[0] != WIRE_SUBKIND_OPFS_POST {
        return Err(OpfsPostError::InvalidWireSubKind);
    }
    if payload[1] != 0x01 {
        return Err(OpfsPostError::InvalidWireMsgType);
    }
    let peer_id = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
    let epoch = u64::from_be_bytes([
        payload[6], payload[7], payload[8], payload[9],
        payload[10], payload[11], payload[12], payload[13],
    ]);
    let deadline_us = u64::from_be_bytes([
        payload[14], payload[15], payload[16], payload[17],
        payload[18], payload[19], payload[20], payload[21],
    ]);
    let mut vrf_seed = [0u8; 32];
    let mut leaf_merkle_root = [0u8; 32];
    vrf_seed.copy_from_slice(&payload[24..56]);
    leaf_merkle_root.copy_from_slice(&payload[56..88]);
    Ok(OpfsPostChallenge {
        epoch,
        peer_id,
        deadline_us,
        vrf_seed,
        leaf_merkle_root,
    })
}

pub fn serialize_post_proof(proof: &OpfsPostProof) -> Result<Vec<u8>, OpfsPostError> {
    if proof.siblings.len() > POST_MAX_SIBLINGS {
        return Err(OpfsPostError::SiblingCountExceeded);
    }
    let total = 8 + 4 + 8 + 2 + 32 + POST_CHALLENGE_PAGES * 32 + proof.siblings.len() * 32;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&proof.epoch.to_le_bytes());
    out.extend_from_slice(&proof.peer_id.to_le_bytes());
    out.extend_from_slice(&proof.reported_latency_us.to_le_bytes());
    out.extend_from_slice(&(proof.siblings.len() as u16).to_le_bytes());
    out.extend_from_slice(&proof.binding_tag);
    for h in &proof.page_hashes {
        out.extend_from_slice(h);
    }
    for s in &proof.siblings {
        out.extend_from_slice(s);
    }
    Ok(out)
}

pub fn deserialize_post_proof(bytes: &[u8]) -> Result<OpfsPostProof, OpfsPostError> {
    let min_len = 22 + 32 + POST_CHALLENGE_PAGES * 32;
    if bytes.len() < min_len {
        return Err(OpfsPostError::MalformedProof);
    }
    let epoch = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]);
    let peer_id = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let reported_latency_us = u64::from_le_bytes([
        bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18], bytes[19],
    ]);
    let sib_count = usize::from(u16::from_le_bytes([bytes[20], bytes[21]]));
    if sib_count > POST_MAX_SIBLINGS {
        return Err(OpfsPostError::SiblingCountExceeded);
    }
    let expected_len = min_len + sib_count * 32;
    if bytes.len() != expected_len {
        return Err(OpfsPostError::MalformedProof);
    }
    let mut binding_tag = [0u8; 32];
    binding_tag.copy_from_slice(&bytes[22..54]);
    let mut page_hashes = [[0u8; 32]; POST_CHALLENGE_PAGES];
    let mut off = 54usize;
    for slot in &mut page_hashes {
        slot.copy_from_slice(&bytes[off..off + 32]);
        off += 32;
    }
    let mut siblings = Vec::with_capacity(sib_count);
    for _ in 0..sib_count {
        let mut h = [0u8; 32];
        h.copy_from_slice(&bytes[off..off + 32]);
        siblings.push(h);
        off += 32;
    }
    Ok(OpfsPostProof {
        epoch,
        peer_id,
        reported_latency_us,
        page_hashes,
        siblings,
        binding_tag,
    })
}

pub fn chunk_post_proof(proof: &OpfsPostProof) -> Result<Vec<PostWirePayload>, OpfsPostError> {
    let raw = serialize_post_proof(proof)?;
    let total_chunks = raw.len().div_ceil(POST_WIRE_MAX_CHUNK_DATA);
    let mut frames = Vec::with_capacity(total_chunks);
    for idx in 0..total_chunks {
        let start = idx * POST_WIRE_MAX_CHUNK_DATA;
        let end = (start + POST_WIRE_MAX_CHUNK_DATA).min(raw.len());
        let clen = end - start;
        let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
        data[0] = WIRE_SUBKIND_OPFS_POST;
        data[1] = 0x02;
        data[2..6].copy_from_slice(&proof.peer_id.to_be_bytes());
        data[6..14].copy_from_slice(&proof.epoch.to_be_bytes());
        data[14..16].copy_from_slice(&(idx as u16).to_be_bytes());
        data[16..18].copy_from_slice(&(total_chunks as u16).to_be_bytes());
        data[18..20].copy_from_slice(&(clen as u16).to_be_bytes());
        data[20..24].copy_from_slice(&[0u8; 4]);
        data[POST_WIRE_SUBHEADER_BYTES..POST_WIRE_SUBHEADER_BYTES + clen]
            .copy_from_slice(&raw[start..end]);
        frames.push(PostWirePayload {
            wire_kind: WIRE_KIND_ZK_SUMCHECK,
            len: POST_WIRE_SUBHEADER_BYTES + clen,
            data,
        });
    }
    Ok(frames)
}

#[derive(Clone, Debug)]
pub struct PostProofReassembler {
    epoch: u64,
    peer_id: u32,
    total_chunks: Option<usize>,
    received: Vec<bool>,
    received_count: usize,
    chunks: Vec<Vec<u8>>,
}

impl PostProofReassembler {
    pub const fn new(epoch: u64, peer_id: u32) -> Self {
        Self {
            epoch,
            peer_id,
            total_chunks: None,
            received: Vec::new(),
            received_count: 0,
            chunks: Vec::new(),
        }
    }

    pub fn push_payload(&mut self, payload: &[u8]) -> Result<bool, OpfsPostError> {
        if payload.len() < POST_WIRE_SUBHEADER_BYTES {
            return Err(OpfsPostError::WirePayloadTooShort);
        }
        if payload.len() > MAX_WIRE_PAYLOAD_BYTES {
            return Err(OpfsPostError::WirePayloadTooLarge);
        }
        if payload[0] != WIRE_SUBKIND_OPFS_POST {
            return Err(OpfsPostError::InvalidWireSubKind);
        }
        if payload[1] != 0x02 {
            return Err(OpfsPostError::InvalidWireMsgType);
        }
        let peer_id = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
        let epoch = u64::from_be_bytes([
            payload[6], payload[7], payload[8], payload[9],
            payload[10], payload[11], payload[12], payload[13],
        ]);
        if peer_id != self.peer_id || epoch != self.epoch {
            return Err(OpfsPostError::WireSessionMismatch);
        }
        let idx = usize::from(u16::from_be_bytes([payload[14], payload[15]]));
        let total = usize::from(u16::from_be_bytes([payload[16], payload[17]]));
        let clen = usize::from(u16::from_be_bytes([payload[18], payload[19]]));
        if total == 0 || total > 4 || idx >= total || clen > POST_WIRE_MAX_CHUNK_DATA {
            return Err(OpfsPostError::WireChunkOutOfRange);
        }
        let body = payload
            .get(POST_WIRE_SUBHEADER_BYTES..POST_WIRE_SUBHEADER_BYTES + clen)
            .ok_or(OpfsPostError::WirePayloadTooShort)?;
        match self.total_chunks {
            None => {
                self.total_chunks = Some(total);
                self.received = vec![false; total];
                self.chunks = vec![Vec::new(); total];
            }
            Some(exp) => {
                if exp != total {
                    return Err(OpfsPostError::WireChunkOutOfRange);
                }
            }
        }
        if self.received[idx] {
            return Err(OpfsPostError::WireDuplicateChunk);
        }
        self.received[idx] = true;
        self.chunks[idx] = body.to_vec();
        self.received_count += 1;
        Ok(self.received_count == total)
    }

    pub fn finalize(self) -> Result<OpfsPostProof, OpfsPostError> {
        let total = self.total_chunks.ok_or(OpfsPostError::WireIncomplete)?;
        if self.received_count != total {
            return Err(OpfsPostError::WireIncomplete);
        }
        let mut raw = Vec::new();
        for c in &self.chunks {
            raw.extend_from_slice(c);
        }
        deserialize_post_proof(&raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opfs_post_vrf_16_of_70_roundtrip_and_tamper_detection() -> Result<(), OpfsPostError> {
        assert_eq!(OPFS_PAGES_PER_LEAF * OPFS_PAGE_BYTES, OPFS_LEAF_BYTES);
        assert_eq!(256 * MAX_WIRE_PAYLOAD_BYTES, OPFS_LEAF_BYTES);

        let mut page_hashes = [[0u8; 32]; OPFS_PAGES_PER_LEAF];
        for (i, slot) in page_hashes.iter_mut().enumerate() {
            *slot = blake3_256(&[i as u8; 64]);
        }
        let tree = OpfsLeafMerkleTree::build_from_page_hashes(page_hashes);
        let challenge = OpfsPostChallenge {
            epoch: 12,
            peer_id: 77,
            deadline_us: POST_DEADLINE_US,
            vrf_seed: blake3_256(b"pm:epoch12:vrf"),
            leaf_merkle_root: tree.root(),
        };

        let ch_wire = encode_post_challenge(&challenge);
        assert_eq!(ch_wire.wire_kind, WIRE_KIND_ZK_SUMCHECK);
        assert!(ch_wire.len <= MAX_WIRE_PAYLOAD_BYTES);
        assert_eq!(decode_post_challenge(ch_wire.as_slice())?, challenge);

        let indices = sample_post_page_indices(&challenge);
        for i in 0..POST_CHALLENGE_PAGES {
            assert!(usize::from(indices[i]) < OPFS_PAGES_PER_LEAF);
            if i + 1 < POST_CHALLENGE_PAGES {
                assert!(indices[i] < indices[i + 1]);
            }
        }

        let proof = tree.prove_challenge(&challenge, 6_400)?;
        let frames = chunk_post_proof(&proof)?;
        assert!(frames.len() <= 3);
        let mut reasm = PostProofReassembler::new(challenge.epoch, challenge.peer_id);
        let mut done = false;
        for f in &frames {
            assert_eq!(f.wire_kind, WIRE_KIND_ZK_SUMCHECK);
            assert!(f.len <= MAX_WIRE_PAYLOAD_BYTES);
            done = reasm.push_payload(f.as_slice())?;
        }
        assert!(done);
        let decoded = reasm.finalize()?;
        assert_eq!(decoded, proof);

        assert_eq!(
            verify_post_proof(&challenge, &decoded, 7_100, 4),
            PostAuditDecision::Verified {
                latency_us: 7_100,
                consecutive_epochs_ok: 5,
            }
        );

        assert_eq!(
            verify_post_proof(&challenge, &decoded, 100_001, 4),
            PostAuditDecision::SlashedTimeoutTriggerLrcRepair {
                latency_us: 100_001,
            }
        );

        let mut tampered = decoded;
        tampered.page_hashes[0][0] ^= 0x01;
        assert_eq!(
            verify_post_proof(&challenge, &tampered, 7_100, 4),
            PostAuditDecision::SlashedInvalidProofTriggerLrcRepair
        );
        Ok(())
    }
}
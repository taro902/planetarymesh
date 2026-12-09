pub const BLAKE3_DIGEST_BYTES: usize = 32;
pub const DAG_ARITY: usize = 64;
pub const DAG_INTERNAL_NODE_BYTES: usize = 4_096;
pub const DAG_NODE_MAGIC: u32 = 0x504D_4447;
pub const DAG_NODE_VERSION: u16 = 1;
pub const DAG_MAX_DEPTH: usize = 8;

const BLAKE3_BLOCK_LEN: usize = 64;
const BLAKE3_CHUNK_LEN: usize = 1_024;
const CHUNK_START: u32 = 1 << 0;
const CHUNK_END: u32 = 1 << 1;
const PARENT: u32 = 1 << 2;
const ROOT: u32 = 1 << 3;

const BLAKE3_IV: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];

const MSG_PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DagError {
    EmptyChildren,
    TooManyChildren(usize),
    InvalidNodeMagic(u32),
    UnsupportedNodeVersion(u16),
    DigestMismatch,
    InvalidChildIndex { index: usize, count: usize },
    ProofDepthExceeded,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DagChildMeta {
    pub byte_len: u64,
    pub opfs_page_offset: u64,
    pub flags: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DagInternalNode {
    pub magic: u32,
    pub version: u16,
    pub level: u8,
    pub child_count: u8,
    pub subtree_chunk_count: u64,
    pub subtree_byte_len: u64,
    pub epoch: u64,
    pub node_digest: [u8; BLAKE3_DIGEST_BYTES],
    pub child_digests: [[u8; BLAKE3_DIGEST_BYTES]; DAG_ARITY],
    pub child_meta: [DagChildMeta; DAG_ARITY],
}

impl DagInternalNode {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            magic: DAG_NODE_MAGIC,
            version: DAG_NODE_VERSION,
            level: 0,
            child_count: 0,
            subtree_chunk_count: 0,
            subtree_byte_len: 0,
            epoch: 0,
            node_digest: [0; BLAKE3_DIGEST_BYTES],
            child_digests: [[0; BLAKE3_DIGEST_BYTES]; DAG_ARITY],
            child_meta: [DagChildMeta {
                byte_len: 0,
                opfs_page_offset: 0,
                flags: 0,
            }; DAG_ARITY],
        }
    }

    #[must_use]
    pub fn build(
        level: u8,
        epoch: u64,
        subtree_chunk_count: u64,
        child_digests: &[[u8; BLAKE3_DIGEST_BYTES]],
        child_meta: &[DagChildMeta],
    ) -> Result<Self, DagError> {
        if child_digests.is_empty() {
            return Err(DagError::EmptyChildren);
        }
        if child_digests.len() > DAG_ARITY || child_digests.len() != child_meta.len() {
            return Err(DagError::TooManyChildren(child_digests.len()));
        }

        let mut node = Self::zeroed();
        node.level = level;
        node.child_count = child_digests.len() as u8;
        node.subtree_chunk_count = subtree_chunk_count;
        node.epoch = epoch;

        let mut total_bytes: u64 = 0;
        let mut i = 0;
        while i < child_digests.len() {
            node.child_digests[i] = child_digests[i];
            node.child_meta[i] = child_meta[i];
            total_bytes = total_bytes.saturating_add(child_meta[i].byte_len);
            i += 1;
        }
        node.subtree_byte_len = total_bytes;
        node.node_digest = node.compute_canonical_digest();
        Ok(node)
    }

    #[must_use]
    pub fn compute_canonical_digest(&self) -> [u8; BLAKE3_DIGEST_BYTES] {
        let mut h = Blake3Hasher::new();
        h.update(&self.magic.to_le_bytes());
        h.update(&self.version.to_le_bytes());
        h.update(&[self.level, self.child_count]);
        h.update(&self.subtree_chunk_count.to_le_bytes());
        h.update(&self.subtree_byte_len.to_le_bytes());
        h.update(&self.epoch.to_le_bytes());
        let count = (self.child_count as usize).min(DAG_ARITY);
        let mut i = 0;
        while i < count {
            h.update(&self.child_digests[i]);
            h.update(&self.child_meta[i].byte_len.to_le_bytes());
            h.update(&self.child_meta[i].opfs_page_offset.to_le_bytes());
            h.update(&self.child_meta[i].flags.to_le_bytes());
            i += 1;
        }
        h.finalize()
    }

    #[must_use]
    pub fn verify_integrity(&self) -> Result<(), DagError> {
        if self.magic != DAG_NODE_MAGIC {
            return Err(DagError::InvalidNodeMagic(self.magic));
        }
        if self.version != DAG_NODE_VERSION {
            return Err(DagError::UnsupportedNodeVersion(self.version));
        }
        if self.child_count == 0 || (self.child_count as usize) > DAG_ARITY {
            return Err(DagError::TooManyChildren(self.child_count as usize));
        }
        if self.compute_canonical_digest() != self.node_digest {
            return Err(DagError::DigestMismatch);
        }
        Ok(())
    }

    #[must_use]
    pub fn to_page_bytes(&self) -> [u8; DAG_INTERNAL_NODE_BYTES] {
        let mut out = [0u8; DAG_INTERNAL_NODE_BYTES];
        out[0..4].copy_from_slice(&self.magic.to_le_bytes());
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6] = self.level;
        out[7] = self.child_count;
        out[8..16].copy_from_slice(&self.subtree_chunk_count.to_le_bytes());
        out[16..24].copy_from_slice(&self.subtree_byte_len.to_le_bytes());
        out[24..32].copy_from_slice(&self.epoch.to_le_bytes());
        out[32..64].copy_from_slice(&self.node_digest);

        let mut i = 0;
        while i < DAG_ARITY {
            let d_base = 64 + i * BLAKE3_DIGEST_BYTES;
            out[d_base..d_base + BLAKE3_DIGEST_BYTES].copy_from_slice(&self.child_digests[i]);
            let m_base = 2_112 + i * 24;
            out[m_base..m_base + 8].copy_from_slice(&self.child_meta[i].byte_len.to_le_bytes());
            out[m_base + 8..m_base + 16]
                .copy_from_slice(&self.child_meta[i].opfs_page_offset.to_le_bytes());
            out[m_base + 16..m_base + 24]
                .copy_from_slice(&self.child_meta[i].flags.to_le_bytes());
            i += 1;
        }
        out
    }

    #[must_use]
    pub fn from_page_bytes(bytes: &[u8; DAG_INTERNAL_NODE_BYTES]) -> Result<Self, DagError> {
        let mut node = Self::zeroed();
        node.magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        node.version = u16::from_le_bytes([bytes[4], bytes[5]]);
        node.level = bytes[6];
        node.child_count = bytes[7];
        node.subtree_chunk_count = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        node.subtree_byte_len = u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        node.epoch = u64::from_le_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
        ]);
        node.node_digest.copy_from_slice(&bytes[32..64]);

        let mut i = 0;
        while i < DAG_ARITY {
            let d_base = 64 + i * BLAKE3_DIGEST_BYTES;
            node.child_digests[i].copy_from_slice(&bytes[d_base..d_base + BLAKE3_DIGEST_BYTES]);
            let m_base = 2_112 + i * 24;
            node.child_meta[i] = DagChildMeta {
                byte_len: u64::from_le_bytes([
                    bytes[m_base],
                    bytes[m_base + 1],
                    bytes[m_base + 2],
                    bytes[m_base + 3],
                    bytes[m_base + 4],
                    bytes[m_base + 5],
                    bytes[m_base + 6],
                    bytes[m_base + 7],
                ]),
                opfs_page_offset: u64::from_le_bytes([
                    bytes[m_base + 8],
                    bytes[m_base + 9],
                    bytes[m_base + 10],
                    bytes[m_base + 11],
                    bytes[m_base + 12],
                    bytes[m_base + 13],
                    bytes[m_base + 14],
                    bytes[m_base + 15],
                ]),
                flags: u64::from_le_bytes([
                    bytes[m_base + 16],
                    bytes[m_base + 17],
                    bytes[m_base + 18],
                    bytes[m_base + 19],
                    bytes[m_base + 20],
                    bytes[m_base + 21],
                    bytes[m_base + 22],
                    bytes[m_base + 23],
                ]),
            };
            i += 1;
        }
        node.verify_integrity()?;
        Ok(node)
    }
}

impl Default for DagInternalNode {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DagInclusionProof {
    pub leaf_digest: [u8; BLAKE3_DIGEST_BYTES],
    pub child_index: u8,
    pub parent_node_digest: [u8; BLAKE3_DIGEST_BYTES],
}

impl DagInclusionProof {
    #[must_use]
    pub fn verify_against_parent(&self, parent: &DagInternalNode) -> Result<(), DagError> {
        parent.verify_integrity()?;
        if parent.node_digest != self.parent_node_digest {
            return Err(DagError::DigestMismatch);
        }
        let idx = self.child_index as usize;
        let count = parent.child_count as usize;
        if idx >= count {
            return Err(DagError::InvalidChildIndex { index: idx, count });
        }
        if parent.child_digests[idx] != self.leaf_digest {
            return Err(DagError::DigestMismatch);
        }
        Ok(())
    }
}

#[inline]
const fn g_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

const fn compress(
    cv: &[u32; 8],
    block_words: &[u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
) -> [u32; 16] {
    let mut state = [
        cv[0],
        cv[1],
        cv[2],
        cv[3],
        cv[4],
        cv[5],
        cv[6],
        cv[7],
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut m = *block_words;
    let mut r = 0;
    while r < 7 {
        g_round(&mut state, 0, 4, 8, 12, m[0], m[1]);
        g_round(&mut state, 1, 5, 9, 13, m[2], m[3]);
        g_round(&mut state, 2, 6, 10, 14, m[4], m[5]);
        g_round(&mut state, 3, 7, 11, 15, m[6], m[7]);
        g_round(&mut state, 0, 5, 10, 15, m[8], m[9]);
        g_round(&mut state, 1, 6, 11, 12, m[10], m[11]);
        g_round(&mut state, 2, 7, 8, 13, m[12], m[13]);
        g_round(&mut state, 3, 4, 9, 14, m[14], m[15]);
        if r < 6 {
            let mut permuted = [0u32; 16];
            let mut i = 0;
            while i < 16 {
                permuted[i] = m[MSG_PERM[i]];
                i += 1;
            }
            m = permuted;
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

const fn words_from_block(block: &[u8; BLAKE3_BLOCK_LEN]) -> [u32; 16] {
    let mut out = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        let base = i * 4;
        out[i] = u32::from_le_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
        ]);
        i += 1;
    }
    out
}

const fn first_8(s: &[u32; 16]) -> [u32; 8] {
    [s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]
}

#[derive(Clone, Copy)]
struct Blake3Output {
    input_cv: [u32; 8],
    block_words: [u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
}

impl Blake3Output {
    fn chaining_value(&self) -> [u32; 8] {
        first_8(&compress(
            &self.input_cv,
            &self.block_words,
            self.counter,
            self.block_len,
            self.flags,
        ))
    }

    fn root_hash_32(&self) -> [u8; BLAKE3_DIGEST_BYTES] {
        let words = compress(
            &self.input_cv,
            &self.block_words,
            0,
            self.block_len,
            self.flags | ROOT,
        );
        let mut out = [0u8; BLAKE3_DIGEST_BYTES];
        let mut i = 0;
        while i < 8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
            i += 1;
        }
        out
    }
}

struct ChunkState {
    cv: [u32; 8],
    chunk_counter: u64,
    block: [u8; BLAKE3_BLOCK_LEN],
    block_len: usize,
    blocks_compressed: usize,
}

impl ChunkState {
    fn new(chunk_counter: u64) -> Self {
        Self {
            cv: BLAKE3_IV,
            chunk_counter,
            block: [0; BLAKE3_BLOCK_LEN],
            block_len: 0,
            blocks_compressed: 0,
        }
    }

    fn len(&self) -> usize {
        self.blocks_compressed * BLAKE3_BLOCK_LEN + self.block_len
    }

    fn start_flag(&self) -> u32 {
        if self.blocks_compressed == 0 {
            CHUNK_START
        } else {
            0
        }
    }

    fn update(&mut self, input: &[u8]) {
        let mut pos = 0;
        while pos < input.len() {
            if self.block_len == BLAKE3_BLOCK_LEN {
                let bw = words_from_block(&self.block);
                self.cv = first_8(&compress(
                    &self.cv,
                    &bw,
                    self.chunk_counter,
                    BLAKE3_BLOCK_LEN as u32,
                    self.start_flag(),
                ));
                self.blocks_compressed += 1;
                self.block = [0; BLAKE3_BLOCK_LEN];
                self.block_len = 0;
            }
            let take = (BLAKE3_BLOCK_LEN - self.block_len).min(input.len() - pos);
            self.block[self.block_len..self.block_len + take]
                .copy_from_slice(&input[pos..pos + take]);
            self.block_len += take;
            pos += take;
        }
    }

    fn output(&self) -> Blake3Output {
        Blake3Output {
            input_cv: self.cv,
            block_words: words_from_block(&self.block),
            counter: self.chunk_counter,
            block_len: self.block_len as u32,
            flags: self.start_flag() | CHUNK_END,
        }
    }
}

fn parent_output(left: [u32; 8], right: [u32; 8]) -> Blake3Output {
    let mut bw = [0u32; 16];
    let mut i = 0;
    while i < 8 {
        bw[i] = left[i];
        bw[8 + i] = right[i];
        i += 1;
    }
    Blake3Output {
        input_cv: BLAKE3_IV,
        block_words: bw,
        counter: 0,
        block_len: BLAKE3_BLOCK_LEN as u32,
        flags: PARENT,
    }
}

pub struct Blake3Hasher {
    chunk: ChunkState,
    cv_stack: [[u32; 8]; 54],
    cv_stack_len: usize,
}

impl Blake3Hasher {
    #[must_use]
    pub fn new() -> Self {
        Self {
            chunk: ChunkState::new(0),
            cv_stack: [[0; 8]; 54],
            cv_stack_len: 0,
        }
    }

    fn push_cv(&mut self, mut cv: [u32; 8], mut total_chunks: u64) {
        while (total_chunks & 1) == 0 {
            self.cv_stack_len -= 1;
            let left = self.cv_stack[self.cv_stack_len];
            cv = parent_output(left, cv).chaining_value();
            total_chunks >>= 1;
        }
        self.cv_stack[self.cv_stack_len] = cv;
        self.cv_stack_len += 1;
    }

    pub fn update(&mut self, input: &[u8]) {
        let mut pos = 0;
        while pos < input.len() {
            if self.chunk.len() == BLAKE3_CHUNK_LEN {
                let cv = self.chunk.output().chaining_value();
                let next_total = self.chunk.chunk_counter + 1;
                self.push_cv(cv, next_total);
                self.chunk = ChunkState::new(next_total);
            }
            let take = (BLAKE3_CHUNK_LEN - self.chunk.len()).min(input.len() - pos);
            self.chunk.update(&input[pos..pos + take]);
            pos += take;
        }
    }

    #[must_use]
    pub fn finalize(&self) -> [u8; BLAKE3_DIGEST_BYTES] {
        let mut out = self.chunk.output();
        let mut idx = self.cv_stack_len;
        while idx > 0 {
            idx -= 1;
            out = parent_output(self.cv_stack[idx], out.chaining_value());
        }
        out.root_hash_32()
    }
}

impl Default for Blake3Hasher {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
pub fn blake3_hash_256(data: &[u8]) -> [u8; BLAKE3_DIGEST_BYTES] {
    let mut h = Blake3Hasher::new();
    h.update(data);
    h.finalize()
}

#[must_use]
pub fn blake3_hash_leaf_chunk(chunk_index: u64, chunk_bytes: &[u8]) -> [u8; BLAKE3_DIGEST_BYTES] {
    let mut h = Blake3Hasher::new();
    h.update(b"PM-OPFS-LEAF-280KIB");
    h.update(&chunk_index.to_le_bytes());
    h.update(&(chunk_bytes.len() as u64).to_le_bytes());
    h.update(chunk_bytes);
    h.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_official_empty_and_arity64_node_roundtrip() {
        let exp_empty: [u8; 32] = [
            0xaf, 0x13, 0x49, 0xb9, 0xf5, 0xf9, 0xa1, 0xa6,
            0xa0, 0x40, 0x4d, 0xea, 0x36, 0xdc, 0xc9, 0x49,
            0x9b, 0xcb, 0x25, 0xc9, 0xad, 0xc1, 0x12, 0xb7,
            0xcc, 0x9a, 0x93, 0xca, 0xe4, 0x1f, 0x32, 0x62,
        ];
        assert_eq!(blake3_hash_256(&[]), exp_empty);

        let d0 = blake3_hash_leaf_chunk(0, b"leaf-zero");
        let d1 = blake3_hash_leaf_chunk(1, b"leaf-one");
        let meta = [
            DagChildMeta {
                byte_len: 286_720,
                opfs_page_offset: 0,
                flags: 0,
            },
            DagChildMeta {
                byte_len: 286_720,
                opfs_page_offset: 70,
                flags: 0,
            },
        ];
        let Ok(node) = DagInternalNode::build(0, 77, 2, &[d0, d1], &meta) else {
            assert_eq!(0, 1);
            return;
        };
        let page = node.to_page_bytes();
        let Ok(restored) = DagInternalNode::from_page_bytes(&page) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(restored, node);

        let proof = DagInclusionProof {
            leaf_digest: d1,
            child_index: 1,
            parent_node_digest: node.node_digest,
        };
        assert_eq!(proof.verify_against_parent(&restored), Ok(()));
    }
}
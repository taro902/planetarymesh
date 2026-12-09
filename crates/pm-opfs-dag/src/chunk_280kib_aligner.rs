use pm_abi::{SAB_PAGE_SIZE, WIRE_MAX_PAYLOAD_BYTES};

pub const OPFS_PAGE_BYTES: usize = SAB_PAGE_SIZE;
pub const OPFS_WIRE_PAYLOAD_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES;
pub const OPFS_LEAF_PAGES: usize = 70;
pub const OPFS_LEAF_WIRE_SYMBOLS: usize = 256;
pub const OPFS_LEAF_BYTES: usize = 286_720;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChunkAlignError {
    ZeroObjectLength,
    ArithmeticOverflow,
    SymbolIndexOutOfRange { symbol_idx: usize, max: usize },
    PageIndexOutOfRange { page_idx: usize, max: usize },
    InvalidLeafByteLength { actual: usize, expected: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkPlan {
    pub logical_bytes: u64,
    pub chunk_count: u64,
    pub total_padded_bytes: u64,
    pub total_pages: u64,
    pub total_wire_symbols: u64,
    pub tail_valid_bytes: usize,
    pub tail_padding_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkSliceRange {
    pub start: usize,
    pub len: usize,
}

impl ChunkSliceRange {
    #[must_use]
    pub const fn end_exclusive(self) -> usize {
        self.start + self.len
    }
}

#[must_use]
pub const fn validate_leaf_dual_alignment(byte_len: usize) -> Result<(), ChunkAlignError> {
    if byte_len != OPFS_LEAF_BYTES {
        return Err(ChunkAlignError::InvalidLeafByteLength {
            actual: byte_len,
            expected: OPFS_LEAF_BYTES,
        });
    }
    if !byte_len.is_multiple_of(OPFS_PAGE_BYTES) || !byte_len.is_multiple_of(OPFS_WIRE_PAYLOAD_BYTES) {
        return Err(ChunkAlignError::InvalidLeafByteLength {
            actual: byte_len,
            expected: OPFS_LEAF_BYTES,
        });
    }
    Ok(())
}

#[must_use]
pub const fn chunk_byte_offset(chunk_index: u64) -> Result<u64, ChunkAlignError> {
    match chunk_index.checked_mul(OPFS_LEAF_BYTES as u64) {
        Some(off) => Ok(off),
        None => Err(ChunkAlignError::ArithmeticOverflow),
    }
}

#[must_use]
pub const fn chunk_page_offset(chunk_index: u64) -> Result<u64, ChunkAlignError> {
    match chunk_index.checked_mul(OPFS_LEAF_PAGES as u64) {
        Some(page) => Ok(page),
        None => Err(ChunkAlignError::ArithmeticOverflow),
    }
}

#[must_use]
pub const fn chunk_symbol_range(symbol_idx: usize) -> Result<ChunkSliceRange, ChunkAlignError> {
    if symbol_idx >= OPFS_LEAF_WIRE_SYMBOLS {
        return Err(ChunkAlignError::SymbolIndexOutOfRange {
            symbol_idx,
            max: OPFS_LEAF_WIRE_SYMBOLS,
        });
    }
    Ok(ChunkSliceRange {
        start: symbol_idx * OPFS_WIRE_PAYLOAD_BYTES,
        len: OPFS_WIRE_PAYLOAD_BYTES,
    })
}

#[must_use]
pub const fn page_range_in_chunk(page_idx: usize) -> Result<ChunkSliceRange, ChunkAlignError> {
    if page_idx >= OPFS_LEAF_PAGES {
        return Err(ChunkAlignError::PageIndexOutOfRange {
            page_idx,
            max: OPFS_LEAF_PAGES,
        });
    }
    Ok(ChunkSliceRange {
        start: page_idx * OPFS_PAGE_BYTES,
        len: OPFS_PAGE_BYTES,
    })
}

#[must_use]
pub const fn plan_object_chunks(logical_bytes: u64) -> Result<ChunkPlan, ChunkAlignError> {
    if logical_bytes == 0 {
        return Err(ChunkAlignError::ZeroObjectLength);
    }
    let leaf = OPFS_LEAF_BYTES as u64;
    let chunk_count = logical_bytes.div_ceil(leaf);
    let Some(total_padded_bytes) = chunk_count.checked_mul(leaf) else {
        return Err(ChunkAlignError::ArithmeticOverflow);
    };
    let Some(total_pages) = chunk_count.checked_mul(OPFS_LEAF_PAGES as u64) else {
        return Err(ChunkAlignError::ArithmeticOverflow);
    };
    let Some(total_wire_symbols) = chunk_count.checked_mul(OPFS_LEAF_WIRE_SYMBOLS as u64) else {
        return Err(ChunkAlignError::ArithmeticOverflow);
    };
    let rem = (logical_bytes % leaf) as usize;
    let tail_valid_bytes = if rem == 0 { OPFS_LEAF_BYTES } else { rem };
    let tail_padding_bytes = OPFS_LEAF_BYTES - tail_valid_bytes;

    Ok(ChunkPlan {
        logical_bytes,
        chunk_count,
        total_padded_bytes,
        total_pages,
        total_wire_symbols,
        tail_valid_bytes,
        tail_padding_bytes,
    })
}

const _: () = {
    assert!(OPFS_LEAF_BYTES == 286_720);
    assert!(OPFS_LEAF_BYTES == OPFS_LEAF_PAGES * OPFS_PAGE_BYTES);
    assert!(OPFS_LEAF_BYTES == OPFS_LEAF_WIRE_SYMBOLS * OPFS_WIRE_PAYLOAD_BYTES);
    assert!(OPFS_LEAF_BYTES.is_multiple_of(4_096));
    assert!(OPFS_LEAF_BYTES.is_multiple_of(1_120));
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_alignment_and_object_chunking_plan() {
        assert_eq!(validate_leaf_dual_alignment(OPFS_LEAF_BYTES), Ok(()));
        assert_eq!(chunk_byte_offset(3), Ok(3 * 286_720));
        assert_eq!(chunk_page_offset(3), Ok(210));

        let Ok(plan) = plan_object_chunks(600_000) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.chunk_count, 3);
        assert_eq!(plan.total_padded_bytes, 3 * 286_720);
        assert_eq!(plan.total_pages, 210);
        assert_eq!(plan.total_wire_symbols, 768);
        assert_eq!(plan.tail_valid_bytes, 600_000 - 2 * 286_720);
        assert_eq!(plan.tail_valid_bytes + plan.tail_padding_bytes, OPFS_LEAF_BYTES);
    }
}
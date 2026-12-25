use crate::blake3_arity64_dag::{BLAKE3_DIGEST_BYTES, blake3_hash_256};
use crate::chunk_280kib_aligner::{OPFS_LEAF_BYTES, OPFS_LEAF_PAGES, OPFS_PAGE_BYTES};

pub const SUPERBLOCK_MAGIC: u32 = 0x504D_5342;
pub const SUPERBLOCK_VERSION: u32 = 1;
pub const SUPERBLOCK_SLOT_A_PAGE: u64 = 0;
pub const SUPERBLOCK_SLOT_B_PAGE: u64 = 1;
pub const FIRST_DATA_PAGE: u64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageIoError {
    MisalignedOffset(u64),
    MisalignedLength(usize),
    OutOfBoundsPage { page_index: u64, capacity_pages: u64 },
    InvalidSuperblock,
    BackendFailure,
}

pub trait SyncPageBackend {
    fn capacity_pages(&self) -> u64;
    fn read_page(&self, page_index: u64, dst: &mut [u8; OPFS_PAGE_BYTES]) -> Result<(), PageIoError>;
    fn write_page(&mut self, page_index: u64, src: &[u8; OPFS_PAGE_BYTES]) -> Result<(), PageIoError>;
    fn flush(&mut self) -> Result<(), PageIoError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSuperblock {
    pub magic: u32,
    pub version: u32,
    pub generation: u64,
    pub root_dag_digest: [u8; BLAKE3_DIGEST_BYTES],
    pub total_chunks: u64,
    pub checksum: [u8; BLAKE3_DIGEST_BYTES],
}

impl PageSuperblock {
    #[must_use]
    pub fn new(generation: u64, root_dag_digest: [u8; BLAKE3_DIGEST_BYTES], total_chunks: u64) -> Self {
        let mut sb = Self {
            magic: SUPERBLOCK_MAGIC,
            version: SUPERBLOCK_VERSION,
            generation,
            root_dag_digest,
            total_chunks,
            checksum: [0; BLAKE3_DIGEST_BYTES],
        };
        sb.checksum = sb.compute_checksum();
        sb
    }

    #[must_use]
    pub fn compute_checksum(&self) -> [u8; BLAKE3_DIGEST_BYTES] {
        let mut body = [0u8; 56];
        body[0..4].copy_from_slice(&self.magic.to_le_bytes());
        body[4..8].copy_from_slice(&self.version.to_le_bytes());
        body[8..16].copy_from_slice(&self.generation.to_le_bytes());
        body[16..48].copy_from_slice(&self.root_dag_digest);
        body[48..56].copy_from_slice(&self.total_chunks.to_le_bytes());
        blake3_hash_256(&body)
    }

    #[must_use]
    pub fn to_page_bytes(&self) -> [u8; OPFS_PAGE_BYTES] {
        let mut page = [0u8; OPFS_PAGE_BYTES];
        page[0..4].copy_from_slice(&self.magic.to_le_bytes());
        page[4..8].copy_from_slice(&self.version.to_le_bytes());
        page[8..16].copy_from_slice(&self.generation.to_le_bytes());
        page[16..48].copy_from_slice(&self.root_dag_digest);
        page[48..56].copy_from_slice(&self.total_chunks.to_le_bytes());
        page[56..88].copy_from_slice(&self.checksum);
        page
    }

    #[must_use]
    pub fn from_page_bytes(page: &[u8; OPFS_PAGE_BYTES]) -> Result<Self, PageIoError> {
        let magic = u32::from_le_bytes([page[0], page[1], page[2], page[3]]);
        let version = u32::from_le_bytes([page[4], page[5], page[6], page[7]]);
        if magic != SUPERBLOCK_MAGIC || version != SUPERBLOCK_VERSION {
            return Err(PageIoError::InvalidSuperblock);
        }
        let generation = u64::from_le_bytes([
            page[8], page[9], page[10], page[11], page[12], page[13], page[14], page[15],
        ]);
        let mut root_dag_digest = [0u8; BLAKE3_DIGEST_BYTES];
        root_dag_digest.copy_from_slice(&page[16..48]);
        let total_chunks = u64::from_le_bytes([
            page[48], page[49], page[50], page[51], page[52], page[53], page[54], page[55],
        ]);
        let mut checksum = [0u8; BLAKE3_DIGEST_BYTES];
        checksum.copy_from_slice(&page[56..88]);
        let sb = Self {
            magic,
            version,
            generation,
            root_dag_digest,
            total_chunks,
            checksum,
        };
        if sb.compute_checksum() != checksum {
            return Err(PageIoError::InvalidSuperblock);
        }
        Ok(sb)
    }
}

pub struct SyncPageIoManager<B: SyncPageBackend> {
    backend: B,
    committed_generation: u64,
}

impl<B: SyncPageBackend> SyncPageIoManager<B> {
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            committed_generation: 0,
        }
    }

    #[must_use]
    pub fn recover_latest_superblock(&mut self) -> Result<PageSuperblock, PageIoError> {
        let mut buf_a = [0u8; OPFS_PAGE_BYTES];
        let mut buf_b = [0u8; OPFS_PAGE_BYTES];
        let sb_a = self
            .backend
            .read_page(SUPERBLOCK_SLOT_A_PAGE, &mut buf_a)
            .and_then(|()| PageSuperblock::from_page_bytes(&buf_a))
            .ok();
        let sb_b = self
            .backend
            .read_page(SUPERBLOCK_SLOT_B_PAGE, &mut buf_b)
            .and_then(|()| PageSuperblock::from_page_bytes(&buf_b))
            .ok();

        let winner = match (sb_a, sb_b) {
            (Some(a), Some(b)) => {
                if b.generation > a.generation {
                    b
                } else {
                    a
                }
            }
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return Err(PageIoError::InvalidSuperblock),
        };
        self.committed_generation = winner.generation;
        Ok(winner)
    }

    #[must_use]
    pub fn commit_superblock(
        &mut self,
        root_dag_digest: [u8; BLAKE3_DIGEST_BYTES],
        total_chunks: u64,
    ) -> Result<PageSuperblock, PageIoError> {
        let next_gen = self
            .committed_generation
            .checked_add(1)
            .ok_or(PageIoError::BackendFailure)?;
        let sb = PageSuperblock::new(next_gen, root_dag_digest, total_chunks);
        let slot_page = if (next_gen & 1) == 1 {
            SUPERBLOCK_SLOT_A_PAGE
        } else {
            SUPERBLOCK_SLOT_B_PAGE
        };
        let bytes = sb.to_page_bytes();
        self.backend.write_page(slot_page, &bytes)?;
        self.backend.flush()?;
        self.committed_generation = next_gen;
        Ok(sb)
    }

    #[must_use]
    pub fn write_leaf_280kib(
        &mut self,
        leaf_index: u64,
        leaf_data: &[u8],
    ) -> Result<(), PageIoError> {
        if leaf_data.len() != OPFS_LEAF_BYTES {
            return Err(PageIoError::MisalignedLength(leaf_data.len()));
        }
        let capacity_pages = self.backend.capacity_pages();
        let start_page = leaf_index
            .checked_mul(OPFS_LEAF_PAGES as u64)
            .and_then(|off| FIRST_DATA_PAGE.checked_add(off))
            .ok_or(PageIoError::OutOfBoundsPage {
                page_index: u64::MAX,
                capacity_pages,
            })?;
        let end_page = start_page
            .checked_add((OPFS_LEAF_PAGES - 1) as u64)
            .ok_or(PageIoError::OutOfBoundsPage {
                page_index: u64::MAX,
                capacity_pages,
            })?;
        if end_page >= capacity_pages {
            return Err(PageIoError::OutOfBoundsPage {
                page_index: end_page,
                capacity_pages,
            });
        }
        let mut p = 0usize;
        while p < OPFS_LEAF_PAGES {
            let mut page_buf = [0u8; OPFS_PAGE_BYTES];
            let off = p * OPFS_PAGE_BYTES;
            page_buf.copy_from_slice(&leaf_data[off..off + OPFS_PAGE_BYTES]);
            self.backend.write_page(start_page + (p as u64), &page_buf)?;
            p += 1;
        }
        Ok(())
    }

    #[must_use]
    pub fn read_leaf_280kib(
        &self,
        leaf_index: u64,
        leaf_out: &mut [u8],
    ) -> Result<(), PageIoError> {
        if leaf_out.len() != OPFS_LEAF_BYTES {
            return Err(PageIoError::MisalignedLength(leaf_out.len()));
        }
        let capacity_pages = self.backend.capacity_pages();
        let start_page = leaf_index
            .checked_mul(OPFS_LEAF_PAGES as u64)
            .and_then(|off| FIRST_DATA_PAGE.checked_add(off))
            .ok_or(PageIoError::OutOfBoundsPage {
                page_index: u64::MAX,
                capacity_pages,
            })?;
        let end_page = start_page
            .checked_add((OPFS_LEAF_PAGES - 1) as u64)
            .ok_or(PageIoError::OutOfBoundsPage {
                page_index: u64::MAX,
                capacity_pages,
            })?;
        if end_page >= capacity_pages {
            return Err(PageIoError::OutOfBoundsPage {
                page_index: end_page,
                capacity_pages,
            });
        }
        let mut p = 0usize;
        while p < OPFS_LEAF_PAGES {
            let mut page_buf = [0u8; OPFS_PAGE_BYTES];
            self.backend.read_page(start_page + (p as u64), &mut page_buf)?;
            let off = p * OPFS_PAGE_BYTES;
            leaf_out[off..off + OPFS_PAGE_BYTES].copy_from_slice(&page_buf);
            p += 1;
        }
        Ok(())
    }
}

pub struct InMemoryPageStore<const NUM_PAGES: usize> {
    pages: [[u8; OPFS_PAGE_BYTES]; NUM_PAGES],
    flush_count: u64,
}

impl<const NUM_PAGES: usize> InMemoryPageStore<NUM_PAGES> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pages: [[0u8; OPFS_PAGE_BYTES]; NUM_PAGES],
            flush_count: 0,
        }
    }

    #[must_use]
    pub const fn flush_count(&self) -> u64 {
        self.flush_count
    }
}

impl<const NUM_PAGES: usize> Default for InMemoryPageStore<NUM_PAGES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const NUM_PAGES: usize> SyncPageBackend for InMemoryPageStore<NUM_PAGES> {
    fn capacity_pages(&self) -> u64 {
        NUM_PAGES as u64
    }

    fn read_page(&self, page_index: u64, dst: &mut [u8; OPFS_PAGE_BYTES]) -> Result<(), PageIoError> {
        if page_index >= (NUM_PAGES as u64) {
            return Err(PageIoError::OutOfBoundsPage {
                page_index,
                capacity_pages: NUM_PAGES as u64,
            });
        }
        dst.copy_from_slice(&self.pages[page_index as usize]);
        Ok(())
    }

    fn write_page(&mut self, page_index: u64, src: &[u8; OPFS_PAGE_BYTES]) -> Result<(), PageIoError> {
        if page_index >= (NUM_PAGES as u64) {
            return Err(PageIoError::OutOfBoundsPage {
                page_index,
                capacity_pages: NUM_PAGES as u64,
            });
        }
        self.pages[page_index as usize].copy_from_slice(src);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), PageIoError> {
        self.flush_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_buffered_superblock_commit_and_recovery() {
        let store = InMemoryPageStore::<4>::new();
        let mut mgr = SyncPageIoManager::new(store);
        let root1 = blake3_hash_256(b"epoch-1");
        let root2 = blake3_hash_256(b"epoch-2");

        assert!(mgr.commit_superblock(root1, 10).is_ok());
        assert!(mgr.commit_superblock(root2, 20).is_ok());

        let Ok(recovered) = mgr.recover_latest_superblock() else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(recovered.generation, 2);
        assert_eq!(recovered.root_dag_digest, root2);
        assert_eq!(recovered.total_chunks, 20);
    }
}
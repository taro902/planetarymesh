use crate::chunk_280kib_aligner::{
    OPFS_LEAF_BYTES, OPFS_LEAF_PAGES, OPFS_LEAF_WIRE_SYMBOLS, OPFS_PAGE_BYTES,
    OPFS_WIRE_PAYLOAD_BYTES, chunk_byte_offset, chunk_page_offset, chunk_symbol_range,
    page_range_in_chunk, plan_object_chunks, validate_leaf_dual_alignment,
};

#[kani::proof]
fn proof_280kib_leaf_exact_dual_alignment_4kib_and_1120b() {
    kani::assert(
        validate_leaf_dual_alignment(OPFS_LEAF_BYTES).is_ok(),
        "280 KiB leaf passes dual alignment validation",
    );
    kani::assert(
        OPFS_LEAF_BYTES == OPFS_LEAF_PAGES * OPFS_PAGE_BYTES,
        "286,720 B == 70 x 4,096 B OPFS pages",
    );
    kani::assert(
        OPFS_LEAF_BYTES == OPFS_LEAF_WIRE_SYMBOLS * OPFS_WIRE_PAYLOAD_BYTES,
        "286,720 B == 256 x 1,120 B wire payloads",
    );

    let chunk_idx: u64 = kani::any();
    if !(chunk_idx < 10_000_000) { return; }

    let byte_off = match chunk_byte_offset(chunk_idx) {
        Ok(off) => off,
        Err(_) => {
            kani::assert(false, "chunk byte offset must not overflow");
            return;
        }
    };
    let page_off = match chunk_page_offset(chunk_idx) {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "chunk page offset must not overflow");
            return;
        }
    };

    kani::assert(
        byte_off % (OPFS_PAGE_BYTES as u64) == 0,
        "every chunk offset is 4 KiB page aligned",
    );
    kani::assert(
        byte_off % (OPFS_WIRE_PAYLOAD_BYTES as u64) == 0,
        "every chunk offset is 1,120 B wire symbol aligned",
    );
    kani::assert(
        byte_off == page_off * (OPFS_PAGE_BYTES as u64),
        "byte offset equals exact page offset * 4096",
    );
}

#[kani::proof]
fn proof_wire_symbols_partition_leaf_disjointly() {
    let s1: usize = kani::any();
    let s2: usize = kani::any();
    if !(s1 < OPFS_LEAF_WIRE_SYMBOLS) { return; }
    if !(s2 < OPFS_LEAF_WIRE_SYMBOLS) { return; }

    let r1 = match chunk_symbol_range(s1) {
        Ok(r) => r,
        Err(_) => {
            kani::assert(false, "valid symbol index");
            return;
        }
    };
    let r2 = match chunk_symbol_range(s2) {
        Ok(r) => r,
        Err(_) => {
            kani::assert(false, "valid symbol index");
            return;
        }
    };

    kani::assert(r1.end_exclusive() <= OPFS_LEAF_BYTES, "symbol range in bounds");
    if s1 < s2 {
        kani::assert(r1.end_exclusive() <= r2.start, "distinct wire symbols are disjoint");
    }
}

#[kani::proof]
fn proof_opfs_pages_partition_leaf_disjointly() {
    let p1: usize = kani::any();
    let p2: usize = kani::any();
    if !(p1 < OPFS_LEAF_PAGES) { return; }
    if !(p2 < OPFS_LEAF_PAGES) { return; }

    let r1 = match page_range_in_chunk(p1) {
        Ok(r) => r,
        Err(_) => {
            kani::assert(false, "valid page index");
            return;
        }
    };
    let r2 = match page_range_in_chunk(p2) {
        Ok(r) => r,
        Err(_) => {
            kani::assert(false, "valid page index");
            return;
        }
    };

    kani::assert(r1.end_exclusive() <= OPFS_LEAF_BYTES, "page range in bounds");
    if p1 < p2 {
        kani::assert(r1.end_exclusive() <= r2.start, "distinct OPFS pages are disjoint");
    }
}

#[kani::proof]
fn proof_object_chunk_plan_covers_logical_bytes_without_overflow() {
    let logical_bytes: u64 = kani::any();
    if !(logical_bytes >= 1 && logical_bytes <= (1u64 << 40)) { return; }

    let plan = match plan_object_chunks(logical_bytes) {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "valid object size up to 1 TiB must plan cleanly");
            return;
        }
    };

    kani::assert(plan.total_padded_bytes >= logical_bytes, "padded covers logical");
    kani::assert(
        plan.total_padded_bytes - logical_bytes == (plan.tail_padding_bytes as u64),
        "tail padding exact",
    );
    kani::assert(
        plan.tail_padding_bytes < OPFS_LEAF_BYTES,
        "tail padding strictly less than one 280 KiB leaf",
    );
    kani::assert(
        plan.total_padded_bytes == plan.total_pages * (OPFS_PAGE_BYTES as u64),
        "total padded bytes exact multiple of 4 KiB pages",
    );
    kani::assert(
        plan.total_padded_bytes == plan.total_wire_symbols * (OPFS_WIRE_PAYLOAD_BYTES as u64),
        "total padded bytes exact multiple of 1,120 B wire payloads",
    );
}
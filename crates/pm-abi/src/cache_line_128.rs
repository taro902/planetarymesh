use core::fmt;
use core::mem::{align_of, size_of};
use core::ops::{Deref, DerefMut};
use core::sync::atomic::AtomicU32;

pub const CACHE_LINE_BYTES: usize = 128;
pub const CACHE_LINE_SHIFT: u32 = 7;
pub const CACHE_LINE_MASK: usize = CACHE_LINE_BYTES - 1;
pub const PAGE_BYTES: usize = 4_096;
pub const PAGE_SHIFT: u32 = 12;
pub const PAGE_MASK: usize = PAGE_BYTES - 1;

#[repr(C, align(128))]
#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CachePadded128<T> {
    value: T,
}

impl<T> CachePadded128<T> {
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    #[must_use]
    pub const fn as_ref(&self) -> &T {
        &self.value
    }

    #[must_use]
    pub fn as_mut(&mut self) -> &mut T {
        &mut self.value
    }

    #[must_use]
    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T> Deref for CachePadded128<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T> DerefMut for CachePadded128<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.value
    }
}

impl<T> From<T> for CachePadded128<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T: fmt::Debug> fmt::Debug for CachePadded128<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachePadded128")
            .field("value", &self.value)
            .finish()
    }
}

#[must_use]
pub const fn is_aligned_128(addr: usize) -> bool {
    (addr & CACHE_LINE_MASK) == 0
}

#[must_use]
pub const fn align_up_128(len: usize) -> Option<usize> {
    match len.checked_add(CACHE_LINE_MASK) {
        Some(sum) => Some(sum & !CACHE_LINE_MASK),
        None => None,
    }
}

#[must_use]
pub const fn is_aligned_page(addr: usize) -> bool {
    (addr & PAGE_MASK) == 0
}

#[must_use]
pub const fn align_up_page(len: usize) -> Option<usize> {
    match len.checked_add(PAGE_MASK) {
        Some(sum) => Some(sum & !PAGE_MASK),
        None => None,
    }
}

#[must_use]
pub const fn shares_cache_line_128(addr_a: usize, addr_b: usize) -> bool {
    (addr_a >> CACHE_LINE_SHIFT) == (addr_b >> CACHE_LINE_SHIFT)
}

#[must_use]
pub const fn spans_single_cache_line_128(addr: usize, len: usize) -> bool {
    if len == 0 {
        return true;
    }
    match addr.checked_add(len - 1) {
        Some(last_byte) => shares_cache_line_128(addr, last_byte),
        None => false,
    }
}

#[must_use]
pub const fn padding_bytes_128<T>() -> usize {
    size_of::<CachePadded128<T>>() - size_of::<T>()
}

const _: () = {
    assert!(CACHE_LINE_BYTES == (1usize << CACHE_LINE_SHIFT));
    assert!(PAGE_BYTES == (1usize << PAGE_SHIFT));
    assert!(PAGE_BYTES.is_multiple_of(CACHE_LINE_BYTES));
    assert!(align_of::<CachePadded128<u32>>() == CACHE_LINE_BYTES);
    assert!(size_of::<CachePadded128<u32>>() == CACHE_LINE_BYTES);
    assert!(align_of::<CachePadded128<AtomicU32>>() == CACHE_LINE_BYTES);
    assert!(size_of::<CachePadded128<AtomicU32>>() == CACHE_LINE_BYTES);
    assert!(size_of::<CachePadded128<[u8; 128]>>() == 128);
    assert!(size_of::<CachePadded128<[u8; 129]>>() == 256);
    assert!(padding_bytes_128::<u32>() == 124);
    assert!(padding_bytes_128::<[u8; 128]>() == 0);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_and_cache_line_predicates() {
        assert!(is_aligned_128(0));
        assert!(is_aligned_128(128));
        assert!(!is_aligned_128(64));
        assert_eq!(align_up_128(0), Some(0));
        assert_eq!(align_up_128(1), Some(128));
        assert_eq!(align_up_128(128), Some(128));
        assert_eq!(align_up_128(129), Some(256));
        assert_eq!(align_up_128(usize::MAX), None);

        assert!(is_aligned_page(0));
        assert!(is_aligned_page(4_096));
        assert!(!is_aligned_page(128));
        assert_eq!(align_up_page(0), Some(0));
        assert_eq!(align_up_page(1), Some(4_096));
        assert_eq!(align_up_page(4_096), Some(4_096));
        assert_eq!(align_up_page(usize::MAX), None);

        assert!(shares_cache_line_128(0, 127));
        assert!(!shares_cache_line_128(127, 128));
        assert!(spans_single_cache_line_128(128, 128));
        assert!(!spans_single_cache_line_128(128, 129));
        assert!(!spans_single_cache_line_128(124, 8));
        assert!(spans_single_cache_line_128(usize::MAX, 0));
        assert!(!spans_single_cache_line_128(usize::MAX, 2));
    }

    #[test]
    fn cache_padded_deref_and_inner() {
        let mut padded = CachePadded128::new(42u64);
        assert_eq!(*padded, 42);
        assert_eq!(*padded.as_ref(), 42);
        *padded.as_mut() = 99;
        assert_eq!(padded.into_inner(), 99);
    }
}

pub const PAD64_ELEMENTS: usize = 64;
pub const WEBGPU_STORAGE_ALIGN_BYTES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pad64Error {
    ZeroDimension,
    InvalidElementBytes(usize),
    ArithmeticOverflow,
    MisalignedStorageOffset { offset: usize, align: usize },
    BindingOutOfBounds { end: usize, capacity: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pad64Layout {
    pub rows: usize,
    pub logical_cols: usize,
    pub padded_cols: usize,
    pub element_bytes: usize,
    pub row_stride_bytes: usize,
    pub total_padded_bytes: usize,
    pub padding_elements_per_row: usize,
}

#[must_use]
pub const fn align_up_64(elements: usize) -> Option<usize> {
    if elements == 0 {
        return Some(PAD64_ELEMENTS);
    }
    match elements.checked_add(PAD64_ELEMENTS - 1) {
        Some(s) => Some(s & !(PAD64_ELEMENTS - 1)),
        None => None,
    }
}

#[must_use]
pub const fn align_up_storage_256(bytes: usize) -> Option<usize> {
    if bytes == 0 {
        return Some(WEBGPU_STORAGE_ALIGN_BYTES);
    }
    match bytes.checked_add(WEBGPU_STORAGE_ALIGN_BYTES - 1) {
        Some(s) => Some(s & !(WEBGPU_STORAGE_ALIGN_BYTES - 1)),
        None => None,
    }
}

#[must_use]
pub const fn compute_pad64_layout(
    rows: usize,
    logical_cols: usize,
    element_bytes: usize,
) -> Result<Pad64Layout, Pad64Error> {
    if rows == 0 || logical_cols == 0 {
        return Err(Pad64Error::ZeroDimension);
    }
    if element_bytes != 1 && element_bytes != 2 && element_bytes != 4 && element_bytes != 8 {
        return Err(Pad64Error::InvalidElementBytes(element_bytes));
    }
    let Some(padded_cols) = align_up_64(logical_cols) else {
        return Err(Pad64Error::ArithmeticOverflow);
    };
    let Some(row_stride_bytes) = padded_cols.checked_mul(element_bytes) else {
        return Err(Pad64Error::ArithmeticOverflow);
    };
    let Some(raw_total) = rows.checked_mul(row_stride_bytes) else {
        return Err(Pad64Error::ArithmeticOverflow);
    };
    let Some(total_padded_bytes) = align_up_storage_256(raw_total) else {
        return Err(Pad64Error::ArithmeticOverflow);
    };

    Ok(Pad64Layout {
        rows,
        logical_cols,
        padded_cols,
        element_bytes,
        row_stride_bytes,
        total_padded_bytes,
        padding_elements_per_row: padded_cols - logical_cols,
    })
}

#[must_use]
pub const fn validate_storage_binding_range(
    offset: usize,
    byte_len: usize,
    buffer_capacity: usize,
) -> Result<(), Pad64Error> {
    if (offset & (WEBGPU_STORAGE_ALIGN_BYTES - 1)) != 0 {
        return Err(Pad64Error::MisalignedStorageOffset {
            offset,
            align: WEBGPU_STORAGE_ALIGN_BYTES,
        });
    }
    let Some(end) = offset.checked_add(byte_len) else {
        return Err(Pad64Error::ArithmeticOverflow);
    };
    if end > buffer_capacity {
        return Err(Pad64Error::BindingOutOfBounds {
            end,
            capacity: buffer_capacity,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad64_row_stride_and_256b_alignment() {
        let Ok(layout) = compute_pad64_layout(17, 100, 4) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(layout.padded_cols, 128);
        assert_eq!(layout.padding_elements_per_row, 28);
        assert_eq!(layout.row_stride_bytes, 512);
        assert_eq!(layout.row_stride_bytes % WEBGPU_STORAGE_ALIGN_BYTES, 0);
        assert_eq!(layout.total_padded_bytes % WEBGPU_STORAGE_ALIGN_BYTES, 0);
        assert_eq!(
            validate_storage_binding_range(512, layout.total_padded_bytes, 16_384),
            Ok(())
        );
        assert_eq!(
            validate_storage_binding_range(128, 256, 16_384),
            Err(Pad64Error::MisalignedStorageOffset {
                offset: 128,
                align: 256,
            })
        );
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacroTileError {
    InvalidGridDimensions,
    NoDivergenceDetected,
    MismatchedCommitmentCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MacroTileGrid {
    pub tiles_m: u32,
    pub tiles_n: u32,
    pub tiles_k: u32,
}

impl MacroTileGrid {
    #[must_use]
    pub const fn checked_total_tiles(&self) -> Option<u64> {
        let Some(mn) = (self.tiles_m as u64).checked_mul(self.tiles_n as u64) else {
            return None;
        };
        mn.checked_mul(self.tiles_k as u64)
    }

    #[must_use]
    pub const fn total_tiles(&self) -> u64 {
        match self.checked_total_tiles() {
            Some(v) => v,
            None => 0,
        }
    }

    #[must_use]
    pub const fn decode_linear_index(&self, linear: u64) -> Option<MacroTileCoord> {
        let Some(total) = self.checked_total_tiles() else {
            return None;
        };
        if total == 0 || linear >= total {
            return None;
        }
        let tk = self.tiles_k as u64;
        let tn = self.tiles_n as u64;
        let tile_k = (linear % tk) as u32;
        let rem = linear / tk;
        let tile_n = (rem % tn) as u32;
        let tile_m = (rem / tn) as u32;
        Some(MacroTileCoord {
            tile_m,
            tile_n,
            tile_k,
            linear_index: linear,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MacroTileCoord {
    pub tile_m: u32,
    pub tile_n: u32,
    pub tile_k: u32,
    pub linear_index: u64,
}

#[must_use]
pub fn locate_divergent_macro_tile(
    grid: MacroTileGrid,
    defender_roots: &[[u8; 32]],
    challenger_roots: &[[u8; 32]],
) -> Result<MacroTileCoord, MacroTileError> {
    if grid.tiles_m == 0 || grid.tiles_n == 0 || grid.tiles_k == 0 {
        return Err(MacroTileError::InvalidGridDimensions);
    }
    let total_u64 = grid
        .checked_total_tiles()
        .ok_or(MacroTileError::InvalidGridDimensions)?;
    let total = usize::try_from(total_u64).map_err(|_| MacroTileError::InvalidGridDimensions)?;
    if total == 0 || defender_roots.len() != total || challenger_roots.len() != total {
        return Err(MacroTileError::MismatchedCommitmentCount);
    }
    if defender_roots[total - 1] == challenger_roots[total - 1] {
        return Err(MacroTileError::NoDivergenceDetected);
    }

    let mut lo = 0usize;
    let mut hi = total - 1;
    if defender_roots[0] != challenger_roots[0] {
        return match grid.decode_linear_index(0) {
            Some(c) => Ok(c),
            None => Err(MacroTileError::InvalidGridDimensions),
        };
    }

    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if defender_roots[mid] == challenger_roots[mid] {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    match grid.decode_linear_index(hi as u64) {
        Some(c) => Ok(c),
        None => Err(MacroTileError::InvalidGridDimensions),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_tile_bisector_pinpoints_first_divergent_tile_in_6_steps() {
        let grid = MacroTileGrid {
            tiles_m: 4,
            tiles_n: 4,
            tiles_k: 4,
        };
        let mut def = [[0u8; 32]; 64];
        let mut chal = [[0u8; 32]; 64];
        for i in 0..64 {
            def[i][0] = i as u8;
            chal[i][0] = i as u8;
            if i >= 37 {
                def[i][1] = 0xFF;
            }
        }
        let Ok(coord) = locate_divergent_macro_tile(grid, &def, &chal) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(coord.linear_index, 37);
        assert_eq!((coord.tile_m, coord.tile_n, coord.tile_k), (2, 1, 1));
        let huge = MacroTileGrid {
            tiles_m: 1 << 22,
            tiles_n: 1 << 22,
            tiles_k: 1 << 20,
        };
        assert_eq!(huge.checked_total_tiles(), None);
        assert_eq!(locate_divergent_macro_tile(huge, &[], &[]), Err(MacroTileError::InvalidGridDimensions));
    }
}
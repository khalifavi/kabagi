//! Pure geometry for the piece-map grid.
//!
//! Kept free of GPUI types so the math can be unit-tested on every platform
//! without compiling the GUI.

/// Cell size and gap for a grid of square piece cells, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceGrid {
    pub cell: f32,
    pub gap: f32,
}

impl PieceGrid {
    pub const fn new(cell: f32, gap: f32) -> Self {
        Self { cell, gap }
    }

    /// Distance between the starts of two neighbouring cells.
    pub fn stride(&self) -> f32 {
        self.cell + self.gap
    }

    /// Number of columns that fit in `width`, never zero.
    pub fn columns_for(&self, width: f32) -> usize {
        if width <= 0.0 {
            return 1;
        }
        let stride = self.stride();
        if stride <= 0.0 {
            return 1;
        }
        (((width + self.gap) / stride).floor() as usize).max(1)
    }

    /// Number of rows needed for `piece_count` pieces at the given width.
    pub fn rows_for(&self, piece_count: usize, width: f32) -> usize {
        if piece_count == 0 {
            return 0;
        }
        let cols = self.columns_for(width);
        piece_count.div_ceil(cols)
    }

    /// Height of the entire grid.
    pub fn total_height(&self, piece_count: usize, width: f32) -> f32 {
        let rows = self.rows_for(piece_count, width);
        if rows == 0 {
            0.0
        } else {
            rows as f32 * self.stride() - self.gap
        }
    }

    /// First row that intersects the viewport at `scroll_y`.
    pub fn first_visible_row(&self, scroll_y: f32) -> usize {
        let stride = self.stride();
        if stride <= 0.0 || scroll_y <= 0.0 {
            0
        } else {
            (scroll_y / stride).floor() as usize
        }
    }

    /// How many rows must be painted to cover a viewport of `viewport_height`.
    pub fn visible_row_count(&self, viewport_height: f32) -> usize {
        let stride = self.stride();
        if stride <= 0.0 || viewport_height <= 0.0 {
            return 1;
        }
        ((viewport_height + self.gap) / stride).ceil() as usize
    }

    /// Grid coordinates to flat piece index. Returns `None` for a gap or
    /// negative coordinates. The caller still needs to bounds-check the index
    /// against the number of pieces.
    pub fn index_at(&self, x: f32, y: f32, columns: usize) -> Option<usize> {
        if x < 0.0 || y < 0.0 || columns == 0 {
            return None;
        }
        let stride = self.stride();
        if stride <= 0.0 {
            return None;
        }
        let col = (x / stride).floor() as usize;
        let row = (y / stride).floor() as usize;
        if col >= columns {
            return None;
        }
        // Reject the gap between cells so hovering a gap clears the tooltip.
        if x - col as f32 * stride > self.cell || y - row as f32 * stride > self.cell {
            return None;
        }
        Some(row * columns + col)
    }
}

impl Default for PieceGrid {
    fn default() -> Self {
        Self::new(10.0, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_respect_gap() {
        let grid = PieceGrid::new(10.0, 2.0);
        assert_eq!(grid.stride(), 12.0);
        assert_eq!(grid.columns_for(1000.0), 83);
        assert_eq!(grid.columns_for(11.0), 1);
        assert_eq!(grid.columns_for(12.0), 1);
        assert_eq!(grid.columns_for(22.0), 2);
        assert_eq!(grid.columns_for(0.0), 1);
    }

    #[test]
    fn rows_and_total_height() {
        let grid = PieceGrid::new(10.0, 2.0);
        assert_eq!(grid.rows_for(0, 1000.0), 0);
        assert_eq!(grid.rows_for(13_271, 1000.0), 160);
        assert_eq!(grid.total_height(13_271, 1000.0), 1918.0);
        assert_eq!(grid.total_height(0, 1000.0), 0.0);
    }

    #[test]
    fn hit_testing() {
        let grid = PieceGrid::new(10.0, 2.0);
        assert_eq!(grid.index_at(0.0, 0.0, 83), Some(0));
        assert_eq!(grid.index_at(9.9, 9.9, 83), Some(0));
        assert_eq!(grid.index_at(11.9, 0.0, 83), None); // gap
        assert_eq!(grid.index_at(12.0, 0.0, 83), Some(1));
        assert_eq!(grid.index_at(0.0, 12.0, 83), Some(83));
        assert_eq!(grid.index_at(-1.0, 0.0, 83), None);
        assert_eq!(grid.index_at(1000.0, 0.0, 83), None);
    }

    #[test]
    fn visible_range() {
        let grid = PieceGrid::new(10.0, 2.0);
        assert_eq!(grid.first_visible_row(0.0), 0);
        assert_eq!(grid.first_visible_row(24.0), 2);
        assert_eq!(grid.first_visible_row(23.9), 1);
        assert_eq!(grid.visible_row_count(200.0), 17);
        assert_eq!(grid.visible_row_count(0.0), 1);
    }
}

//! Coordinate system and board topology descriptors for grid-based board games.

use std::fmt;

/// Zero-based coordinate on a two-dimensional board grid.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Ord, PartialOrd)]
pub struct Coord {
    /// Zero-based row from top (`0`) to bottom (`rows - 1`).
    pub row: u8,
    /// Zero-based column from left (`0`) to right (`cols - 1`).
    pub col: u8,
}

impl Coord {
    /// Constructs a board coordinate.
    #[inline]
    pub const fn new(row: u8, col: u8) -> Self {
        Self { row, col }
    }
}

/// Spatial rendering topology for a board grid.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum TopologyKind {
    /// Pieces occupy squares inside grid cells (Chess, Shogi).
    Cells,
    /// Pieces occupy vertices where grid lines cross (Go).
    Intersections,
}

/// Immutable board dimensions and spatial topology.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct BoardGeometry {
    /// Number of rows on the board.
    pub rows: u8,
    /// Number of columns on the board.
    pub cols: u8,
    /// Cell vs. intersection placement geometry.
    pub topology: TopologyKind,
}

impl BoardGeometry {
    /// Constructs a board geometry descriptor.
    #[inline]
    pub const fn new(rows: u8, cols: u8, topology: TopologyKind) -> Self {
        Self {
            rows,
            cols,
            topology,
        }
    }

    /// Total number of valid positions on the board.
    #[inline]
    pub const fn cell_count(self) -> usize {
        (self.rows as usize) * (self.cols as usize)
    }

    /// Returns true if `coord` lies within the board bounds.
    #[inline]
    pub const fn in_bounds(self, coord: Coord) -> bool {
        coord.row < self.rows && coord.col < self.cols
    }

    /// Converts a valid board coordinate to its flat row-major array index.
    #[inline]
    pub const fn index_of(self, coord: Coord) -> Option<usize> {
        if self.in_bounds(coord) {
            Some((coord.row as usize) * (self.cols as usize) + (coord.col as usize))
        } else {
            None
        }
    }

    /// Converts a flat row-major array index back into a board coordinate.
    #[inline]
    pub const fn coord_of(self, index: usize) -> Option<Coord> {
        if index < self.cell_count() {
            let cols = self.cols as usize;
            Some(Coord::new((index / cols) as u8, (index % cols) as u8))
        } else {
            None
        }
    }

    /// Steps from `coord` by signed deltas `(dr, dc)`, returning `None` if out of bounds.
    #[inline]
    pub const fn step(self, coord: Coord, dr: i8, dc: i8) -> Option<Coord> {
        let nr = coord.row as i16 + dr as i16;
        let nc = coord.col as i16 + dc as i16;
        if nr >= 0 && nr < self.rows as i16 && nc >= 0 && nc < self.cols as i16 {
            Some(Coord::new(nr as u8, nc as u8))
        } else {
            None
        }
    }

    /// Returns the algebraic column label (`'a'..='s'`).
    #[inline]
    pub const fn file_char(self, col: u8) -> char {
        if col < 26 {
            (b'a' + col) as char
        } else {
            '?'
        }
    }

    /// Returns the human rank number counted from bottom (`1..=rows`).
    #[inline]
    pub const fn rank_number(self, row: u8) -> u8 {
        self.rows.saturating_sub(row)
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.row, self.col)
    }
}

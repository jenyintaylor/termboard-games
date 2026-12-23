//! Value types for Go board sizing, bitsets, group metrics, and reversible move undo.

use crate::core::{BoardGeometry, Side, TopologyKind};

/// Supported standard Go board dimensions.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum GoSize {
    /// Compact 9x9 board (default for fast interactive and engine play).
    #[default]
    Nine = 9,
    /// Intermediate 13x13 board.
    Thirteen = 13,
    /// Full-sized 19x19 tournament board.
    Nineteen = 19,
}

const STAR_9: &[(u8, u8)] = &[(2, 2), (2, 6), (6, 2), (6, 6), (4, 4)];
const STAR_13: &[(u8, u8)] = &[(3, 3), (3, 9), (9, 3), (9, 9), (6, 6)];
const STAR_19: &[(u8, u8)] = &[
    (3, 3),
    (3, 9),
    (3, 15),
    (9, 3),
    (9, 9),
    (9, 15),
    (15, 3),
    (15, 9),
    (15, 15),
];

impl GoSize {
    /// Returns the board width/height in intersections (`9`, `13`, or `19`).
    #[inline]
    pub const fn dim(self) -> u8 {
        self as u8
    }

    /// Returns the total number of intersections (`81`, `169`, or `361`).
    #[inline]
    pub const fn cell_count(self) -> usize {
        let d = self as usize;
        d * d
    }

    /// Returns the zero-based Zobrist salt index for this board size.
    #[inline]
    pub const fn salt_index(self) -> usize {
        match self {
            Self::Nine => 0,
            Self::Thirteen => 1,
            Self::Nineteen => 2,
        }
    }

    /// Converts a raw dimension (`9`, `13`, or `19`) into a `GoSize`.
    #[inline]
    pub const fn from_dim(dim: u8) -> Option<Self> {
        match dim {
            9 => Some(Self::Nine),
            13 => Some(Self::Thirteen),
            19 => Some(Self::Nineteen),
            _ => None,
        }
    }

    /// Returns the `core::BoardGeometry` with `TopologyKind::Intersections`.
    #[inline]
    pub const fn geometry(self) -> BoardGeometry {
        let d = self.dim();
        BoardGeometry::new(d, d, TopologyKind::Intersections)
    }

    /// Returns canonical star-point `(row, col)` coordinates for this board size.
    #[inline]
    pub const fn star_points(self) -> &'static [(u8, u8)] {
        match self {
            Self::Nine => STAR_9,
            Self::Thirteen => STAR_13,
            Self::Nineteen => STAR_19,
        }
    }
}

/// Fixed 384-bit stack bitset covering up to 361 Go intersections with zero heap allocation.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct CellBits {
    words: [u64; 6],
}

impl CellBits {
    /// Creates an empty bitset.
    #[inline]
    pub const fn new() -> Self {
        Self { words: [0; 6] }
    }

    /// Returns true if `index` is set.
    #[inline]
    pub const fn get(&self, index: usize) -> bool {
        ((self.words[index >> 6] >> (index & 63)) & 1) != 0
    }

    /// Sets `index` to `1`.
    #[inline]
    pub fn set(&mut self, index: usize) {
        self.words[index >> 6] |= 1u64 << (index & 63);
    }
}

/// Reason a stone placement was rejected by Go board rules.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum MoveReject {
    /// Coordinate lies outside the active board dimensions.
    OutOfBounds,
    /// Target intersection already holds a stone.
    Occupied,
    /// Placement leaves the resulting own group with zero liberties and captures nothing.
    Suicide,
    /// Placement recreates a prior board stone configuration (positional superko).
    Superko,
}

/// Summary metrics for a connected single-color Go stone group.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct GroupInfo {
    /// Number of stones in the connected group.
    pub stones: u16,
    /// Number of distinct empty liberties adjacent to the group.
    pub liberties: u16,
    /// Index of the first observed liberty (used to locate the atari escape point).
    pub first_liberty: u16,
}

/// Stack-allocated reversible state snapshot returned by `GoBoard` move execution.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct MoveUndo {
    /// Linear index of placed stone, or `None` for a pass move.
    pub placed_index: Option<u16>,
    /// Side that executed this move.
    pub mover: Side,
    /// Number of enemy stones captured and written into the caller's capture buffer.
    pub captured_count: u16,
    /// Stone-only Zobrist hash prior to the move.
    pub prev_stone_hash: u64,
    /// Prisoner counts `[First, Second]` prior to the move.
    pub prev_prisoners: [u16; 2],
    /// Consecutive pass counter prior to the move.
    pub prev_consecutive_passes: u8,
    /// Simple-ko target index prior to the move.
    pub prev_ko_index: Option<u16>,
    /// Last placed stone index prior to the move.
    pub prev_last_move: Option<u16>,
}

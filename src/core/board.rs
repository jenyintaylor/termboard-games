//! Polymorphic board contract and reusable stack-allocated `GridBoard`.

use std::fmt::Write as _;

use super::action::InlineText;
use super::coord::{BoardGeometry, Coord};
use super::piece::{Piece, PieceView, Side};

/// Reserve or prisoner entry owned by a player outside the main grid.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ReserveSlot {
    /// Descriptor of the held piece type.
    pub piece: PieceView,
    /// Count of held pieces of this type.
    pub count: u8,
}

/// Fundamental board object contract queried polymorphically by games and renderers.
pub trait Board: Send {
    /// Returns the dimensions and topology of this board.
    fn geometry(&self) -> BoardGeometry;

    /// Returns true if `coord` is a valid position on this board.
    #[inline]
    fn in_bounds(&self, coord: Coord) -> bool {
        self.geometry().in_bounds(coord)
    }

    /// Returns a zero-allocation view of the piece occupying `coord`, if any.
    fn piece_at_view(&self, coord: Coord) -> Option<PieceView>;

    /// Returns off-board reserve/hand pieces (Shogi hand, Go prisoners; empty in Chess).
    #[inline]
    fn reserve_slots(&self, _side: Side) -> &[ReserveSlot] {
        &[]
    }

    /// Returns the incremental or computed position hash for repetition and caching.
    fn zobrist_hash(&self) -> u64;

    /// Formats the column axis label for `col` (default: algebraic `a`..`z`).
    #[inline]
    fn col_label(&self, col: u8) -> InlineText<4> {
        let mut out = InlineText::<4>::new();
        out.push_char((b'a' + (col % 26)) as char);
        out
    }

    /// Formats the row axis label for `row` (default: bottom-up `1`..`rows`).
    #[inline]
    fn row_label(&self, row: u8) -> InlineText<4> {
        let mut out = InlineText::<4>::new();
        let rank = self.geometry().rows.saturating_sub(row);
        let _ = write!(out, "{}", rank);
        out
    }

    /// Formats `coord` in this board's canonical human notation without allocating.
    #[inline]
    fn format_coord(&self, coord: Coord) -> InlineText<8> {
        let mut out = InlineText::<8>::new();
        let col = self.col_label(coord.col);
        let row = self.row_label(coord.row);
        out.push_str(col.as_str());
        out.push_str(row.as_str());
        out
    }

    /// Returns true if `coord` is a canonical star point / hoshi marker on this board.
    #[inline]
    fn is_star_point(&self, _coord: Coord) -> bool {
        false
    }

    /// Returns true when cell boards should alternate dark-square shading (e.g., Chess).
    #[inline]
    fn has_checkerboard(&self) -> bool {
        true
    }

    /// Returns true when an interior cell-grid junction `(row_edge, col_edge)` marks a zone corner.
    #[inline]
    fn is_grid_marker(&self, _row_edge: u8, _col_edge: u8) -> bool {
        false
    }
}

/// Reusable, stack-backed fixed-capacity board storage for grid games.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GridBoard<P: Piece, const MAX_CELLS: usize> {
    geometry: BoardGeometry,
    cells: [Option<P>; MAX_CELLS],
}

impl<P: Piece, const MAX_CELLS: usize> GridBoard<P, MAX_CELLS> {
    /// Creates an empty grid board with the supplied geometry.
    pub fn new(geometry: BoardGeometry) -> Self {
        assert!(geometry.rows > 0 && geometry.cols > 0);
        assert!(geometry.cell_count() <= MAX_CELLS);
        Self {
            geometry,
            cells: [None; MAX_CELLS],
        }
    }

    /// Returns the board geometry.
    #[inline]
    pub const fn geometry(&self) -> BoardGeometry {
        self.geometry
    }

    /// Returns true if `coord` lies within the board dimensions.
    #[inline]
    pub const fn in_bounds(&self, coord: Coord) -> bool {
        self.geometry.in_bounds(coord)
    }

    /// Clears every cell on the board.
    #[inline]
    pub fn clear_all(&mut self) {
        let count = self.geometry.cell_count();
        for cell in &mut self.cells[..count] {
            *cell = None;
        }
    }

    /// Reads the piece at `coord`, or `None` if empty or out of bounds.
    #[inline]
    pub fn get(&self, coord: Coord) -> Option<P> {
        let idx = self.geometry.index_of(coord)?;
        self.cells[idx]
    }

    /// Reads the piece directly by validated linear index.
    #[inline]
    pub fn get_index(&self, index: usize) -> Option<P> {
        if index < self.geometry.cell_count() {
            self.cells[index]
        } else {
            None
        }
    }

    /// Places or replaces a piece at `coord`, returning the previous occupant.
    #[inline]
    pub fn set(&mut self, coord: Coord, piece: Option<P>) -> Option<P> {
        let idx = self.geometry.index_of(coord)?;
        let prev = self.cells[idx];
        self.cells[idx] = piece;
        prev
    }

    /// Places or replaces a piece directly by validated linear index.
    #[inline]
    pub fn set_index(&mut self, index: usize, piece: Option<P>) -> Option<P> {
        if index < self.geometry.cell_count() {
            let prev = self.cells[index];
            self.cells[index] = piece;
            prev
        } else {
            None
        }
    }

    /// Removes and returns the piece at `coord`, if present.
    #[inline]
    pub fn take(&mut self, coord: Coord) -> Option<P> {
        self.set(coord, None)
    }

    /// Moves a piece from `from` to `to`, returning any displaced piece at `to`.
    #[inline]
    pub fn move_piece(&mut self, from: Coord, to: Coord) -> Option<P> {
        let moved = self.take(from);
        self.set(to, moved)
    }

    /// Counts all occupied cells on the board.
    pub fn occupied_count(&self) -> usize {
        let count = self.geometry.cell_count();
        let mut total = 0usize;
        for cell in &self.cells[..count] {
            if cell.is_some() {
                total += 1;
            }
        }
        total
    }

    /// Returns a zero-allocation iterator over `(Coord, P)` pairs on occupied cells.
    #[inline]
    pub fn iter_occupied(&self) -> OccupiedIter<'_, P, MAX_CELLS> {
        OccupiedIter {
            board: self,
            index: 0,
            limit: self.geometry.cell_count(),
        }
    }
}

/// Zero-allocation iterator over occupied coordinates in a `GridBoard`.
pub struct OccupiedIter<'a, P: Piece, const MAX_CELLS: usize> {
    board: &'a GridBoard<P, MAX_CELLS>,
    index: usize,
    limit: usize,
}

impl<P: Piece, const MAX_CELLS: usize> Iterator for OccupiedIter<'_, P, MAX_CELLS> {
    type Item = (Coord, P);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.index < self.limit {
            let idx = self.index;
            self.index += 1;
            if let Some(piece) = self.board.cells[idx] {
                let coord = self.board.geometry.coord_of(idx)?;
                return Some((coord, piece));
            }
        }
        None
    }
}

impl<P: Piece, const MAX_CELLS: usize> Board for GridBoard<P, MAX_CELLS> {
    #[inline]
    fn geometry(&self) -> BoardGeometry {
        self.geometry
    }

    #[inline]
    fn piece_at_view(&self, coord: Coord) -> Option<PieceView> {
        self.get(coord).map(|p| p.to_view())
    }

    fn zobrist_hash(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for (coord, piece) in self.iter_occupied() {
            let packed = ((coord.row as u64) << 16)
                | ((coord.col as u64) << 8)
                | ((piece.side().index() as u64) << 7)
                | (piece.kind_id() as u64);
            hash ^= packed;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
}

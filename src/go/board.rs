//! Go board representation (`GridBoard<GoStone, 361>`), move execution, prisoners, and undo.

use crate::core::{Board, BoardGeometry, Coord, GridBoard, Piece, PieceView, ReserveSlot, Side};

use super::piece::GoStone;
use super::types::{GoSize, MoveReject, MoveUndo};
use super::zobrist::{MAX_BOARD_CELLS, ZOBRIST};

/// Concrete Go board state backed by stack-allocated `GridBoard<GoStone, 361>`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GoBoard {
    grid: GridBoard<GoStone, MAX_BOARD_CELLS>,
    size: GoSize,
    side_to_move: Side,
    prisoners: [u16; 2],
    reserve: [[ReserveSlot; 1]; 2],
    stone_hash: u64,
    consecutive_passes: u8,
    ko_index: Option<u16>,
    last_move: Option<u16>,
}

impl Default for GoBoard {
    fn default() -> Self {
        Self::new(GoSize::default())
    }
}

impl GoBoard {
    /// Creates an empty Go board of the requested size with Black (`Side::First`) to move.
    pub fn new(size: GoSize) -> Self {
        let reserve = [
            [ReserveSlot {
                piece: GoStone::white().to_view(),
                count: 0,
            }],
            [ReserveSlot {
                piece: GoStone::black().to_view(),
                count: 0,
            }],
        ];
        Self {
            grid: GridBoard::new(size.geometry()),
            size,
            side_to_move: Side::First,
            prisoners: [0, 0],
            reserve,
            stone_hash: ZOBRIST.size_salt[size.salt_index()],
            consecutive_passes: 0,
            ko_index: None,
            last_move: None,
        }
    }

    /// Returns the board size variant.
    #[inline]
    pub const fn size(&self) -> GoSize {
        self.size
    }

    /// Returns the board dimension (`9`, `13`, or `19`).
    #[inline]
    pub const fn dim(&self) -> u8 {
        self.size.dim()
    }

    /// Returns the total intersection count (`81`, `169`, or `361`).
    #[inline]
    pub const fn cell_count(&self) -> usize {
        self.size.cell_count()
    }

    /// Returns a reference to the underlying stack-allocated `GridBoard`.
    #[inline]
    pub const fn grid(&self) -> &GridBoard<GoStone, MAX_BOARD_CELLS> {
        &self.grid
    }

    /// Returns the active side to move (`Side::First` = Black, `Side::Second` = White).
    #[inline]
    pub const fn side_to_move(&self) -> Side {
        self.side_to_move
    }

    /// Updates the side to move directly (for custom puzzle setup).
    #[inline]
    pub fn set_side_to_move(&mut self, side: Side) {
        self.side_to_move = side;
    }

    /// Returns the total number of opponent stones captured by `side`.
    #[inline]
    pub const fn prisoners(&self, side: Side) -> u16 {
        self.prisoners[side.index()]
    }

    /// Returns the current number of consecutive pass moves (`0..=2`).
    #[inline]
    pub const fn consecutive_passes(&self) -> u8 {
        self.consecutive_passes
    }

    /// Returns the simple-ko forbidden recapture index, if active.
    #[inline]
    pub const fn ko_index(&self) -> Option<u16> {
        self.ko_index
    }

    /// Returns the linear index of the most recent placed stone, if any.
    #[inline]
    pub const fn last_move(&self) -> Option<u16> {
        self.last_move
    }

    /// Returns the stone-only Zobrist hash used for positional superko detection.
    #[inline]
    pub const fn stone_hash(&self) -> u64 {
        self.stone_hash
    }

    /// Recomputes the stone-only Zobrist hash from scratch for parity verification.
    pub fn recompute_stone_hash(&self) -> u64 {
        let mut h = ZOBRIST.size_salt[self.size.salt_index()];
        let count = self.cell_count();
        let mut idx = 0usize;
        while idx < count {
            if let Some(stone) = self.grid.get_index(idx) {
                h ^= ZOBRIST.stones[stone.side().index()][idx];
            }
            idx += 1;
        }
        h
    }

    /// Recomputes the full position Zobrist hash from scratch for parity verification.
    pub fn recompute_zobrist_hash(&self) -> u64 {
        let mut h = self.recompute_stone_hash();
        if self.side_to_move == Side::Second {
            h ^= ZOBRIST.side_to_move;
        }
        h ^= ZOBRIST.pass_count[(self.consecutive_passes as usize).min(2)];
        h
    }

    /// Reads the stone at `coord`, or `None` if empty or out of bounds.
    #[inline]
    pub fn stone_at(&self, coord: Coord) -> Option<GoStone> {
        self.grid.get(coord)
    }

    /// Reads the stone at flat linear `index`.
    #[inline]
    pub fn stone_at_index(&self, index: usize) -> Option<GoStone> {
        self.grid.get_index(index)
    }

    /// Places or clears a stone directly for puzzle setup while maintaining exact Zobrist hash.
    pub fn set_setup_stone(&mut self, coord: Coord, stone: Option<GoStone>) -> bool {
        let Some(idx) = self.grid.geometry().index_of(coord) else {
            return false;
        };
        if let Some(prev) = self.grid.get_index(idx) {
            self.stone_hash ^= ZOBRIST.stones[prev.side().index()][idx];
        }
        self.grid.set_index(idx, stone);
        if let Some(next) = stone {
            self.stone_hash ^= ZOBRIST.stones[next.side().index()][idx];
        }
        self.ko_index = None;
        true
    }

    #[inline]
    pub(super) fn remove_stone_raw(&mut self, index: usize, color: Side) {
        self.grid.set_index(index, None);
        self.stone_hash ^= ZOBRIST.stones[color.index()][index];
    }

    /// Writes up to 4 orthogonal neighbor indices of `index` into `out` and returns the count.
    #[inline]
    pub fn neighbors_of(&self, index: usize, out: &mut [usize; 4]) -> usize {
        let dim = self.dim() as usize;
        let row = index / dim;
        let col = index % dim;
        let mut len = 0usize;
        if row > 0 {
            out[len] = index - dim;
            len += 1;
        }
        if row + 1 < dim {
            out[len] = index + dim;
            len += 1;
        }
        if col > 0 {
            out[len] = index - 1;
            len += 1;
        }
        if col + 1 < dim {
            out[len] = index + 1;
            len += 1;
        }
        len
    }

    /// Writes up to 4 diagonal neighbor indices of `index` into `out` and returns the count.
    #[inline]
    pub fn diagonals_of(&self, index: usize, out: &mut [usize; 4]) -> usize {
        let dim = self.dim() as usize;
        let row = index / dim;
        let col = index % dim;
        let mut len = 0usize;
        if row > 0 && col > 0 {
            out[len] = index - dim - 1;
            len += 1;
        }
        if row > 0 && col + 1 < dim {
            out[len] = index - dim + 1;
            len += 1;
        }
        if row + 1 < dim && col > 0 {
            out[len] = index + dim - 1;
            len += 1;
        }
        if row + 1 < dim && col + 1 < dim {
            out[len] = index + dim + 1;
            len += 1;
        }
        len
    }

    /// Returns true if `index` has at least one empty orthogonal neighbor.
    #[inline]
    pub fn has_empty_neighbor(&self, index: usize) -> bool {
        let mut nb = [0usize; 4];
        let n = self.neighbors_of(index, &mut nb);
        for &adj in &nb[..n] {
            if self.grid.get_index(adj).is_none() {
                return true;
            }
        }
        false
    }

    /// Returns true if `index` has at least one orthogonal neighbor belonging to `side.opponent()`.
    #[inline]
    pub fn has_enemy_neighbor(&self, index: usize, side: Side) -> bool {
        let enemy = side.opponent();
        let mut nb = [0usize; 4];
        let n = self.neighbors_of(index, &mut nb);
        for &adj in &nb[..n] {
            if self.grid.get_index(adj).is_some_and(|s| s.side() == enemy) {
                return true;
            }
        }
        false
    }

    /// Applies a stone placement at `coord`, rejecting out-of-bounds, occupied, or suicide moves.
    pub fn play_place(
        &mut self,
        coord: Coord,
        captured_out: &mut [u16; MAX_BOARD_CELLS],
    ) -> Result<MoveUndo, MoveReject> {
        let Some(index) = self.grid.geometry().index_of(coord) else {
            return Err(MoveReject::OutOfBounds);
        };
        self.play_place_index(index, captured_out)
    }

    /// Applies a stone placement at linear `index`, resolving multi-group captures and suicide.
    pub fn play_place_index(
        &mut self,
        index: usize,
        captured_out: &mut [u16; MAX_BOARD_CELLS],
    ) -> Result<MoveUndo, MoveReject> {
        if index >= self.cell_count() {
            return Err(MoveReject::OutOfBounds);
        }
        if self.grid.get_index(index).is_some() {
            return Err(MoveReject::Occupied);
        }

        let mover = self.side_to_move;
        let enemy = mover.opponent();
        let prev_stone_hash = self.stone_hash;
        let prev_prisoners = self.prisoners;
        let prev_consecutive_passes = self.consecutive_passes;
        let prev_ko_index = self.ko_index;
        let prev_last_move = self.last_move;

        self.grid.set_index(index, Some(GoStone::new(mover)));
        self.stone_hash ^= ZOBRIST.stones[mover.index()][index];

        let mut captured_count = 0usize;
        let mut nb = [0usize; 4];
        let n = self.neighbors_of(index, &mut nb);
        for &adj in &nb[..n] {
            if self.grid.get_index(adj).is_some_and(|s| s.side() == enemy) {
                captured_count += self.capture_if_dead(adj, enemy, captured_out, captured_count);
            }
        }

        if captured_count == 0 && !self.group_has_liberty(index) {
            self.grid.set_index(index, None);
            self.stone_hash = prev_stone_hash;
            return Err(MoveReject::Suicide);
        }

        let mut next_ko = None;
        if captured_count == 1 {
            let own_info = self.group_info_capped(index, 2);
            if own_info.stones == 1 && own_info.liberties == 1 {
                next_ko = Some(captured_out[0]);
            }
        }

        self.prisoners[mover.index()] =
            self.prisoners[mover.index()].saturating_add(captured_count as u16);
        self.sync_reserve(mover);
        self.side_to_move = enemy;
        self.consecutive_passes = 0;
        self.ko_index = next_ko;
        self.last_move = Some(index as u16);

        Ok(MoveUndo {
            placed_index: Some(index as u16),
            mover,
            captured_count: captured_count as u16,
            prev_stone_hash,
            prev_prisoners,
            prev_consecutive_passes,
            prev_ko_index,
            prev_last_move,
        })
    }

    /// Applies a pass action, incrementing consecutive passes and flipping the side to move.
    pub fn play_pass(&mut self) -> MoveUndo {
        let undo = MoveUndo {
            placed_index: None,
            mover: self.side_to_move,
            captured_count: 0,
            prev_stone_hash: self.stone_hash,
            prev_prisoners: self.prisoners,
            prev_consecutive_passes: self.consecutive_passes,
            prev_ko_index: self.ko_index,
            prev_last_move: self.last_move,
        };
        self.side_to_move = self.side_to_move.opponent();
        self.consecutive_passes = self.consecutive_passes.saturating_add(1).min(2);
        self.ko_index = None;
        self.last_move = None;
        undo
    }

    /// Reverts a move applied via `play_place*` or `play_pass` with exact hash parity.
    pub fn unmake_move(&mut self, undo: MoveUndo, captured_indices: &[u16]) {
        if let Some(placed) = undo.placed_index {
            self.grid.set_index(placed as usize, None);
        }
        let captured_stone = Some(GoStone::new(undo.mover.opponent()));
        let count = undo.captured_count as usize;
        for &idx in &captured_indices[..count] {
            self.grid.set_index(idx as usize, captured_stone);
        }
        self.stone_hash = undo.prev_stone_hash;
        self.prisoners = undo.prev_prisoners;
        self.sync_reserve(Side::First);
        self.sync_reserve(Side::Second);
        self.side_to_move = undo.mover;
        self.consecutive_passes = undo.prev_consecutive_passes;
        self.ko_index = undo.prev_ko_index;
        self.last_move = undo.prev_last_move;
    }

    #[inline]
    fn sync_reserve(&mut self, side: Side) {
        let s = side.index();
        self.reserve[s][0].count = self.prisoners[s].min(u8::MAX as u16) as u8;
    }
}

impl Board for GoBoard {
    #[inline]
    fn geometry(&self) -> BoardGeometry {
        self.grid.geometry()
    }

    #[inline]
    fn piece_at_view(&self, coord: Coord) -> Option<PieceView> {
        self.grid.piece_at_view(coord)
    }

    #[inline]
    fn reserve_slots(&self, side: Side) -> &[ReserveSlot] {
        let s = side.index();
        if self.prisoners[s] == 0 {
            &[]
        } else {
            &self.reserve[s]
        }
    }

    #[inline]
    fn zobrist_hash(&self) -> u64 {
        let mut h = self.stone_hash;
        if self.side_to_move == Side::Second {
            h ^= ZOBRIST.side_to_move;
        }
        h ^= ZOBRIST.pass_count[(self.consecutive_passes as usize).min(2)];
        h
    }

    #[inline]
    fn col_label(&self, col: u8) -> crate::core::InlineText<4> {
        const GO_COLS: [u8; 19] = *b"ABCDEFGHJKLMNOPQRST";
        let mut out = crate::core::InlineText::<4>::new();
        let idx = (col as usize).min(GO_COLS.len() - 1);
        out.push_char(GO_COLS[idx] as char);
        out
    }

    #[inline]
    fn format_coord(&self, coord: Coord) -> crate::core::InlineText<8> {
        super::notation::format_go_coord(coord, self.size)
    }

    #[inline]
    fn is_star_point(&self, coord: Coord) -> bool {
        self.size
            .star_points()
            .iter()
            .any(|&(r, c)| r == coord.row && c == coord.col)
    }
}

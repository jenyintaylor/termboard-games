//! 9x9 `ShogiBoard` implementing `core::Board` with incremental Zobrist hashing and hand reserves.

use crate::core::{
    Action, Board, BoardGeometry, Coord, GridBoard, Piece, PieceView, ReserveSlot, Side,
    TopologyKind,
};

use super::piece::{HandPieceKind, ShogiPiece, ShogiPieceKind, HAND_KIND_COUNT};
use super::zobrist::{MAX_HAND_COUNT, SHOGI_SQUARES, ZOBRIST};

/// Immutable 9x9 cell-based board geometry for Japanese Shogi.
pub const SHOGI_GEOMETRY: BoardGeometry = BoardGeometry::new(9, 9, TopologyKind::Cells);

/// Compact stack-allocated undo record for O(1) reversible `make_move` / `unmake_move`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct UndoEntry {
    /// Applied board move or drop action.
    pub action: Action,
    /// Original moving or dropped piece before promotion.
    pub moved_piece: ShogiPiece,
    /// Resulting piece kind placed on the destination square.
    pub placed_kind: ShogiPieceKind,
    /// Captured opponent piece on the destination square, if any.
    pub captured_piece: Option<ShogiPiece>,
    /// Incremental Zobrist hash prior to the action.
    pub prev_hash: u64,
    /// Move counter prior to the action.
    pub prev_move_number: u16,
    /// Cached king coordinates prior to the action.
    pub prev_king_coords: [Option<Coord>; 2],
}

/// Complete 9x9 Shogi position including board grid, captured hands, and incremental Zobrist hash.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ShogiBoard {
    grid: GridBoard<ShogiPiece, SHOGI_SQUARES>,
    side_to_move: Side,
    hands: [[u8; HAND_KIND_COUNT]; 2],
    reserve_cache: [[ReserveSlot; HAND_KIND_COUNT]; 2],
    reserve_len: [u8; 2],
    king_coords: [Option<Coord>; 2],
    pawn_file_counts: [[u8; 9]; 2],
    move_number: u16,
    hash: u64,
}

impl Default for ShogiBoard {
    fn default() -> Self {
        Self::empty()
    }
}

impl ShogiBoard {
    /// Creates an empty 9x9 Shogi board with Sente (`Side::First`) to move.
    pub fn empty() -> Self {
        let placeholder = ReserveSlot {
            piece: ShogiPiece::new(Side::First, ShogiPieceKind::Pawn).to_view(),
            count: 0,
        };
        Self {
            grid: GridBoard::new(SHOGI_GEOMETRY),
            side_to_move: Side::First,
            hands: [[0; HAND_KIND_COUNT]; 2],
            reserve_cache: [[placeholder; HAND_KIND_COUNT]; 2],
            reserve_len: [0; 2],
            king_coords: [None; 2],
            pawn_file_counts: [[0; 9]; 2],
            move_number: 1,
            hash: 0,
        }
    }

    /// Returns the 9x9 Shogi board geometry.
    #[inline]
    pub const fn geometry(&self) -> BoardGeometry {
        SHOGI_GEOMETRY
    }

    /// Returns the piece occupying `coord`, if any.
    #[inline]
    pub fn get(&self, coord: Coord) -> Option<ShogiPiece> {
        self.grid.get(coord)
    }

    /// Returns the piece at validated flat square index (`0..81`).
    #[inline]
    pub fn get_index(&self, index: usize) -> Option<ShogiPiece> {
        self.grid.get_index(index)
    }

    /// Returns a zero-allocation iterator over occupied `(Coord, ShogiPiece)` cells.
    #[inline]
    pub fn iter_occupied(&self) -> impl Iterator<Item = (Coord, ShogiPiece)> + '_ {
        self.grid.iter_occupied()
    }

    /// Returns the side whose turn it is to move (`First` = Sente, `Second` = Gote).
    #[inline]
    pub const fn side_to_move(&self) -> Side {
        self.side_to_move
    }

    /// Sets the active side to move, keeping the incremental Zobrist hash exact.
    #[inline]
    pub fn set_side_to_move(&mut self, side: Side) {
        if self.side_to_move != side {
            self.side_to_move = side;
            self.hash ^= ZOBRIST.side_to_move;
        }
    }

    /// Returns the current 1-based move counter.
    #[inline]
    pub const fn move_number(&self) -> u16 {
        self.move_number
    }

    /// Sets the 1-based move counter.
    #[inline]
    pub fn set_move_number(&mut self, move_number: u16) {
        self.move_number = move_number.max(1);
    }

    /// Returns the cached king coordinate for `side`, if present.
    #[inline]
    pub const fn king_coord(&self, side: Side) -> Option<Coord> {
        self.king_coords[side.index()]
    }

    /// Returns the count of unpromoted pawns of `side` currently on file `col`.
    #[inline]
    pub const fn unpromoted_pawn_count(&self, side: Side, col: u8) -> u8 {
        if col < 9 {
            self.pawn_file_counts[side.index()][col as usize]
        } else {
            0
        }
    }

    /// Returns the count of `kind` held in `side`'s captured hand.
    #[inline]
    pub const fn hand_count(&self, side: Side, kind: HandPieceKind) -> u8 {
        self.hands[side.index()][kind.index()]
    }

    /// Returns the full 7-slot hand count array for `side`.
    #[inline]
    pub const fn hand_counts(&self, side: Side) -> [u8; HAND_KIND_COUNT] {
        self.hands[side.index()]
    }

    /// Returns true if `side` holds at least one captured piece in hand.
    #[inline]
    pub fn has_any_hand_piece(&self, side: Side) -> bool {
        self.reserve_len[side.index()] > 0
    }

    /// Sets a hand piece count directly, updating incremental Zobrist hash and reserve cache.
    pub fn set_hand_count(&mut self, side: Side, kind: HandPieceKind, count: u8) {
        let clamped = count.min(MAX_HAND_COUNT as u8);
        let s = side.index();
        let h = kind.index();
        let prev = self.hands[s][h];
        if prev != clamped {
            self.hash ^= ZOBRIST.hand[s][h][prev as usize];
            self.hash ^= ZOBRIST.hand[s][h][clamped as usize];
            self.hands[s][h] = clamped;
            self.rebuild_reserve_cache(side);
        }
    }

    /// Sets or clears a piece at `coord`, updating cached king, pawn file counts, and Zobrist hash.
    pub fn set_piece(&mut self, coord: Coord, piece: Option<ShogiPiece>) {
        if !SHOGI_GEOMETRY.in_bounds(coord) {
            return;
        }
        if let Some(old) = self.grid.get(coord) {
            self.remove_board_piece(coord, old);
        }
        if let Some(new_piece) = piece {
            self.place_board_piece(coord, new_piece);
        }
    }

    /// Recomputes the full Zobrist hash from scratch for parity verification.
    pub fn compute_full_hash(&self) -> u64 {
        let mut h = 0u64;
        for (coord, piece) in self.grid.iter_occupied() {
            let sq = (coord.row as usize) * 9 + (coord.col as usize);
            h ^= ZOBRIST.piece[piece.side.index()][piece.kind.id() as usize][sq];
        }
        for side in [Side::First, Side::Second] {
            let s = side.index();
            for hk in HandPieceKind::ALL {
                let count = self.hands[s][hk.index()] as usize;
                h ^= ZOBRIST.hand[s][hk.index()][count];
            }
        }
        if self.side_to_move == Side::Second {
            h ^= ZOBRIST.side_to_move;
        }
        h
    }

    /// Returns signed material balance in standard UI points (`First - Second`, board + hands).
    pub fn material_delta(&self) -> i32 {
        let mut delta = 0i32;
        for (_, piece) in self.grid.iter_occupied() {
            let val = piece.kind.material_value() as i32;
            match piece.side {
                Side::First => delta += val,
                Side::Second => delta -= val,
            }
        }
        for hk in HandPieceKind::ALL {
            let val = hk.to_piece_kind().material_value() as i32;
            delta += (self.hands[Side::First.index()][hk.index()] as i32) * val;
            delta -= (self.hands[Side::Second.index()][hk.index()] as i32) * val;
        }
        delta
    }

    /// Applies a board move or drop action without heap allocation, returning an `UndoEntry`.
    pub fn make_move(&mut self, action: Action) -> Option<UndoEntry> {
        let us = self.side_to_move;
        let prev_hash = self.hash;
        let prev_move_number = self.move_number;
        let prev_king_coords = self.king_coords;

        match action {
            Action::Move {
                from,
                to,
                promotion,
            } => {
                let moved = self.grid.get(from)?;
                if moved.side != us || !SHOGI_GEOMETRY.in_bounds(to) {
                    return None;
                }
                let captured = self.grid.get(to);
                if let Some(cap) = captured {
                    if cap.side == us {
                        return None;
                    }
                }
                let placed_kind = match promotion {
                    None => moved.kind,
                    Some(pid) => {
                        let requested = ShogiPieceKind::from_id(pid)?;
                        if requested == moved.kind {
                            moved.kind
                        } else if moved.kind.promote() == Some(requested) {
                            requested
                        } else {
                            return None;
                        }
                    }
                };

                self.remove_board_piece(from, moved);
                if let Some(cap) = captured {
                    self.remove_board_piece(to, cap);
                    if let Some(hk) = cap.kind.hand_kind() {
                        self.adjust_hand_delta(us, hk, 1);
                    }
                }
                let placed = ShogiPiece::new(us, placed_kind);
                self.place_board_piece(to, placed);

                self.side_to_move = us.opponent();
                self.hash ^= ZOBRIST.side_to_move;
                self.move_number = self.move_number.saturating_add(1);

                Some(UndoEntry {
                    action,
                    moved_piece: moved,
                    placed_kind,
                    captured_piece: captured,
                    prev_hash,
                    prev_move_number,
                    prev_king_coords,
                })
            }
            Action::Drop { piece_kind, to } => {
                let hk = HandPieceKind::from_kind_id(piece_kind)?;
                if !SHOGI_GEOMETRY.in_bounds(to) || self.grid.get(to).is_some() {
                    return None;
                }
                if self.hands[us.index()][hk.index()] == 0 {
                    return None;
                }

                self.adjust_hand_delta(us, hk, -1);
                let placed_kind = hk.to_piece_kind();
                let placed = ShogiPiece::new(us, placed_kind);
                self.place_board_piece(to, placed);

                self.side_to_move = us.opponent();
                self.hash ^= ZOBRIST.side_to_move;
                self.move_number = self.move_number.saturating_add(1);

                Some(UndoEntry {
                    action,
                    moved_piece: placed,
                    placed_kind,
                    captured_piece: None,
                    prev_hash,
                    prev_move_number,
                    prev_king_coords,
                })
            }
            Action::Place { .. } | Action::Pass | Action::Resign => None,
        }
    }

    /// Reverts a previous `make_move` restoring board, hands, reserves, and Zobrist hash bit-for-bit.
    pub fn unmake_move(&mut self, undo: UndoEntry) {
        let us = self.side_to_move.opponent();
        self.side_to_move = us;
        self.move_number = undo.prev_move_number;
        self.king_coords = undo.prev_king_coords;

        match undo.action {
            Action::Move { from, to, .. } => {
                let placed = ShogiPiece::new(us, undo.placed_kind);
                self.restore_cell(to, undo.captured_piece, Some(placed));
                if let Some(hk) = undo.captured_piece.and_then(|c| c.kind.hand_kind()) {
                    self.hands[us.index()][hk.index()] -= 1;
                    self.rebuild_reserve_cache(us);
                }
                self.restore_cell(from, Some(undo.moved_piece), None);
            }
            Action::Drop { piece_kind, to } => {
                self.restore_cell(to, None, Some(undo.moved_piece));
                if let Some(hk) = HandPieceKind::from_kind_id(piece_kind) {
                    self.hands[us.index()][hk.index()] += 1;
                    self.rebuild_reserve_cache(us);
                }
            }
            Action::Place { .. } | Action::Pass | Action::Resign => {}
        }

        self.hash = undo.prev_hash;
    }

    /// Toggles side to move for null-move pruning without modifying pieces.
    #[inline]
    pub fn make_null_move(&mut self) {
        self.side_to_move = self.side_to_move.opponent();
        self.hash ^= ZOBRIST.side_to_move;
    }

    /// Reverts a previous `make_null_move`.
    #[inline]
    pub fn unmake_null_move(&mut self) {
        self.side_to_move = self.side_to_move.opponent();
        self.hash ^= ZOBRIST.side_to_move;
    }

    /// Returns true if `side` has at least one non-king piece on the board or in hand.
    pub fn has_non_king_material(&self, side: Side) -> bool {
        if self.reserve_len[side.index()] > 0 {
            return true;
        }
        for (_, p) in self.grid.iter_occupied() {
            if p.side == side && p.kind != ShogiPieceKind::King {
                return true;
            }
        }
        false
    }

    #[inline]
    fn place_board_piece(&mut self, coord: Coord, piece: ShogiPiece) {
        let sq = (coord.row as usize) * 9 + (coord.col as usize);
        self.grid.set_index(sq, Some(piece));
        self.hash ^= ZOBRIST.piece[piece.side.index()][piece.kind.id() as usize][sq];
        if piece.kind == ShogiPieceKind::King {
            self.king_coords[piece.side.index()] = Some(coord);
        } else if piece.kind == ShogiPieceKind::Pawn {
            self.pawn_file_counts[piece.side.index()][coord.col as usize] += 1;
        }
    }

    #[inline]
    fn remove_board_piece(&mut self, coord: Coord, piece: ShogiPiece) {
        let sq = (coord.row as usize) * 9 + (coord.col as usize);
        self.grid.set_index(sq, None);
        self.hash ^= ZOBRIST.piece[piece.side.index()][piece.kind.id() as usize][sq];
        if piece.kind == ShogiPieceKind::King && self.king_coords[piece.side.index()] == Some(coord)
        {
            self.king_coords[piece.side.index()] = None;
        } else if piece.kind == ShogiPieceKind::Pawn {
            self.pawn_file_counts[piece.side.index()][coord.col as usize] -= 1;
        }
    }

    #[inline]
    fn restore_cell(&mut self, coord: Coord, piece: Option<ShogiPiece>, prev: Option<ShogiPiece>) {
        if let Some(old) = prev {
            if old.kind == ShogiPieceKind::Pawn {
                self.pawn_file_counts[old.side.index()][coord.col as usize] -= 1;
            }
        }
        let sq = (coord.row as usize) * 9 + (coord.col as usize);
        self.grid.set_index(sq, piece);
        if let Some(new_p) = piece {
            if new_p.kind == ShogiPieceKind::Pawn {
                self.pawn_file_counts[new_p.side.index()][coord.col as usize] += 1;
            }
        }
    }

    #[inline]
    fn adjust_hand_delta(&mut self, side: Side, kind: HandPieceKind, delta: i8) {
        let s = side.index();
        let h = kind.index();
        let old = self.hands[s][h];
        let new = (old as i16 + delta as i16).clamp(0, MAX_HAND_COUNT as i16) as u8;
        self.hash ^= ZOBRIST.hand[s][h][old as usize];
        self.hash ^= ZOBRIST.hand[s][h][new as usize];
        self.hands[s][h] = new;
        self.rebuild_reserve_cache(side);
    }

    fn rebuild_reserve_cache(&mut self, side: Side) {
        let s = side.index();
        let placeholder = ReserveSlot {
            piece: ShogiPiece::new(Side::First, ShogiPieceKind::Pawn).to_view(),
            count: 0,
        };
        let mut len = 0usize;
        for hk in HandPieceKind::ALL {
            let count = self.hands[s][hk.index()];
            if count > 0 {
                self.reserve_cache[s][len] = ReserveSlot {
                    piece: ShogiPiece::new(side, hk.to_piece_kind()).to_view(),
                    count,
                };
                len += 1;
            }
        }
        for slot in &mut self.reserve_cache[s][len..] {
            *slot = placeholder;
        }
        self.reserve_len[s] = len as u8;
    }
}

impl Board for ShogiBoard {
    #[inline]
    fn geometry(&self) -> BoardGeometry {
        SHOGI_GEOMETRY
    }

    #[inline]
    fn piece_at_view(&self, coord: Coord) -> Option<PieceView> {
        self.grid.get(coord).map(|p| p.to_view())
    }

    #[inline]
    fn reserve_slots(&self, side: Side) -> &[ReserveSlot] {
        let s = side.index();
        &self.reserve_cache[s][..self.reserve_len[s] as usize]
    }

    #[inline]
    fn zobrist_hash(&self) -> u64 {
        self.hash
    }
}

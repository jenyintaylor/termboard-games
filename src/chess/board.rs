//! Chess board state built on `GridBoard<ChessPiece, 64>` with O(1) make/unmake.

use crate::core::{
    Action, Board, BoardGeometry, Coord, GridBoard, Piece, PieceView, Side, TopologyKind,
};

use super::attacks;
use super::piece::{ChessPiece, ChessPieceKind};
use super::zobrist::ZOBRIST;

/// White kingside castling bit.
pub const CASTLE_WK: u8 = 0b0001;
/// White queenside castling bit.
pub const CASTLE_WQ: u8 = 0b0010;
/// Black kingside castling bit.
pub const CASTLE_BK: u8 = 0b0100;
/// Black queenside castling bit.
pub const CASTLE_BQ: u8 = 0b1000;

/// Canonical 8x8 cell-topology geometry for Chess.
pub const CHESS_GEOMETRY: BoardGeometry = BoardGeometry::new(8, 8, TopologyKind::Cells);

const CASTLING_MASK: [u8; 64] = build_castling_mask();

const fn build_castling_mask() -> [u8; 64] {
    let mut table = [0b1111u8; 64];
    table[0] &= !CASTLE_BQ;
    table[4] &= !(CASTLE_BK | CASTLE_BQ);
    table[7] &= !CASTLE_BK;
    table[56] &= !CASTLE_WQ;
    table[60] &= !(CASTLE_WK | CASTLE_WQ);
    table[63] &= !CASTLE_WK;
    table
}

/// Compact stack record enabling exact O(1) reversal of a chess move.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct UndoEntry {
    /// Original piece before movement (and before promotion).
    pub moved_piece: ChessPiece,
    /// Captured piece, if any (including en passant victim).
    pub captured_piece: Option<ChessPiece>,
    /// Coordinate from which the captured piece was removed.
    pub captured_coord: Coord,
    /// Castling rights prior to the move.
    pub prev_castling: u8,
    /// En passant target square prior to the move.
    pub prev_ep: Option<Coord>,
    /// Half-move reversible clock prior to the move.
    pub prev_halfmove: u16,
    /// Full-move counter prior to the move.
    pub prev_fullmove: u16,
    /// Zobrist hash prior to the move.
    pub prev_hash: u64,
    /// Whether this move castled and shifted a rook.
    pub was_castle: bool,
    /// Rook origin square for castling reversal.
    pub rook_from: Coord,
    /// Rook destination square for castling reversal.
    pub rook_to: Coord,
}

/// Complete chess board state wrapping `GridBoard<ChessPiece, 64>` with incremental hashing.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ChessBoard {
    grid: GridBoard<ChessPiece, 64>,
    side_to_move: Side,
    castling_rights: u8,
    en_passant: Option<Coord>,
    halfmove_clock: u16,
    fullmove_number: u16,
    king_coords: [Coord; 2],
    hash: u64,
}

impl ChessBoard {
    /// Creates an empty chess board with default metadata.
    pub fn empty() -> Self {
        let mut board = Self {
            grid: GridBoard::new(CHESS_GEOMETRY),
            side_to_move: Side::First,
            castling_rights: 0,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
            king_coords: [Coord::new(7, 4), Coord::new(0, 4)],
            hash: 0,
        };
        board.hash = board.compute_full_hash();
        board
    }

    /// Returns the underlying generic `GridBoard`.
    #[inline]
    pub const fn grid(&self) -> &GridBoard<ChessPiece, 64> {
        &self.grid
    }

    /// Reads the chess piece at `coord`, if any.
    #[inline]
    pub fn get(&self, coord: Coord) -> Option<ChessPiece> {
        self.grid.get(coord)
    }

    /// Reads the chess piece at flat index `0..64`.
    #[inline]
    pub fn get_index(&self, index: usize) -> Option<ChessPiece> {
        self.grid.get_index(index)
    }

    /// Returns the active side to move.
    #[inline]
    pub const fn side_to_move(&self) -> Side {
        self.side_to_move
    }

    /// Sets the active side to move and refreshes the Zobrist hash.
    pub fn set_side_to_move(&mut self, side: Side) {
        if self.side_to_move != side {
            self.side_to_move = side;
            self.hash ^= ZOBRIST.side_to_move;
        }
    }

    /// Returns the 4-bit castling rights mask.
    #[inline]
    pub const fn castling_rights(&self) -> u8 {
        self.castling_rights
    }

    /// Sets castling rights (`0..16`) and updates Zobrist hash incrementally.
    pub fn set_castling_rights(&mut self, rights: u8) {
        let masked = rights & 0b1111;
        if self.castling_rights != masked {
            self.hash ^= ZOBRIST.castling[self.castling_rights as usize];
            self.castling_rights = masked;
            self.hash ^= ZOBRIST.castling[self.castling_rights as usize];
        }
    }

    /// Returns the current en passant target square, if set.
    #[inline]
    pub const fn en_passant(&self) -> Option<Coord> {
        self.en_passant
    }

    /// Sets the en passant target square and updates Zobrist hash incrementally.
    pub fn set_en_passant(&mut self, ep: Option<Coord>) {
        if let Some(prev) = self.en_passant {
            self.hash ^= ZOBRIST.ep_file[prev.col as usize];
        }
        self.en_passant = ep;
        if let Some(next) = self.en_passant {
            self.hash ^= ZOBRIST.ep_file[next.col as usize];
        }
    }

    /// Returns the half-move reversible clock.
    #[inline]
    pub const fn halfmove_clock(&self) -> u16 {
        self.halfmove_clock
    }

    /// Sets the half-move reversible clock.
    #[inline]
    pub fn set_halfmove_clock(&mut self, clock: u16) {
        self.halfmove_clock = clock;
    }

    /// Returns the 1-based full-move number.
    #[inline]
    pub const fn fullmove_number(&self) -> u16 {
        self.fullmove_number
    }

    /// Sets the 1-based full-move number.
    #[inline]
    pub fn set_fullmove_number(&mut self, fullmove: u16) {
        self.fullmove_number = fullmove.max(1);
    }

    /// Returns the cached coordinate of `side`'s king.
    #[inline]
    pub const fn king_coord(&self, side: Side) -> Coord {
        self.king_coords[side.index()]
    }

    /// Places or clears a piece at `coord`, syncing cached king coordinates and Zobrist hash.
    pub fn set_piece(&mut self, coord: Coord, piece: Option<ChessPiece>) {
        let Some(idx) = CHESS_GEOMETRY.index_of(coord) else {
            return;
        };
        if let Some(old) = self.grid.get_index(idx) {
            self.hash ^= ZOBRIST.pieces[old.side.index()][old.kind.index()][idx];
        }
        self.grid.set_index(idx, piece);
        if let Some(new_p) = piece {
            self.hash ^= ZOBRIST.pieces[new_p.side.index()][new_p.kind.index()][idx];
            if new_p.kind == ChessPieceKind::King {
                self.king_coords[new_p.side.index()] = coord;
            }
        }
    }

    /// Recomputes the full Zobrist hash from scratch for verification and initialization.
    pub fn compute_full_hash(&self) -> u64 {
        let mut h = ZOBRIST.castling[self.castling_rights as usize];
        if self.side_to_move == Side::Second {
            h ^= ZOBRIST.side_to_move;
        }
        if let Some(ep) = self.en_passant {
            h ^= ZOBRIST.ep_file[ep.col as usize];
        }
        for (coord, p) in self.grid.iter_occupied() {
            let idx = (coord.row as usize) * 8 + (coord.col as usize);
            h ^= ZOBRIST.pieces[p.side.index()][p.kind.index()][idx];
        }
        h
    }

    /// Returns true if `sq` is attacked by any piece belonging to `by_side`.
    #[inline]
    pub fn is_square_attacked(&self, sq: Coord, by_side: Side) -> bool {
        attacks::is_square_attacked(self, sq, by_side)
    }

    /// Returns true if `side`'s king is currently attacked.
    #[inline]
    pub fn in_check(&self, side: Side) -> bool {
        self.is_square_attacked(self.king_coords[side.index()], side.opponent())
    }

    /// Applies a pseudo-legal move in place and returns an O(1) `UndoEntry`.
    pub fn make_move(&mut self, action: Action) -> Option<UndoEntry> {
        let Action::Move {
            from,
            to,
            promotion,
        } = action
        else {
            return None;
        };
        let moved_piece = self.get(from)?;
        let from_idx = CHESS_GEOMETRY.index_of(from)?;
        let to_idx = CHESS_GEOMETRY.index_of(to)?;

        let prev_castling = self.castling_rights;
        let prev_ep = self.en_passant;
        let prev_halfmove = self.halfmove_clock;
        let prev_fullmove = self.fullmove_number;
        let prev_hash = self.hash;

        if let Some(ep) = self.en_passant {
            self.hash ^= ZOBRIST.ep_file[ep.col as usize];
            self.en_passant = None;
        }

        let mut captured_coord = to;
        let mut captured_piece = self.get(to);
        if moved_piece.kind == ChessPieceKind::Pawn
            && prev_ep == Some(to)
            && captured_piece.is_none()
        {
            captured_coord = Coord::new(from.row, to.col);
            captured_piece = self.get(captured_coord);
            self.set_piece(captured_coord, None);
        }

        let placed_piece = match promotion.and_then(ChessPieceKind::from_id) {
            Some(kind) if moved_piece.kind == ChessPieceKind::Pawn && kind.is_valid_promotion() => {
                ChessPiece::promoted(moved_piece.side, kind)
            }
            _ => moved_piece,
        };

        self.set_piece(from, None);
        self.set_piece(to, Some(placed_piece));

        let mut was_castle = false;
        let mut rook_from = from;
        let mut rook_to = to;
        if moved_piece.kind == ChessPieceKind::King && from.col.abs_diff(to.col) == 2 {
            was_castle = true;
            if to.col == 6 {
                rook_from = Coord::new(from.row, 7);
                rook_to = Coord::new(from.row, 5);
            } else {
                rook_from = Coord::new(from.row, 0);
                rook_to = Coord::new(from.row, 3);
            }
            let rook = self.get(rook_from);
            self.set_piece(rook_from, None);
            self.set_piece(rook_to, rook);
        }

        if moved_piece.kind == ChessPieceKind::Pawn && from.row.abs_diff(to.row) == 2 {
            let mid_row = (from.row + to.row) / 2;
            let ep = Coord::new(mid_row, from.col);
            self.en_passant = Some(ep);
            self.hash ^= ZOBRIST.ep_file[ep.col as usize];
        }

        let new_castling = self.castling_rights & CASTLING_MASK[from_idx] & CASTLING_MASK[to_idx];
        if new_castling != self.castling_rights {
            self.hash ^= ZOBRIST.castling[self.castling_rights as usize];
            self.castling_rights = new_castling;
            self.hash ^= ZOBRIST.castling[self.castling_rights as usize];
        }

        if moved_piece.kind == ChessPieceKind::Pawn || captured_piece.is_some() {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock = self.halfmove_clock.saturating_add(1);
        }
        if self.side_to_move == Side::Second {
            self.fullmove_number = self.fullmove_number.saturating_add(1);
        }
        self.side_to_move = self.side_to_move.opponent();
        self.hash ^= ZOBRIST.side_to_move;

        Some(UndoEntry {
            moved_piece,
            captured_piece,
            captured_coord,
            prev_castling,
            prev_ep,
            prev_halfmove,
            prev_fullmove,
            prev_hash,
            was_castle,
            rook_from,
            rook_to,
        })
    }

    /// Reverts a move in O(1) time using its paired `UndoEntry`.
    pub fn unmake_move(&mut self, action: Action, undo: UndoEntry) {
        let Action::Move { from, to, .. } = action else {
            return;
        };
        self.side_to_move = self.side_to_move.opponent();
        if undo.was_castle {
            let rook = self.grid.take(undo.rook_to);
            self.grid.set(undo.rook_from, rook);
        }
        self.grid.set(to, None);
        self.grid.set(from, Some(undo.moved_piece));
        if undo.moved_piece.kind == ChessPieceKind::King {
            self.king_coords[undo.moved_piece.side.index()] = from;
        }
        if let Some(cap) = undo.captured_piece {
            self.grid.set(undo.captured_coord, Some(cap));
        }
        self.castling_rights = undo.prev_castling;
        self.en_passant = undo.prev_ep;
        self.halfmove_clock = undo.prev_halfmove;
        self.fullmove_number = undo.prev_fullmove;
        self.hash = undo.prev_hash;
    }

    /// Applies a null move (side flip + clear en passant) for search pruning.
    #[inline]
    pub fn make_null_move(&mut self) -> (Option<Coord>, u64) {
        let prev_ep = self.en_passant;
        let prev_hash = self.hash;
        if let Some(ep) = self.en_passant.take() {
            self.hash ^= ZOBRIST.ep_file[ep.col as usize];
        }
        self.side_to_move = self.side_to_move.opponent();
        self.hash ^= ZOBRIST.side_to_move;
        (prev_ep, prev_hash)
    }

    /// Reverts a null move in O(1) time.
    #[inline]
    pub fn unmake_null_move(&mut self, prev_ep: Option<Coord>, prev_hash: u64) {
        self.side_to_move = self.side_to_move.opponent();
        self.en_passant = prev_ep;
        self.hash = prev_hash;
    }

    /// Returns true if `side` holds at least one knight, bishop, rook, or queen.
    #[inline]
    pub fn has_non_pawn_material(&self, side: Side) -> bool {
        attacks::has_non_pawn_material(self, side)
    }

    /// Returns true if neither side possesses sufficient mating material.
    #[inline]
    pub fn is_insufficient_material(&self) -> bool {
        attacks::is_insufficient_material(self)
    }

    /// Computes signed material balance (White minus Black) in standard chess points.
    #[inline]
    pub fn material_delta(&self) -> i32 {
        attacks::material_delta(self)
    }
}

impl Board for ChessBoard {
    #[inline]
    fn geometry(&self) -> BoardGeometry {
        CHESS_GEOMETRY
    }

    #[inline]
    fn piece_at_view(&self, coord: Coord) -> Option<PieceView> {
        self.grid.get(coord).map(|p| p.to_view())
    }

    #[inline]
    fn zobrist_hash(&self) -> u64 {
        self.hash
    }
}

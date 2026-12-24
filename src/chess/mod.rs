//! Complete FIDE Chess implementation built on `src/core` abstractions.

pub mod attacks;
pub mod board;
pub mod fen;
pub mod game;
pub mod instructions;
pub mod movegen;
pub mod piece;
pub mod sprites;
pub mod zobrist;

pub use board::{
    ChessBoard, UndoEntry, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ, CHESS_GEOMETRY,
};
pub use fen::{
    algebraic_to_coord, coord_to_algebraic, format_san, format_uci, parse_fen, parse_uci, to_fen,
    START_FEN,
};
pub use game::{ChessGame, MAX_HISTORY_PLIES};
pub use instructions::{CHESS_DESCRIPTOR, CHESS_INSTRUCTIONS};
pub use movegen::{generate_legal_captures, generate_legal_moves, generate_legal_moves_ref, perft};
pub use piece::{ChessPiece, ChessPieceKind, PROMOTION_CHOICES};
pub use zobrist::ZOBRIST;

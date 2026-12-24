//! Complete 9x9 Japanese Shogi rules (`ShogiPiece`, `ShogiBoard`, `ShogiGame`) and `ShogiAgent`.

pub mod agent;
pub mod attacks;
pub mod board;
pub mod eval;
pub mod game;
mod hand;
pub mod instructions;
pub mod movegen;
mod ordering;
pub mod piece;
mod promo;
pub mod search;
pub mod sfen;
pub mod sprites;
pub mod tt;
pub mod zobrist;

pub use agent::ShogiAgent;
pub use attacks::{forward_delta, in_check, in_promotion_zone, is_dead_rank, is_square_attacked};
pub use board::{ShogiBoard, UndoEntry, SHOGI_GEOMETRY};
pub use eval::{board_piece_cp, evaluate, hand_piece_cp};
pub use game::{ShogiGame, MAX_SHOGI_HISTORY_PLIES};
pub use instructions::{SHOGI_DESCRIPTOR, SHOGI_INSTRUCTIONS};
pub use movegen::{
    generate_legal_actions, generate_legal_actions_ref, generate_legal_tactical_moves,
    has_any_legal_action, is_uchifuzume,
};
pub use piece::{HandPieceKind, ShogiPiece, ShogiPieceKind, HAND_KIND_COUNT, SHOGI_KIND_COUNT};
pub use search::{ShogiSearchEngine, MAX_SHOGI_PLY};
pub use sfen::{
    coord_to_shogi, format_shogi_action, format_usi, parse_sfen, parse_usi, shogi_to_coord,
    to_sfen, START_SFEN,
};
pub use tt::{
    pack_action, ShogiTranspositionTable, DEFAULT_SHOGI_TT_MIB, MATE_SCORE, MATE_THRESHOLD,
    MAX_SHOGI_TT_MIB, MIN_SHOGI_TT_MIB,
};
pub use zobrist::{ShogiZobristKeys, MAX_HAND_COUNT, SHOGI_SQUARES, ZOBRIST};

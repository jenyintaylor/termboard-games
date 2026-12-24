//! Complete Go rules (`GoStone`, `GoBoard`, `GoGame`), Tromp-Taylor scoring, SGF, and `GoAgent`.

pub mod agent;
pub mod board;
mod candidates;
pub mod eval;
pub mod game;
mod groups;
pub mod instructions;
pub mod notation;
pub mod piece;
pub mod regions;
pub mod rules;
pub mod search;
pub mod sprites;
pub mod tt;
pub mod types;
pub mod zobrist;

pub use agent::GoAgent;
pub use board::GoBoard;
pub use eval::{evaluate_position, evaluate_terminal, MoveTactics};
pub use game::{GoGame, MAX_GO_HISTORY_PLIES};
pub use instructions::{GO_DESCRIPTOR, GO_INSTRUCTIONS};
pub use notation::{
    export_sgf, format_go_action, format_go_coord, format_komi_halves, parse_go_action,
    parse_go_coord,
};
pub use piece::GoStone;
pub use regions::{is_true_eye, RegionMap};
pub use rules::{
    contains_stone_hash, generate_legal_actions, is_legal_place, is_legal_place_index,
    play_place_superko, score_board, GoScore, DEFAULT_KOMI_HALVES,
};
pub use search::GoSearchEngine;
pub use tt::{GoTranspositionTable, DEFAULT_GO_TT_MIB, MAX_GO_TT_MIB, MIN_GO_TT_MIB};
pub use types::{CellBits, GoSize, GroupInfo, MoveReject, MoveUndo};
pub use zobrist::{GoZobristKeys, MAX_BOARD_CELLS, ZOBRIST};

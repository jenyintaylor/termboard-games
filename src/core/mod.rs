//! Core object-oriented board-game abstractions shared across games.

pub mod action;
pub mod board;
pub mod coord;
pub mod game;
pub mod meta;
pub mod piece;
pub mod player;

pub use action::{Action, ActionList, InlineText, MoveRecord, PromotionChoice, MAX_GAME_ACTIONS};
pub use board::{Board, GridBoard, ReserveSlot};
pub use coord::{BoardGeometry, Coord, TopologyKind};
pub use game::{DrawReason, EndReason, Game, GameError, GameStatus};
pub use meta::{GameDescriptor, GameInstructions, GameTelemetry, InstructionSection};
pub use piece::{Piece, PieceView, Side, SpriteMask};
pub use player::{
    AgentDecision, GameMode, HumanPlayer, MatchSession, Player, PlayerKind, SearchLimits,
    SearchStats,
};

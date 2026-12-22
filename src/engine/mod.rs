//! Bounded Chess AI search engine and `ChessAgent` implementing `core::Player`.

pub mod agent;
pub mod eval;
pub mod ordering;
pub mod quiescence;
pub mod search;
pub mod tt;

pub use agent::ChessAgent;
pub use eval::evaluate;
pub use search::{SearchEngine, MATE_SCORE};
pub use tt::{BoundKind, TranspositionTable, DEFAULT_TT_MIB, MAX_TT_MIB, MIN_TT_MIB};

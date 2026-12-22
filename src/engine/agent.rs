//! Concrete `ChessAgent` actor implementing `core::Player` over `SearchEngine`.

use std::sync::atomic::AtomicBool;

use crate::chess::ChessGame;
use crate::core::{AgentDecision, Game, InlineText, Player, PlayerKind, SearchLimits, Side};

use super::search::SearchEngine;

/// Autonomous Chess player backed by a bounded-memory `SearchEngine`.
pub struct ChessAgent {
    name: InlineText<24>,
    side: Side,
    limits: SearchLimits,
    engine: SearchEngine,
}

impl ChessAgent {
    /// Constructs a `ChessAgent` with explicit search budgets and TT cap in MiB.
    pub fn new(name: &str, side: Side, limits: SearchLimits, tt_mib: usize) -> Self {
        Self {
            name: InlineText::from_str_trunc(name),
            side,
            limits: limits.clamped(),
            engine: SearchEngine::new(tt_mib),
        }
    }

    /// Returns the agent's configured search limits.
    #[inline]
    pub const fn limits(&self) -> SearchLimits {
        self.limits
    }

    /// Updates the agent's search limits safely within bounded ranges.
    #[inline]
    pub fn set_limits(&mut self, limits: SearchLimits) {
        self.limits = limits.clamped();
    }

    /// Returns the fixed transposition table byte allocation.
    #[inline]
    pub fn tt_byte_size(&self) -> usize {
        self.engine.tt_byte_size()
    }
}

impl Player for ChessAgent {
    #[inline]
    fn name(&self) -> &str {
        self.name.as_str()
    }

    #[inline]
    fn kind(&self) -> PlayerKind {
        PlayerKind::Agent
    }

    #[inline]
    fn side(&self) -> Side {
        self.side
    }

    fn choose_action(&mut self, game: &dyn Game, cancel: &AtomicBool) -> Option<AgentDecision> {
        if game.status().is_terminal() {
            return None;
        }
        let chess = game.as_any().downcast_ref::<ChessGame>()?;
        self.engine
            .search(chess.board_ref(), chess.hash_history(), self.limits, cancel)
    }

    fn reset(&mut self) {
        self.engine.reset();
    }
}

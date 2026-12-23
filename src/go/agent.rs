//! Concrete `GoAgent` actor implementing `core::Player` over `GoSearchEngine`.

use std::sync::atomic::AtomicBool;

use crate::core::{AgentDecision, Game, InlineText, Player, PlayerKind, SearchLimits, Side};

use super::game::GoGame;
use super::search::GoSearchEngine;
use super::tt::DEFAULT_GO_TT_MIB;

/// Autonomous Go player backed by a bounded-memory `GoSearchEngine`.
pub struct GoAgent {
    name: InlineText<24>,
    side: Side,
    limits: SearchLimits,
    engine: GoSearchEngine,
}

impl GoAgent {
    /// Constructs a `GoAgent` with explicit search budgets and bounded TT size in MiB.
    pub fn new(name: &str, side: Side, limits: SearchLimits, tt_mib: usize) -> Self {
        Self {
            name: InlineText::from_str_trunc(name),
            side,
            limits: limits.clamped(),
            engine: GoSearchEngine::new(tt_mib),
        }
    }

    /// Constructs a `GoAgent` using the default bounded transposition table size.
    pub fn with_default_tt(name: &str, side: Side, limits: SearchLimits) -> Self {
        Self::new(name, side, limits, DEFAULT_GO_TT_MIB)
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

impl Player for GoAgent {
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
        let go = game.as_any().downcast_ref::<GoGame>()?;
        self.engine.search(
            go.board_ref(),
            go.position_hashes(),
            go.komi_halves(),
            self.limits,
            cancel,
        )
    }

    fn reset(&mut self) {
        self.engine.reset();
    }
}

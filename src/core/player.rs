//! Polymorphic player contract, match modes, search limits, and `MatchSession`.

use std::fmt::Write as _;
use std::sync::atomic::AtomicBool;

use super::action::{Action, InlineText, MoveRecord};
use super::game::{Game, GameError};
use super::piece::Side;

/// Actor category controlling a side in a match.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum PlayerKind {
    /// Controlled interactively via keyboard cursor commands.
    Human,
    /// Controlled autonomously by a search engine or policy agent.
    Agent,
}

/// Supported three-mode match topology.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum GameMode {
    /// Human versus Human.
    HvH,
    /// Engine versus Human with the human controlling `human_side`.
    EvH {
        /// Side assigned to the human player.
        human_side: Side,
    },
    /// Engine versus Engine autonomous match.
    EvE,
}

impl GameMode {
    /// Returns a compact game-agnostic display label for the match mode.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HvH => "HvH",
            Self::EvH {
                human_side: Side::First,
            } => "EvH (You: Side 1)",
            Self::EvH {
                human_side: Side::Second,
            } => "EvH (You: Side 2)",
            Self::EvE => "EvE",
        }
    }

    /// Formats a mode label using the active game's side names without heap allocation.
    pub fn label_for(self, first_label: &str, second_label: &str) -> InlineText<32> {
        let mut out = InlineText::<32>::new();
        match self {
            Self::HvH => out.push_str("HvH"),
            Self::EvH {
                human_side: Side::First,
            } => {
                let _ = write!(out, "EvH (You: {})", first_label);
            }
            Self::EvH {
                human_side: Side::Second,
            } => {
                let _ = write!(out, "EvH (You: {})", second_label);
            }
            Self::EvE => out.push_str("EvE"),
        }
        out
    }

    /// Returns the player kind assigned to `side` under this mode.
    #[inline]
    pub const fn side_kind(self, side: Side) -> PlayerKind {
        match self {
            Self::HvH => PlayerKind::Human,
            Self::EvH { human_side } => {
                if side as u8 == human_side as u8 {
                    PlayerKind::Human
                } else {
                    PlayerKind::Agent
                }
            }
            Self::EvE => PlayerKind::Agent,
        }
    }
}

/// Explicit search resource caps enforced by every agent player.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SearchLimits {
    /// Maximum iterative-deepening search ply depth (`1..=64`).
    pub max_depth: u8,
    /// Wall-clock search budget in milliseconds (`10..=30000`).
    pub max_time_ms: u64,
    /// Hard node cap (`0` means bounded solely by depth and time).
    pub max_nodes: u64,
}

impl SearchLimits {
    /// Clamps limits to safe bounded operating ranges.
    #[inline]
    pub const fn clamped(self) -> Self {
        let depth = if self.max_depth < 1 {
            1
        } else if self.max_depth > 64 {
            64
        } else {
            self.max_depth
        };
        let time_ms = if self.max_time_ms < 10 {
            10
        } else if self.max_time_ms > 30_000 {
            30_000
        } else {
            self.max_time_ms
        };
        Self {
            max_depth: depth,
            max_time_ms: time_ms,
            max_nodes: self.max_nodes,
        }
    }
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            max_depth: 8,
            max_time_ms: 450,
            max_nodes: 0,
        }
    }
}

/// Measured telemetry returned alongside an agent's chosen action.
#[derive(Copy, Clone, Eq, PartialEq, Default, Debug)]
pub struct SearchStats {
    /// Deepest fully or partially searched iteration depth.
    pub depth: u8,
    /// Total search tree nodes visited (including quiescence).
    pub nodes: u64,
    /// Evaluation score from the acting side's perspective in centipawns.
    pub score_cp: i32,
    /// Wall-clock search duration in milliseconds.
    pub elapsed_ms: u64,
    /// Transposition table hits during this search.
    pub tt_hits: u64,
}

/// Complete output of an agent player's turn computation.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct AgentDecision {
    /// Chosen legal action.
    pub action: Action,
    /// Search telemetry for HUD display and benchmarking.
    pub stats: SearchStats,
}

/// Fundamental player object contract implemented by human and AI actors.
pub trait Player: Send {
    /// Returns the player's display name.
    fn name(&self) -> &str;

    /// Returns whether this player is human or an autonomous agent.
    fn kind(&self) -> PlayerKind;

    /// Returns the side controlled by this player.
    fn side(&self) -> Side;

    /// Computes a legal action for autonomous agents, honoring `cancel` promptly.
    fn choose_action(&mut self, game: &dyn Game, cancel: &AtomicBool) -> Option<AgentDecision>;

    /// Resets any per-match internal player state such as transposition caches.
    fn reset(&mut self) {}
}

/// Concrete human player actor whose moves arrive through interactive input.
pub struct HumanPlayer {
    name: InlineText<24>,
    side: Side,
}

impl HumanPlayer {
    /// Constructs a named human player assigned to `side`.
    pub fn new(name: &str, side: Side) -> Self {
        Self {
            name: InlineText::from_str_trunc(name),
            side,
        }
    }
}

impl Player for HumanPlayer {
    #[inline]
    fn name(&self) -> &str {
        self.name.as_str()
    }

    #[inline]
    fn kind(&self) -> PlayerKind {
        PlayerKind::Human
    }

    #[inline]
    fn side(&self) -> Side {
        self.side
    }

    #[inline]
    fn choose_action(&mut self, _game: &dyn Game, _cancel: &AtomicBool) -> Option<AgentDecision> {
        None
    }
}

/// Coordinator object owning an active `Game` and both participating `Player` objects.
pub struct MatchSession {
    game: Box<dyn Game>,
    players: [Option<Box<dyn Player>>; 2],
    names: [InlineText<24>; 2],
    kinds: [PlayerKind; 2],
    mode: GameMode,
}

impl MatchSession {
    /// Creates a new match session binding a game object to two player objects.
    pub fn new(
        game: Box<dyn Game>,
        first_player: Box<dyn Player>,
        second_player: Box<dyn Player>,
        mode: GameMode,
    ) -> Self {
        let names = [
            InlineText::from_str_trunc(first_player.name()),
            InlineText::from_str_trunc(second_player.name()),
        ];
        let kinds = [first_player.kind(), second_player.kind()];
        Self {
            game,
            players: [Some(first_player), Some(second_player)],
            names,
            kinds,
            mode,
        }
    }

    /// Returns an immutable reference to the active game object.
    #[inline]
    pub fn game(&self) -> &dyn Game {
        self.game.as_ref()
    }

    /// Returns a mutable reference to the active game object.
    #[inline]
    pub fn game_mut(&mut self) -> &mut dyn Game {
        self.game.as_mut()
    }

    /// Returns the configured match mode.
    #[inline]
    pub const fn mode(&self) -> GameMode {
        self.mode
    }

    /// Returns the display name of the player controlling `side` even while checked out.
    #[inline]
    pub fn player_name(&self, side: Side) -> &str {
        self.names[side.index()].as_str()
    }

    /// Returns the kind (`Human`/`Agent`) of the player controlling `side`.
    #[inline]
    pub const fn player_kind(&self, side: Side) -> PlayerKind {
        self.kinds[side.index()]
    }

    /// Returns the player controlling `side`, or `None` while checked out to a worker.
    #[inline]
    pub fn player_for(&self, side: Side) -> Option<&dyn Player> {
        self.players[side.index()].as_deref()
    }

    /// Returns the player whose turn it currently is, or `None` while checked out.
    #[inline]
    pub fn active_player(&self) -> Option<&dyn Player> {
        self.player_for(self.game.side_to_move())
    }

    /// Returns a mutable reference to the active player, or `None` while checked out.
    #[inline]
    pub fn active_player_mut(&mut self) -> Option<&mut (dyn Player + 'static)> {
        let idx = self.game.side_to_move().index();
        self.players[idx].as_deref_mut()
    }

    /// Checks out `side`'s player object for isolated background thread execution.
    #[inline]
    pub fn checkout_player(&mut self, side: Side) -> Option<Box<dyn Player>> {
        self.players[side.index()].take()
    }

    /// Returns a previously checked-out player object back to `side`.
    #[inline]
    pub fn checkin_player(&mut self, side: Side, player: Box<dyn Player>) {
        self.players[side.index()] = Some(player);
    }

    /// Returns true if the match is still running and the active player is human.
    #[inline]
    pub fn is_human_turn(&self) -> bool {
        !self.game.status().is_terminal()
            && self.player_kind(self.game.side_to_move()) == PlayerKind::Human
    }

    /// Returns true if the match is still running and the active player is an agent.
    #[inline]
    pub fn is_agent_turn(&self) -> bool {
        !self.game.status().is_terminal()
            && self.player_kind(self.game.side_to_move()) == PlayerKind::Agent
    }

    /// Applies an action to the underlying game object.
    #[inline]
    pub fn apply_action(&mut self, action: Action) -> Result<MoveRecord, GameError> {
        self.game.apply_action(action)
    }

    /// Undoes the last action on the underlying game object.
    #[inline]
    pub fn undo_last(&mut self) -> bool {
        self.game.undo_last()
    }

    /// Resets both participating players' internal state when checked in.
    pub fn reset_players(&mut self) {
        if let Some(p) = self.players[0].as_deref_mut() {
            p.reset();
        }
        if let Some(p) = self.players[1].as_deref_mut() {
            p.reset();
        }
    }
}

//! Polymorphic game contract governing rules, legality, history, and status.

use std::any::Any;
use std::fmt;

use super::action::{Action, ActionList, MoveRecord, PromotionChoice, MAX_GAME_ACTIONS};
use super::board::Board;
use super::coord::Coord;
use super::meta::{GameInstructions, GameTelemetry};
use super::piece::Side;

/// Reason a match ended decisively for one side.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum EndReason {
    /// Losing king has no legal escape from check.
    Checkmate,
    /// Opponent resigned the match.
    Resignation,
    /// Winner prevailed on territory or score (Go).
    Territory,
    /// Opponent exhausted its time budget.
    Timeout,
    /// Opponent forfeited due to an illegal move protocol breach.
    IllegalForfeit,
}

impl fmt::Display for EndReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checkmate => f.write_str("Checkmate"),
            Self::Resignation => f.write_str("Resignation"),
            Self::Territory => f.write_str("Territory"),
            Self::Timeout => f.write_str("Timeout"),
            Self::IllegalForfeit => f.write_str("Forfeit"),
        }
    }
}

/// Reason a match ended in a draw.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum DrawReason {
    /// Side to move has no legal actions and is not in check.
    Stalemate,
    /// Half-move reversible clock reached 100 plies.
    FiftyMoveRule,
    /// Same position occurred three times.
    ThreefoldRepetition,
    /// Neither side has sufficient mating material.
    InsufficientMaterial,
    /// Both sides agreed to a draw.
    MutualAgreement,
    /// Repeated game cycle (Shogi Sennichite / Go superko draw).
    Repetition,
}

impl fmt::Display for DrawReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stalemate => f.write_str("Stalemate"),
            Self::FiftyMoveRule => f.write_str("50-Move Rule"),
            Self::ThreefoldRepetition => f.write_str("Threefold Repetition"),
            Self::InsufficientMaterial => f.write_str("Insufficient Material"),
            Self::MutualAgreement => f.write_str("Agreement"),
            Self::Repetition => f.write_str("Repetition"),
        }
    }
}

/// Current lifecycle status of a game.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum GameStatus {
    /// Match is active with no check condition.
    InProgress,
    /// Match is active and the indicated side is in check.
    Check(Side),
    /// Match concluded with a winner.
    Win {
        /// Winning side.
        winner: Side,
        /// Terminal win condition.
        reason: EndReason,
    },
    /// Match concluded in a draw.
    Draw(DrawReason),
}

impl GameStatus {
    /// Returns true if the game has reached a terminal win or draw state.
    #[inline]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Win { .. } | Self::Draw(_))
    }

    /// Returns the checked side if the game is currently in check.
    #[inline]
    pub const fn checked_side(self) -> Option<Side> {
        match self {
            Self::Check(side) => Some(side),
            _ => None,
        }
    }
}

/// Fail-closed error returned on invalid state parsing or illegal actions.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum GameError {
    /// Requested action is illegal in the current position.
    IllegalAction,
    /// Attempted to act after the match already reached a terminal state.
    GameAlreadyEnded,
    /// Serialized state string (e.g. FEN) failed strict validation.
    InvalidStateFormat,
    /// Bounded match history reached its configured capacity.
    HistoryCapacityExceeded,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IllegalAction => f.write_str("illegal action"),
            Self::GameAlreadyEnded => f.write_str("game already ended"),
            Self::InvalidStateFormat => f.write_str("invalid game state format"),
            Self::HistoryCapacityExceeded => f.write_str("game history capacity exceeded"),
        }
    }
}

impl std::error::Error for GameError {}

/// Fundamental game object contract implemented by Chess and future board games.
pub trait Game: Send {
    /// Returns the human-readable title of this game (e.g. `"Chess"`).
    fn title(&self) -> &'static str;

    /// Returns a polymorphic reference to the active board object.
    fn board(&self) -> &dyn Board;

    /// Returns the side whose turn it is to act.
    fn side_to_move(&self) -> Side;

    /// Returns the game-specific name for a side (e.g. `"White"` / `"Black"`).
    fn side_label(&self, side: Side) -> &'static str;

    /// Returns the current match status.
    fn status(&self) -> GameStatus;

    /// Returns the number of plies played so far.
    fn ply_count(&self) -> u32;

    /// Writes all strictly legal actions into the caller-owned reusable stack buffer.
    fn legal_actions_into(&self, out: &mut ActionList<MAX_GAME_ACTIONS>);

    /// Writes all legal actions originating at `from` into `out`.
    fn legal_targets_from(&self, from: Coord, out: &mut ActionList<MAX_GAME_ACTIONS>);

    /// Returns promotion options required when moving from `from` to `to` (empty if none).
    fn promotion_choices(&self, from: Coord, to: Coord) -> &'static [PromotionChoice];

    /// Validates and applies `action`, returning its recorded history entry.
    fn apply_action(&mut self, action: Action) -> Result<MoveRecord, GameError>;

    /// Reverts the most recent applied action, returning true on success.
    fn undo_last(&mut self) -> bool;

    /// Returns the immutable slice of recorded moves played so far.
    fn history(&self) -> &[MoveRecord];

    /// Returns the most recent applied action, if any.
    #[inline]
    fn last_action(&self) -> Option<Action> {
        self.history().last().map(|r| r.action)
    }

    /// Returns the coordinate of the checked king/leader if currently in check.
    fn in_check_coord(&self) -> Option<Coord>;

    /// Returns signed material advantage from `Side::First`'s perspective in game units.
    fn captured_material_delta(&self) -> i32;

    /// Exports canonical serialized game state (FEN for Chess, SFEN for Shogi, SGF for Go).
    fn export_state(&self) -> String;

    /// Deep-clones this game as a boxed trait object for isolated async agent search.
    fn clone_game(&self) -> Box<dyn Game>;

    /// Exposes `Any` for safe typed access inside game-specific engines.
    fn as_any(&self) -> &dyn Any;

    /// Returns this game's static instructions page for the in-app viewer.
    #[inline]
    fn instructions(&self) -> Option<&'static GameInstructions> {
        None
    }

    /// Returns optional custom score/territory/prisoner telemetry (e.g. Go Tromp-Taylor).
    #[inline]
    fn telemetry(&self) -> Option<GameTelemetry> {
        None
    }

    /// Returns true if players can interactively drop reserve pieces onto the board (Shogi).
    #[inline]
    fn supports_drops(&self) -> bool {
        false
    }

    /// Writes all strictly legal `Action::Drop` actions for `piece_kind` into `out`.
    #[inline]
    fn legal_drops_for(&self, _piece_kind: u8, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        out.clear();
    }

    /// Returns true if passing a turn (`Action::Pass`) is a first-class interactive action (Go).
    #[inline]
    fn supports_pass(&self) -> bool {
        false
    }

    /// Returns true when the side panel should display live `reserve_slots` instead of capture logs.
    #[inline]
    fn uses_reserve_panel(&self) -> bool {
        false
    }

    /// Returns the uppercase right-panel title for captures / hand / prisoners.
    #[inline]
    fn reserve_section_title(&self) -> &'static str {
        "CAPTURED"
    }
}

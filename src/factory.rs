//! Thin composition root wiring Chess, Shogi, and Go into a polymorphic `SessionFactory`.

use crate::chess::{parse_uci, ChessGame, CHESS_DESCRIPTOR};
use crate::core::{
    Game, GameDescriptor, GameMode, HumanPlayer, MatchSession, Player, SearchLimits, Side,
};
use crate::engine::ChessAgent;
use crate::go::{parse_go_action, GoAgent, GoGame, GoSize, GO_DESCRIPTOR};
use crate::shogi::{parse_usi, ShogiAgent, ShogiGame, SHOGI_DESCRIPTOR};
use crate::tui::{MatchSpec, SessionFactory};

/// Registered playable games exposed in the multi-game catalog and CLI.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum GameKind {
    /// Classic 8x8 Western Chess.
    #[default]
    Chess = 0,
    /// 9x9 Japanese Shogi with promotions and hand drops.
    Shogi = 1,
    /// 9x9 / 13x13 / 19x19 Go with superko and Tromp-Taylor area scoring.
    Go = 2,
}

impl GameKind {
    /// Returns the zero-based catalog index for this game.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Resolves a zero-based catalog index to a `GameKind`.
    #[inline]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Shogi,
            2 => Self::Go,
            _ => Self::Chess,
        }
    }

    /// Parses a lowercase CLI game identifier fail-closed.
    pub fn from_cli(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "chess" => Some(Self::Chess),
            "shogi" => Some(Self::Shogi),
            "go" => Some(Self::Go),
            _ => None,
        }
    }
}

/// Static catalog of all games registered in `termchess`.
pub static GAME_CATALOG: [GameDescriptor; 3] = [CHESS_DESCRIPTOR, SHOGI_DESCRIPTOR, GO_DESCRIPTOR];

/// Multi-game session factory instantiating Chess, Shogi, or Go matches and agents.
#[derive(Clone, Debug)]
pub struct MultiGameFactory {
    /// Optional validated Chess FEN applied when launching Chess.
    pub chess_fen: Option<String>,
    /// Optional validated Shogi SFEN applied when launching Shogi.
    pub shogi_sfen: Option<String>,
    /// Optional validated opening/midgame moves replayed on newly created sessions.
    pub initial_moves: Vec<String>,
    /// Engine search limits shared across Chess, Shogi, and Go agents.
    pub limits: SearchLimits,
    /// Fixed transposition table size in MiB.
    pub tt_mib: usize,
    /// Fallback game kind used when legacy `create_session(mode)` is invoked.
    pub default_game: GameKind,
    /// Fallback Go board size used when `spec.board_size == 0`.
    pub default_go_size: GoSize,
}

impl MultiGameFactory {
    /// Creates a standard multi-game factory with clamped limits.
    pub fn new(limits: SearchLimits, tt_mib: usize) -> Self {
        Self {
            chess_fen: None,
            shogi_sfen: None,
            initial_moves: Vec::new(),
            limits: limits.clamped(),
            tt_mib,
            default_game: GameKind::Chess,
            default_go_size: GoSize::Nine,
        }
    }

    fn build_chess(&self, mode: GameMode) -> MatchSession {
        let mut game = match &self.chess_fen {
            Some(f) => ChessGame::from_fen(f).expect("validated Chess FEN"),
            None => ChessGame::new(),
        };
        for mv in &self.initial_moves {
            if let Some(action) = parse_uci(mv) {
                let _ = game.apply_action(action);
            }
        }
        let (p1, p2) = build_players(mode, "White", "Black", |name, side| {
            Box::new(ChessAgent::new(name, side, self.limits, self.tt_mib))
        });
        MatchSession::new(Box::new(game), p1, p2, mode)
    }

    fn build_shogi(&self, mode: GameMode) -> MatchSession {
        let mut game = match &self.shogi_sfen {
            Some(s) => ShogiGame::from_sfen(s).expect("validated Shogi SFEN"),
            None => ShogiGame::new(),
        };
        for mv in &self.initial_moves {
            if let Some(action) = parse_usi(mv, game.board_ref()) {
                let _ = game.apply_action(action);
            }
        }
        let (p1, p2) = build_players(mode, "Sente", "Gote", |name, side| {
            Box::new(ShogiAgent::new(name, side, self.limits, self.tt_mib))
        });
        MatchSession::new(Box::new(game), p1, p2, mode)
    }

    fn build_go(&self, board_size: u8, mode: GameMode) -> MatchSession {
        let size = GoSize::from_dim(board_size).unwrap_or(self.default_go_size);
        let mut game = GoGame::with_size(size);
        for mv in &self.initial_moves {
            if let Some(action) = parse_go_action(mv, size) {
                let _ = game.apply_action(action);
            }
        }
        let (p1, p2) = build_players(mode, "Black", "White", |name, side| {
            Box::new(GoAgent::new(name, side, self.limits, self.tt_mib))
        });
        MatchSession::new(Box::new(game), p1, p2, mode)
    }
}

impl SessionFactory for MultiGameFactory {
    fn create_session(&self, mode: GameMode) -> MatchSession {
        self.create_match(MatchSpec {
            game_index: self.default_game.index(),
            board_size: self.default_go_size.dim(),
            mode,
        })
    }

    #[inline]
    fn catalog(&self) -> &'static [GameDescriptor] {
        &GAME_CATALOG
    }

    fn create_match(&self, spec: MatchSpec) -> MatchSession {
        match GameKind::from_index(spec.game_index) {
            GameKind::Chess => self.build_chess(spec.mode),
            GameKind::Shogi => self.build_shogi(spec.mode),
            GameKind::Go => self.build_go(spec.board_size, spec.mode),
        }
    }
}

fn build_players<F>(
    mode: GameMode,
    first_side: &str,
    second_side: &str,
    make_agent: F,
) -> (Box<dyn Player>, Box<dyn Player>)
where
    F: Fn(&str, Side) -> Box<dyn Player>,
{
    match mode {
        GameMode::HvH => (
            Box::new(HumanPlayer::new(
                &format!("Human ({first_side})"),
                Side::First,
            )),
            Box::new(HumanPlayer::new(
                &format!("Human ({second_side})"),
                Side::Second,
            )),
        ),
        GameMode::EvH {
            human_side: Side::First,
        } => (
            Box::new(HumanPlayer::new("You", Side::First)),
            make_agent("Engine", Side::Second),
        ),
        GameMode::EvH {
            human_side: Side::Second,
        } => (
            make_agent("Engine", Side::First),
            Box::new(HumanPlayer::new("You", Side::Second)),
        ),
        GameMode::EvE => (
            make_agent("Engine-1", Side::First),
            make_agent("Engine-2", Side::Second),
        ),
    }
}

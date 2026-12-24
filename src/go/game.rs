//! Concrete Go match object (`GoGame`) implementing `core::Game` with Tromp-Taylor rules.

use std::any::Any;
use std::fmt::Write as _;

use crate::core::{
    Action, ActionList, Board, Coord, DrawReason, EndReason, Game, GameError, GameInstructions,
    GameStatus, GameTelemetry, InlineText, MoveRecord, Piece, PromotionChoice, Side,
    MAX_GAME_ACTIONS,
};

use super::board::GoBoard;
use super::notation::{export_sgf, format_go_action};
use super::piece::GoStone;
use super::rules::{
    generate_legal_actions, is_legal_place, play_place_superko, score_board, GoScore,
    DEFAULT_KOMI_HALVES,
};
use super::types::{GoSize, MoveUndo};
use super::zobrist::MAX_BOARD_CELLS;

/// Explicit cap on stored Go match history plies to prevent unbounded heap growth.
pub const MAX_GO_HISTORY_PLIES: usize = 2048;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct GameUndoRecord {
    move_undo: Option<MoveUndo>,
    captured_start: usize,
    prev_status: GameStatus,
    prev_resigned_by: Option<Side>,
    prev_final_score: Option<GoScore>,
}

/// Concrete Go match object owning board state, Tromp-Taylor scoring, and bounded undo history.
#[derive(Clone, Debug)]
pub struct GoGame {
    board: GoBoard,
    komi_halves: i32,
    status: GameStatus,
    resigned_by: Option<Side>,
    final_score: Option<GoScore>,
    history: Vec<MoveRecord>,
    undo_stack: Vec<GameUndoRecord>,
    captured_arena: Vec<u16>,
    position_hashes: Vec<u64>,
}

impl Default for GoGame {
    fn default() -> Self {
        Self::new()
    }
}

impl GoGame {
    /// Creates a default 9x9 Go match with 6.5 komi for White.
    pub fn new() -> Self {
        Self::with_size(GoSize::default())
    }

    /// Creates a Go match of the requested board size with 6.5 komi for White.
    pub fn with_size(size: GoSize) -> Self {
        Self::with_komi_halves(size, DEFAULT_KOMI_HALVES)
    }

    /// Creates a Go match with explicit board size and komi in half-points (`13` = `6.5`).
    pub fn with_komi_halves(size: GoSize, komi_halves: i32) -> Self {
        Self::from_board(GoBoard::new(size), komi_halves)
    }

    /// Creates a Go match starting from an arbitrary validated `GoBoard` state.
    pub fn from_board(board: GoBoard, komi_halves: i32) -> Self {
        let mut position_hashes = Vec::with_capacity(128);
        position_hashes.push(board.stone_hash());
        let mut game = Self {
            board,
            komi_halves,
            status: GameStatus::InProgress,
            resigned_by: None,
            final_score: None,
            history: Vec::with_capacity(128),
            undo_stack: Vec::with_capacity(128),
            captured_arena: Vec::with_capacity(128),
            position_hashes,
        };
        if game.board.consecutive_passes() >= 2 {
            game.finalize_territory_score();
        }
        game
    }

    /// Returns a direct typed reference to the underlying `GoBoard`.
    #[inline]
    pub const fn board_ref(&self) -> &GoBoard {
        &self.board
    }

    /// Returns the board size (`9x9`, `13x13`, or `19x19`).
    #[inline]
    pub const fn size(&self) -> GoSize {
        self.board.size()
    }

    /// Returns komi awarded to White in exact half-points (`13` = `6.5`).
    #[inline]
    pub const fn komi_halves(&self) -> i32 {
        self.komi_halves
    }

    /// Returns all stone-only Zobrist hashes seen so far (for positional superko checks).
    #[inline]
    pub fn position_hashes(&self) -> &[u64] {
        &self.position_hashes
    }

    /// Returns the final Tromp-Taylor score if the match ended via double pass.
    #[inline]
    pub const fn final_score(&self) -> Option<GoScore> {
        self.final_score
    }

    /// Computes exact Tromp-Taylor area scoring on the current board with zero allocation.
    #[inline]
    pub fn current_score(&self) -> GoScore {
        score_board(&self.board, self.komi_halves)
    }

    fn finalize_territory_score(&mut self) {
        let score = score_board(&self.board, self.komi_halves);
        self.final_score = Some(score);
        self.status = match score.winner() {
            Some(winner) => GameStatus::Win {
                winner,
                reason: EndReason::Territory,
            },
            None => GameStatus::Draw(DrawReason::MutualAgreement),
        };
    }
}

impl Game for GoGame {
    #[inline]
    fn title(&self) -> &'static str {
        "Go"
    }

    #[inline]
    fn board(&self) -> &dyn Board {
        &self.board
    }

    #[inline]
    fn side_to_move(&self) -> Side {
        self.board.side_to_move()
    }

    #[inline]
    fn side_label(&self, side: Side) -> &'static str {
        match side {
            Side::First => "Black",
            Side::Second => "White",
        }
    }

    #[inline]
    fn status(&self) -> GameStatus {
        self.status
    }

    #[inline]
    fn ply_count(&self) -> u32 {
        self.history.len() as u32
    }

    fn legal_actions_into(&self, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        if self.status.is_terminal() {
            out.clear();
            return;
        }
        generate_legal_actions(&self.board, &self.position_hashes, out);
    }

    fn legal_targets_from(&self, from: Coord, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        out.clear();
        if self.status.is_terminal() {
            return;
        }
        if is_legal_place(&self.board, from, &self.position_hashes) {
            let _ = out.push(Action::Place { at: from });
        }
    }

    #[inline]
    fn promotion_choices(&self, _from: Coord, _to: Coord) -> &'static [PromotionChoice] {
        &[]
    }

    fn apply_action(&mut self, action: Action) -> Result<MoveRecord, GameError> {
        if self.status.is_terminal() {
            return Err(GameError::GameAlreadyEnded);
        }
        if self.history.len() >= MAX_GO_HISTORY_PLIES {
            return Err(GameError::HistoryCapacityExceeded);
        }

        let mover = self.board.side_to_move();
        let prev_status = self.status;
        let prev_resigned_by = self.resigned_by;
        let prev_final_score = self.final_score;
        let captured_start = self.captured_arena.len();

        match action {
            Action::Resign => {
                self.resigned_by = Some(mover);
                self.final_score = None;
                self.status = GameStatus::Win {
                    winner: mover.opponent(),
                    reason: EndReason::Resignation,
                };
                let rec = MoveRecord {
                    action,
                    side: mover,
                    notation: format_go_action(action, self.board.size()),
                    captured: None,
                    resulting_hash: self.board.zobrist_hash(),
                };
                self.undo_stack.push(GameUndoRecord {
                    move_undo: None,
                    captured_start,
                    prev_status,
                    prev_resigned_by,
                    prev_final_score,
                });
                self.history.push(rec);
                self.position_hashes.push(self.board.stone_hash());
                Ok(rec)
            }
            Action::Pass => {
                let undo = self.board.play_pass();
                if self.board.consecutive_passes() >= 2 {
                    self.finalize_territory_score();
                } else {
                    self.status = GameStatus::InProgress;
                    self.final_score = None;
                }
                let rec = MoveRecord {
                    action,
                    side: mover,
                    notation: format_go_action(action, self.board.size()),
                    captured: None,
                    resulting_hash: self.board.zobrist_hash(),
                };
                self.undo_stack.push(GameUndoRecord {
                    move_undo: Some(undo),
                    captured_start,
                    prev_status,
                    prev_resigned_by,
                    prev_final_score,
                });
                self.history.push(rec);
                self.position_hashes.push(self.board.stone_hash());
                Ok(rec)
            }
            Action::Place { at } => {
                let Some(index) = self.board.grid().geometry().index_of(at) else {
                    return Err(GameError::IllegalAction);
                };
                let mut cap_buf = [0u16; MAX_BOARD_CELLS];
                let undo =
                    play_place_superko(&mut self.board, index, &self.position_hashes, &mut cap_buf)
                        .map_err(|_| GameError::IllegalAction)?;

                let cap_count = undo.captured_count as usize;
                self.captured_arena.extend_from_slice(&cap_buf[..cap_count]);
                self.status = GameStatus::InProgress;
                self.final_score = None;

                let captured_view = if cap_count > 0 {
                    Some(GoStone::new(mover.opponent()).to_view())
                } else {
                    None
                };
                let rec = MoveRecord {
                    action,
                    side: mover,
                    notation: format_go_action(action, self.board.size()),
                    captured: captured_view,
                    resulting_hash: self.board.zobrist_hash(),
                };
                self.undo_stack.push(GameUndoRecord {
                    move_undo: Some(undo),
                    captured_start,
                    prev_status,
                    prev_resigned_by,
                    prev_final_score,
                });
                self.history.push(rec);
                self.position_hashes.push(self.board.stone_hash());
                Ok(rec)
            }
            Action::Move { .. } | Action::Drop { .. } => Err(GameError::IllegalAction),
        }
    }

    fn undo_last(&mut self) -> bool {
        let Some(rec) = self.undo_stack.pop() else {
            return false;
        };
        if let Some(mu) = rec.move_undo {
            let captured_slice = &self.captured_arena[rec.captured_start..];
            self.board.unmake_move(mu, captured_slice);
            self.captured_arena.truncate(rec.captured_start);
        }
        self.status = rec.prev_status;
        self.resigned_by = rec.prev_resigned_by;
        self.final_score = rec.prev_final_score;
        self.history.pop();
        self.position_hashes.pop();
        true
    }

    #[inline]
    fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    #[inline]
    fn in_check_coord(&self) -> Option<Coord> {
        None
    }

    #[inline]
    fn captured_material_delta(&self) -> i32 {
        self.board.prisoners(Side::First) as i32 - self.board.prisoners(Side::Second) as i32
    }

    fn export_state(&self) -> String {
        export_sgf(
            self.board.size(),
            self.komi_halves,
            &self.history,
            self.status,
            self.final_score,
        )
    }

    fn clone_game(&self) -> Box<dyn Game> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    #[inline]
    fn instructions(&self) -> Option<&'static GameInstructions> {
        Some(&super::instructions::GO_INSTRUCTIONS)
    }

    fn telemetry(&self) -> Option<GameTelemetry> {
        let score = self.final_score.unwrap_or_else(|| self.current_score());
        let komi = super::notation::format_komi_halves(score.komi_halves);
        let res = score.format_sgf_result();
        let mut summary_line = InlineText::<64>::new();
        let _ = write!(
            summary_line,
            "B:{}  W:{}+{}  ({})",
            score.black_area(),
            score.white_area(),
            komi.as_str(),
            res.as_str()
        );
        let mut detail_line = InlineText::<64>::new();
        let _ = write!(
            detail_line,
            "Terr B:{} W:{}  Dame:{}  Komi:{}",
            score.black_territory,
            score.white_territory,
            score.dame,
            komi.as_str()
        );
        let mut extra_line = InlineText::<64>::new();
        if self.final_score.is_some() {
            let _ = write!(extra_line, "Final: {} (Tromp-Taylor)", res.as_str());
        } else if self.board.consecutive_passes() == 1 {
            extra_line.push_str("Passes: 1/2 (x again scores)");
        } else {
            let _ = write!(
                extra_line,
                "Cap B:{} W:{}  Stones:{}/{}",
                self.board.prisoners(Side::First),
                self.board.prisoners(Side::Second),
                score.black_stones,
                score.white_stones
            );
        }
        let m = score.margin_halves();
        let lead_sign = if m > 0 {
            1
        } else if m < 0 {
            -1
        } else {
            0
        };
        Some(GameTelemetry {
            summary_line,
            detail_line,
            extra_line,
            lead_sign,
        })
    }

    #[inline]
    fn supports_pass(&self) -> bool {
        true
    }

    #[inline]
    fn uses_reserve_panel(&self) -> bool {
        true
    }

    #[inline]
    fn reserve_section_title(&self) -> &'static str {
        "PRISONERS"
    }
}

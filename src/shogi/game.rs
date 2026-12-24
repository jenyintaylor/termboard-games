//! Concrete Japanese Shogi match (`ShogiGame`) implementing `core::Game` with Sennichite tracking.

use std::any::Any;

use crate::core::{
    Action, ActionList, Board, Coord, DrawReason, EndReason, Game, GameError, GameStatus,
    InlineText, MoveRecord, Piece, PromotionChoice, Side, MAX_GAME_ACTIONS,
};

use super::attacks::{in_check, in_promotion_zone, is_dead_rank};
use super::board::{ShogiBoard, UndoEntry};
use super::movegen::{generate_legal_actions, generate_legal_actions_ref};
use super::promo::{mandatory_promotion_choices, optional_promotion_choices};
use super::sfen::{format_shogi_action, parse_sfen, to_sfen, START_SFEN};

/// Explicit cap on stored Shogi match history plies to prevent unbounded heap growth.
pub const MAX_SHOGI_HISTORY_PLIES: usize = 2048;

/// Concrete 9x9 Shogi match object owning board state, hands, Sennichite history, and undo stack.
#[derive(Clone, Debug)]
pub struct ShogiGame {
    board: ShogiBoard,
    status: GameStatus,
    resigned_by: Option<Side>,
    history: Vec<MoveRecord>,
    undo_stack: Vec<UndoEntry>,
    hash_history: Vec<u64>,
}

impl Default for ShogiGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ShogiGame {
    /// Creates a standard initial 9x9 Japanese Shogi match.
    pub fn new() -> Self {
        Self::from_sfen(START_SFEN).expect("standard START_SFEN must be valid")
    }

    /// Creates a Shogi match from a strictly validated SFEN position string.
    pub fn from_sfen(sfen: &str) -> Result<Self, GameError> {
        let board = parse_sfen(sfen)?;
        let mut hash_history = Vec::with_capacity(128);
        hash_history.push(board.zobrist_hash());
        let mut game = Self {
            board,
            status: GameStatus::InProgress,
            resigned_by: None,
            history: Vec::with_capacity(128),
            undo_stack: Vec::with_capacity(128),
            hash_history,
        };
        game.recompute_status();
        Ok(game)
    }

    /// Returns a direct typed reference to the underlying `ShogiBoard`.
    #[inline]
    pub const fn board_ref(&self) -> &ShogiBoard {
        &self.board
    }

    /// Returns the full sequence of Zobrist hashes seen so far (for Sennichite tracking).
    #[inline]
    pub fn hash_history(&self) -> &[u64] {
        &self.hash_history
    }

    /// Counts occurrences of the current full state (board, hands, side) in `hash_history`.
    pub fn current_repetition_count(&self) -> usize {
        let current = self.board.zobrist_hash();
        let mut count = 0usize;
        for &h in &self.hash_history {
            if h == current {
                count += 1;
            }
        }
        count
    }

    fn recompute_status(&mut self) {
        if let Some(loser) = self.resigned_by {
            self.status = GameStatus::Win {
                winner: loser.opponent(),
                reason: EndReason::Resignation,
            };
            return;
        }

        let side = self.board.side_to_move();
        let checked = in_check(&self.board, side);
        let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
        generate_legal_actions(&mut self.board, &mut legal);

        if legal.is_empty() {
            self.status = GameStatus::Win {
                winner: side.opponent(),
                reason: EndReason::Checkmate,
            };
            return;
        }

        if self.current_repetition_count() >= 4 {
            self.status = GameStatus::Draw(DrawReason::Repetition);
            return;
        }

        self.status = if checked {
            GameStatus::Check(side)
        } else {
            GameStatus::InProgress
        };
    }

    fn canonicalize_action(&self, action: Action) -> Action {
        if let Action::Move {
            from,
            to,
            promotion: Some(pid),
        } = action
        {
            if let Some(piece) = self.board.get(from) {
                let optional_zone = piece.kind.can_promote()
                    && (in_promotion_zone(piece.side, from.row)
                        || in_promotion_zone(piece.side, to.row))
                    && !is_dead_rank(piece.side, piece.kind, to.row);
                if optional_zone && piece.kind.id() == pid {
                    return Action::Move {
                        from,
                        to,
                        promotion: None,
                    };
                }
            }
        }
        action
    }
}

impl Game for ShogiGame {
    #[inline]
    fn title(&self) -> &'static str {
        "Shogi"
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
            Side::First => "Sente",
            Side::Second => "Gote",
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
        out.clear();
        if self.status.is_terminal() {
            return;
        }
        generate_legal_actions_ref(&self.board, out);
    }

    fn legal_targets_from(&self, from: Coord, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        out.clear();
        if self.status.is_terminal() {
            return;
        }
        let mut all = ActionList::<MAX_GAME_ACTIONS>::new();
        generate_legal_actions_ref(&self.board, &mut all);
        for action in all.iter() {
            if action.origin_coord() == Some(from) {
                out.push(action);
            }
        }
    }

    fn promotion_choices(&self, from: Coord, to: Coord) -> &'static [PromotionChoice] {
        if self.status.is_terminal() {
            return &[];
        }
        let Some(piece) = self.board.get(from) else {
            return &[];
        };
        if piece.side != self.board.side_to_move() || !piece.kind.can_promote() {
            return &[];
        }
        if !in_promotion_zone(piece.side, from.row) && !in_promotion_zone(piece.side, to.row) {
            return &[];
        }

        let mut targets = ActionList::<MAX_GAME_ACTIONS>::new();
        self.legal_targets_from(from, &mut targets);
        let mut has_promote = false;
        let mut has_keep = false;
        for action in targets.iter() {
            if let Action::Move {
                from: f,
                to: t,
                promotion,
            } = action
            {
                if f == from && t == to {
                    if promotion.is_some() {
                        has_promote = true;
                    } else {
                        has_keep = true;
                    }
                }
            }
        }

        if !has_promote {
            return &[];
        }
        if !has_keep || is_dead_rank(piece.side, piece.kind, to.row) {
            mandatory_promotion_choices(piece.kind, piece.side)
        } else {
            optional_promotion_choices(piece.kind, piece.side)
        }
    }

    fn apply_action(&mut self, action: Action) -> Result<MoveRecord, GameError> {
        if self.status.is_terminal() {
            return Err(GameError::GameAlreadyEnded);
        }
        if self.history.len() >= MAX_SHOGI_HISTORY_PLIES {
            return Err(GameError::HistoryCapacityExceeded);
        }

        if action == Action::Resign {
            let side = self.board.side_to_move();
            self.resigned_by = Some(side);
            self.recompute_status();
            let record = MoveRecord {
                action,
                side,
                notation: InlineText::from_str_trunc("resign"),
                captured: None,
                resulting_hash: self.board.zobrist_hash(),
            };
            self.history.push(record);
            return Ok(record);
        }

        let canonical = self.canonicalize_action(action);
        let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
        generate_legal_actions(&mut self.board, &mut legal);
        if !legal.contains(canonical) {
            return Err(GameError::IllegalAction);
        }

        let board_before = self.board;
        let mover = self.board.side_to_move();
        let undo = self
            .board
            .make_move(canonical)
            .ok_or(GameError::IllegalAction)?;
        let resulting_hash = self.board.zobrist_hash();
        self.undo_stack.push(undo);
        self.hash_history.push(resulting_hash);
        self.recompute_status();

        let notation = format_shogi_action(&board_before, canonical, &legal);
        let record = MoveRecord {
            action: canonical,
            side: mover,
            notation,
            captured: undo.captured_piece.map(|p| p.to_view()),
            resulting_hash,
        };
        self.history.push(record);
        Ok(record)
    }

    fn undo_last(&mut self) -> bool {
        let Some(last) = self.history.pop() else {
            return false;
        };
        if last.action == Action::Resign {
            self.resigned_by = None;
            self.recompute_status();
            return true;
        }
        if let Some(undo) = self.undo_stack.pop() {
            self.board.unmake_move(undo);
            self.hash_history.pop();
            self.recompute_status();
            true
        } else {
            false
        }
    }

    #[inline]
    fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    fn in_check_coord(&self) -> Option<Coord> {
        let side = self.board.side_to_move();
        if in_check(&self.board, side) {
            self.board.king_coord(side)
        } else {
            None
        }
    }

    #[inline]
    fn captured_material_delta(&self) -> i32 {
        self.board.material_delta()
    }

    fn export_state(&self) -> String {
        to_sfen(&self.board)
    }

    fn clone_game(&self) -> Box<dyn Game> {
        Box::new(self.clone())
    }

    #[inline]
    fn as_any(&self) -> &dyn Any {
        self
    }

    #[inline]
    fn instructions(&self) -> Option<&'static crate::core::GameInstructions> {
        Some(&super::instructions::SHOGI_INSTRUCTIONS)
    }

    #[inline]
    fn supports_drops(&self) -> bool {
        true
    }

    fn legal_drops_for(&self, piece_kind: u8, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        out.clear();
        if self.status.is_terminal() {
            return;
        }
        let mut all = ActionList::<MAX_GAME_ACTIONS>::new();
        generate_legal_actions_ref(&self.board, &mut all);
        for action in all.iter() {
            if let Action::Drop { piece_kind: pk, .. } = action {
                if pk == piece_kind {
                    out.push(action);
                }
            }
        }
    }

    #[inline]
    fn uses_reserve_panel(&self) -> bool {
        true
    }

    #[inline]
    fn reserve_section_title(&self) -> &'static str {
        "IN HAND"
    }
}

//! Complete FIDE `ChessGame` implementing `core::Game` with bounded history.

use std::any::Any;

use crate::core::{
    Action, ActionList, Board, Coord, DrawReason, EndReason, Game, GameError, GameStatus,
    InlineText, MoveRecord, Piece, PromotionChoice, Side, MAX_GAME_ACTIONS,
};

use super::board::{ChessBoard, UndoEntry};
use super::fen::{format_san, parse_fen, to_fen, START_FEN};
use super::movegen::{generate_legal_moves, generate_legal_moves_ref};
use super::piece::{ChessPieceKind, PROMOTION_CHOICES};

/// Explicit cap on stored game history plies to prevent unbounded heap growth.
pub const MAX_HISTORY_PLIES: usize = 2048;

/// Concrete FIDE Chess match object owning board state, status, and bounded history.
#[derive(Clone, Debug)]
pub struct ChessGame {
    board: ChessBoard,
    status: GameStatus,
    resigned_by: Option<Side>,
    history: Vec<MoveRecord>,
    undo_stack: Vec<UndoEntry>,
    hash_history: Vec<u64>,
}

impl Default for ChessGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ChessGame {
    /// Creates a standard initial Chess match.
    pub fn new() -> Self {
        Self::from_fen(START_FEN).expect("standard START_FEN must be valid")
    }

    /// Creates a Chess match from a validated FEN position string.
    pub fn from_fen(fen: &str) -> Result<Self, GameError> {
        let board = parse_fen(fen)?;
        let mut hash_history = Vec::with_capacity(64);
        hash_history.push(board.zobrist_hash());
        let mut game = Self {
            board,
            status: GameStatus::InProgress,
            resigned_by: None,
            history: Vec::with_capacity(64),
            undo_stack: Vec::with_capacity(64),
            hash_history,
        };
        game.recompute_status();
        Ok(game)
    }

    /// Returns a direct typed reference to the underlying `ChessBoard`.
    #[inline]
    pub const fn board_ref(&self) -> &ChessBoard {
        &self.board
    }

    /// Returns the Zobrist hash sequence starting from the initial position.
    #[inline]
    pub fn hash_history(&self) -> &[u64] {
        &self.hash_history
    }

    /// Counts occurrences of the current board hash within the reversible history window.
    pub fn current_repetition_count(&self) -> usize {
        let current = self.board.zobrist_hash();
        let len = self.hash_history.len();
        let reversible_window = (self.board.halfmove_clock() as usize).min(len.saturating_sub(1));
        let start = len.saturating_sub(1 + reversible_window);
        let mut count = 0usize;
        let mut idx = len;
        while idx > start {
            idx -= 1;
            if self.hash_history[idx] == current {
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
        let in_check = self.board.in_check(side);
        let mut legal = ActionList::<256>::new();
        generate_legal_moves(&mut self.board, &mut legal);

        if legal.is_empty() {
            if in_check {
                self.status = GameStatus::Win {
                    winner: side.opponent(),
                    reason: EndReason::Checkmate,
                };
            } else {
                self.status = GameStatus::Draw(DrawReason::Stalemate);
            }
            return;
        }

        if self.board.halfmove_clock() >= 100 {
            self.status = GameStatus::Draw(DrawReason::FiftyMoveRule);
            return;
        }

        if self.current_repetition_count() >= 3 {
            self.status = GameStatus::Draw(DrawReason::ThreefoldRepetition);
            return;
        }

        if self.board.is_insufficient_material() {
            self.status = GameStatus::Draw(DrawReason::InsufficientMaterial);
            return;
        }

        self.status = if in_check {
            GameStatus::Check(side)
        } else {
            GameStatus::InProgress
        };
    }
}

impl Game for ChessGame {
    #[inline]
    fn title(&self) -> &'static str {
        "Chess"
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
            Side::First => "White",
            Side::Second => "Black",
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
        let mut all = ActionList::<256>::new();
        generate_legal_moves_ref(&self.board, &mut all);
        for action in all.iter() {
            out.push(action);
        }
    }

    fn legal_targets_from(&self, from: Coord, out: &mut ActionList<MAX_GAME_ACTIONS>) {
        out.clear();
        if self.status.is_terminal() {
            return;
        }
        let mut all = ActionList::<256>::new();
        generate_legal_moves_ref(&self.board, &mut all);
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
        if piece.side != self.board.side_to_move() || piece.kind != ChessPieceKind::Pawn {
            return &[];
        }
        let promo_row = match piece.side {
            Side::First => 0,
            Side::Second => 7,
        };
        if to.row != promo_row {
            return &[];
        }
        let mut targets = ActionList::<MAX_GAME_ACTIONS>::new();
        self.legal_targets_from(from, &mut targets);
        let has_promo_move = targets.iter().any(|a| {
            matches!(
                a,
                Action::Move {
                    from: f,
                    to: t,
                    promotion: Some(_)
                } if f == from && t == to
            )
        });
        if has_promo_move {
            &PROMOTION_CHOICES
        } else {
            &[]
        }
    }

    fn apply_action(&mut self, action: Action) -> Result<MoveRecord, GameError> {
        if self.status.is_terminal() {
            return Err(GameError::GameAlreadyEnded);
        }
        if self.history.len() >= MAX_HISTORY_PLIES {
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

        let mut legal = ActionList::<256>::new();
        generate_legal_moves(&mut self.board, &mut legal);
        if !legal.contains(action) {
            return Err(GameError::IllegalAction);
        }

        let board_before = self.board;
        let mover = self.board.side_to_move();
        let undo = self
            .board
            .make_move(action)
            .ok_or(GameError::IllegalAction)?;
        let resulting_hash = self.board.zobrist_hash();
        self.undo_stack.push(undo);
        self.hash_history.push(resulting_hash);
        self.recompute_status();

        let notation = format_san(&board_before, action, &legal, self.status);
        let record = MoveRecord {
            action,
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
            self.board.unmake_move(last.action, undo);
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
        if self.board.in_check(side) {
            Some(self.board.king_coord(side))
        } else {
            None
        }
    }

    #[inline]
    fn captured_material_delta(&self) -> i32 {
        self.board.material_delta()
    }

    fn export_state(&self) -> String {
        to_fen(&self.board)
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
        Some(&super::instructions::CHESS_INSTRUCTIONS)
    }
}

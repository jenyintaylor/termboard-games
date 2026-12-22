//! Move ordering heuristics (TT move, MVV-LVA captures, killer moves, and history table).

use crate::chess::{ChessBoard, ChessPieceKind};
use crate::core::{Action, ActionList};

use super::eval::mvv_lva_value;
use super::search::MAX_PLY;

const HISTORY_CAP: i32 = 500_000;

/// Fixed-capacity killer and butterfly-history move ordering state.
pub struct MoveOrdering {
    killers: [[Option<Action>; 2]; MAX_PLY],
    history: Box<[[[i32; 64]; 64]; 2]>,
}

impl MoveOrdering {
    /// Allocates fixed-size ordering tables once at engine construction.
    pub fn new() -> Self {
        Self {
            killers: [[None; 2]; MAX_PLY],
            history: Box::new([[[0i32; 64]; 64]; 2]),
        }
    }

    /// Resets all killer slots and butterfly-history scores without reallocating.
    pub fn clear(&mut self) {
        self.killers.fill([None, None]);
        for side_tbl in self.history.iter_mut() {
            for from_tbl in side_tbl.iter_mut() {
                from_tbl.fill(0);
            }
        }
    }

    /// Halves history scores between root searches to prevent saturation.
    pub fn decay_history(&mut self) {
        for side_tbl in self.history.iter_mut() {
            for from_tbl in side_tbl.iter_mut() {
                for cell in from_tbl.iter_mut() {
                    *cell /= 2;
                }
            }
        }
    }

    /// Returns true if `action` matches one of the two killer moves at `ply`.
    #[inline]
    pub fn is_killer(&self, ply: usize, action: Action) -> bool {
        self.killers[ply][0] == Some(action) || self.killers[ply][1] == Some(action)
    }

    /// Records a quiet beta-cutoff killer move at `ply`.
    #[inline]
    pub fn record_killer(&mut self, ply: usize, action: Action) {
        if self.killers[ply][0] != Some(action) {
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = Some(action);
        }
    }

    /// Rewards a quiet beta-cutoff move proportionally to remaining depth squared.
    #[inline]
    pub fn record_history(&mut self, side: usize, action: Action, depth: u8) {
        if let Action::Move { from, to, .. } = action {
            let fi = (from.row as usize) * 8 + (from.col as usize);
            let ti = (to.row as usize) * 8 + (to.col as usize);
            let bonus = (depth as i32) * (depth as i32);
            self.history[side][fi][ti] = (self.history[side][fi][ti] + bonus).min(HISTORY_CAP);
        }
    }

    /// Scores every legal move into `scores` without allocating.
    pub fn score_moves(
        &self,
        board: &ChessBoard,
        moves: &ActionList<256>,
        tt_move: Option<Action>,
        ply: usize,
        scores: &mut [i32; 256],
    ) {
        let side = board.side_to_move().index();
        for (i, action) in moves.iter().enumerate() {
            if Some(action) == tt_move {
                scores[i] = 2_000_000;
            } else if is_tactical_move(board, action) {
                scores[i] = 1_000_000 + score_capture(board, action);
            } else if Some(action) == self.killers[ply][0] {
                scores[i] = 900_000;
            } else if Some(action) == self.killers[ply][1] {
                scores[i] = 850_000;
            } else if let Action::Move { from, to, .. } = action {
                let fi = (from.row as usize) * 8 + (from.col as usize);
                let ti = (to.row as usize) * 8 + (to.col as usize);
                scores[i] = self.history[side][fi][ti];
            } else {
                scores[i] = 0;
            }
        }
    }
}

impl Default for MoveOrdering {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns true for captures, en passant captures, and pawn promotions.
#[inline]
pub fn is_tactical_move(board: &ChessBoard, action: Action) -> bool {
    let Action::Move {
        from,
        to,
        promotion,
    } = action
    else {
        return false;
    };
    if promotion.is_some() || board.get(to).is_some() {
        return true;
    }
    board.en_passant() == Some(to)
        && board
            .get(from)
            .is_some_and(|p| p.kind == ChessPieceKind::Pawn)
}

/// Computes an MVV-LVA score for captures and promotions.
#[inline]
pub fn score_capture(board: &ChessBoard, action: Action) -> i32 {
    let Action::Move {
        from,
        to,
        promotion,
    } = action
    else {
        return 0;
    };
    let attacker = board.get(from).map_or(100, |p| mvv_lva_value(p.kind));
    let victim = board.get(to).map_or(100, |p| mvv_lva_value(p.kind));
    let promo = promotion
        .and_then(ChessPieceKind::from_id)
        .map_or(0, mvv_lva_value);
    victim * 16 - attacker + promo * 8
}

/// Scores captures or evasions for quiescence ordering without allocating.
pub fn score_captures(board: &ChessBoard, moves: &ActionList<256>, scores: &mut [i32; 256]) {
    for (slot, action) in scores.iter_mut().zip(moves.iter()) {
        *slot = score_capture(board, action);
    }
}

/// Performs one incremental selection-sort step placing the highest-scored move at `start`.
#[inline]
pub fn pick_best_move(moves: &mut ActionList<256>, scores: &mut [i32; 256], start: usize) {
    let mut best_idx = start;
    let mut best_score = scores[start];
    for (i, &score) in scores.iter().enumerate().take(moves.len()).skip(start + 1) {
        if score > best_score {
            best_score = score;
            best_idx = i;
        }
    }
    if best_idx != start {
        moves.swap(start, best_idx);
        scores.swap(start, best_idx);
    }
}

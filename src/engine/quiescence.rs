//! Tactical quiescence search with in-check evasion handling and MVV-LVA ordering.

use std::sync::atomic::AtomicBool;

use crate::chess::{generate_legal_captures, generate_legal_moves, ChessBoard};
use crate::core::ActionList;

use super::eval::evaluate;
use super::ordering::{pick_best_move, score_captures};
use super::search::{SearchEngine, MATE_SCORE, MAX_PLY};

impl SearchEngine {
    pub(crate) fn quiescence(
        &mut self,
        board: &mut ChessBoard,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        cancel: &AtomicBool,
    ) -> i32 {
        self.nodes += 1;
        if self.check_abort(cancel) {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(board);
        }

        let in_check = board.in_check(board.side_to_move());
        if !in_check {
            let stand_pat = evaluate(board);
            if stand_pat >= beta {
                return beta;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        let mut moves = ActionList::<256>::new();
        if in_check {
            generate_legal_moves(board, &mut moves);
            if moves.is_empty() {
                return -MATE_SCORE + ply as i32;
            }
        } else {
            generate_legal_captures(board, &mut moves);
        }

        let mut scores = [0i32; 256];
        score_captures(board, &moves, &mut scores);

        for idx in 0..moves.len() {
            pick_best_move(&mut moves, &mut scores, idx);
            let action = moves.get(idx).expect("idx");
            let Some(undo) = board.make_move(action) else {
                continue;
            };
            let score = -self.quiescence(board, ply + 1, -beta, -alpha, cancel);
            board.unmake_move(action, undo);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }
}

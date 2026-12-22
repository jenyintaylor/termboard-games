//! Iterative-deepening PVS, quiescence, null-move, LMR, and zero-alloc search core.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::chess::{generate_legal_captures, generate_legal_moves, ChessBoard};
use crate::core::{Action, ActionList, AgentDecision, Board, SearchLimits, SearchStats};

use super::eval::evaluate;
use super::ordering::{is_tactical_move, pick_best_move, score_captures, MoveOrdering};
use super::tt::{BoundKind, RepetitionStack, TranspositionTable};

/// Maximum search recursion depth in plies.
pub const MAX_PLY: usize = 64;
/// Score sentinel representing an immediate forced checkmate.
pub const MATE_SCORE: i32 = 29_000;
const INF_SCORE: i32 = 30_000;
const MATE_THRESHOLD: i32 = 28_000;
const CHECK_INTERVAL_MASK: u64 = 2047;

/// Reusable zero-hot-path-allocation chess search engine with bounded memory.
pub struct SearchEngine {
    tt: TranspositionTable,
    ordering: MoveOrdering,
    rep: RepetitionStack,
    nodes: u64,
    tt_hits: u64,
    max_nodes: u64,
    deadline: Instant,
    aborted: bool,
}

impl SearchEngine {
    /// Constructs a search engine with a fixed transposition table budget in MiB.
    pub fn new(tt_mib: usize) -> Self {
        Self {
            tt: TranspositionTable::new_mib(tt_mib),
            ordering: MoveOrdering::new(),
            rep: RepetitionStack::new(),
            nodes: 0,
            tt_hits: 0,
            max_nodes: 0,
            deadline: Instant::now(),
            aborted: false,
        }
    }

    /// Returns the fixed heap footprint of the transposition table in bytes.
    #[inline]
    pub fn tt_byte_size(&self) -> usize {
        self.tt.byte_size()
    }

    /// Clears transposition entries, killer moves, and history scores without reallocating.
    pub fn reset(&mut self) {
        self.tt.clear();
        self.ordering.clear();
    }

    #[inline]
    fn check_abort(&mut self, cancel: &AtomicBool) -> bool {
        if self.aborted {
            return true;
        }
        if (self.nodes & CHECK_INTERVAL_MASK) == 0
            && (cancel.load(Ordering::Relaxed)
                || Instant::now() >= self.deadline
                || (self.max_nodes > 0 && self.nodes >= self.max_nodes))
        {
            self.aborted = true;
            return true;
        }
        false
    }

    /// Runs iterative deepening search from `root` respecting `limits` and `cancel`.
    pub fn search(
        &mut self,
        root: &ChessBoard,
        history_hashes: &[u64],
        limits: SearchLimits,
        cancel: &AtomicBool,
    ) -> Option<AgentDecision> {
        let limits = limits.clamped();
        let mut board = *root;
        let mut root_moves = ActionList::<256>::new();
        generate_legal_moves(&mut board, &mut root_moves);
        if root_moves.is_empty() {
            return None;
        }

        let start_time = Instant::now();
        self.deadline = start_time + Duration::from_millis(limits.max_time_ms);
        self.max_nodes = limits.max_nodes;
        self.nodes = 0;
        self.tt_hits = 0;
        self.aborted = false;
        self.tt.next_generation();
        self.ordering.decay_history();
        self.rep.load(
            board.zobrist_hash(),
            history_hashes,
            board.halfmove_clock(),
            MAX_PLY,
        );

        if root_moves.len() == 1 {
            let only_move = root_moves.get(0)?;
            return Some(AgentDecision {
                action: only_move,
                stats: SearchStats {
                    depth: 1,
                    nodes: 1,
                    score_cp: evaluate(&board),
                    elapsed_ms: start_time.elapsed().as_millis() as u64,
                    tt_hits: 0,
                },
            });
        }

        let mut best_action = root_moves.get(0)?;
        let mut best_score = 0i32;
        let mut completed_depth = 0u8;

        for depth in 1..=limits.max_depth {
            if depth > 1 && (cancel.load(Ordering::Relaxed) || Instant::now() >= self.deadline) {
                break;
            }

            let (mut alpha, mut beta) = if depth >= 4 && best_score.abs() < MATE_THRESHOLD {
                (best_score - 50, best_score + 50)
            } else {
                (-INF_SCORE, INF_SCORE)
            };

            let mut iter_best = best_action;
            let mut iter_score;
            loop {
                let (score, mv) = self.search_root(&mut board, depth, alpha, beta, cancel);
                iter_score = score;
                if let Some(m) = mv {
                    iter_best = m;
                }
                if self.aborted {
                    break;
                }
                if iter_score <= alpha {
                    alpha = -INF_SCORE;
                } else if iter_score >= beta {
                    beta = INF_SCORE;
                } else {
                    break;
                }
            }

            if self.aborted {
                if completed_depth == 0 {
                    best_action = iter_best;
                    best_score = iter_score;
                    completed_depth = depth;
                }
                break;
            }

            best_action = iter_best;
            best_score = iter_score;
            completed_depth = depth;

            if best_score.abs() >= MATE_THRESHOLD {
                break;
            }
        }

        Some(AgentDecision {
            action: best_action,
            stats: SearchStats {
                depth: completed_depth.max(1),
                nodes: self.nodes.max(1),
                score_cp: best_score,
                elapsed_ms: start_time.elapsed().as_millis() as u64,
                tt_hits: self.tt_hits,
            },
        })
    }

    fn search_root(
        &mut self,
        board: &mut ChessBoard,
        depth: u8,
        mut alpha: i32,
        beta: i32,
        cancel: &AtomicBool,
    ) -> (i32, Option<Action>) {
        let mut moves = ActionList::<256>::new();
        generate_legal_moves(board, &mut moves);
        let tt_move = self
            .tt
            .probe(board.zobrist_hash(), 0)
            .and_then(|p| p.best_move);
        let mut scores = [0i32; 256];
        self.ordering
            .score_moves(board, &moves, tt_move, 0, &mut scores);

        let orig_alpha = alpha;
        let mut best_move = moves.get(0);
        let mut best_score = -INF_SCORE;

        for idx in 0..moves.len() {
            pick_best_move(&mut moves, &mut scores, idx);
            let action = moves.get(idx).expect("index in bounds");
            let Some(undo) = board.make_move(action) else {
                continue;
            };
            let score = if idx == 0 {
                -self.negamax(board, depth - 1, 1, -beta, -alpha, cancel)
            } else {
                let probe = -self.negamax(board, depth - 1, 1, -alpha - 1, -alpha, cancel);
                if probe > alpha && probe < beta && !self.aborted {
                    -self.negamax(board, depth - 1, 1, -beta, -alpha, cancel)
                } else {
                    probe
                }
            };
            board.unmake_move(action, undo);

            if self.aborted {
                break;
            }
            if score > best_score {
                best_score = score;
                best_move = Some(action);
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        break;
                    }
                }
            }
        }

        if !self.aborted {
            let bound = classify_bound(best_score, orig_alpha, beta);
            self.tt
                .store(board.zobrist_hash(), best_move, best_score, depth, bound, 0);
        }
        (best_score, best_move)
    }

    fn negamax(
        &mut self,
        board: &mut ChessBoard,
        depth: u8,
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

        let hash = board.zobrist_hash();
        if board.halfmove_clock() >= 100
            || board.is_insufficient_material()
            || self.rep.contains(hash)
        {
            return 0;
        }

        let is_pv = beta - alpha > 1;
        let orig_alpha = alpha;
        let mut tt_move = None;
        if let Some(entry) = self.tt.probe(hash, ply) {
            self.tt_hits += 1;
            tt_move = entry.best_move;
            if !is_pv && entry.depth >= depth {
                match entry.bound {
                    BoundKind::Exact => return entry.score,
                    BoundKind::Lower if entry.score >= beta => return entry.score,
                    BoundKind::Upper if entry.score <= alpha => return entry.score,
                    _ => {}
                }
            }
        }

        let in_check = board.in_check(board.side_to_move());
        let eff_depth = if in_check && ply < MAX_PLY - 2 {
            depth.saturating_add(1)
        } else {
            depth
        };

        if eff_depth == 0 {
            return self.quiescence(board, ply, alpha, beta, cancel);
        }

        if !is_pv
            && !in_check
            && eff_depth >= 3
            && beta.abs() < MATE_THRESHOLD
            && board.has_non_pawn_material(board.side_to_move())
        {
            let (prev_ep, prev_hash) = board.make_null_move();
            let r = 2 + u8::from(eff_depth >= 6);
            let null_depth = eff_depth.saturating_sub(1 + r);
            let null_score = -self.negamax(board, null_depth, ply + 1, -beta, -beta + 1, cancel);
            board.unmake_null_move(prev_ep, prev_hash);
            if self.aborted {
                return 0;
            }
            if null_score >= beta {
                return beta;
            }
        }

        let mut moves = ActionList::<256>::new();
        generate_legal_moves(board, &mut moves);
        if moves.is_empty() {
            return if in_check {
                -MATE_SCORE + ply as i32
            } else {
                0
            };
        }

        let pushed_rep = self.rep.push(hash);
        let mut scores = [0i32; 256];
        self.ordering
            .score_moves(board, &moves, tt_move, ply, &mut scores);

        let mut best_move = moves.get(0);
        let mut best_score = -INF_SCORE;

        for idx in 0..moves.len() {
            pick_best_move(&mut moves, &mut scores, idx);
            let action = moves.get(idx).expect("index in bounds");
            let is_tactical = is_tactical_move(board, action);
            let Some(undo) = board.make_move(action) else {
                continue;
            };

            let score = if idx == 0 {
                -self.negamax(board, eff_depth - 1, ply + 1, -beta, -alpha, cancel)
            } else {
                let gives_check = board.in_check(board.side_to_move());
                let reduce = eff_depth >= 3
                    && idx >= 4
                    && !in_check
                    && !gives_check
                    && !is_tactical
                    && !self.ordering.is_killer(ply, action);
                let red_depth = if reduce { eff_depth - 2 } else { eff_depth - 1 };
                let mut probe =
                    -self.negamax(board, red_depth, ply + 1, -alpha - 1, -alpha, cancel);
                if probe > alpha && reduce && !self.aborted {
                    probe =
                        -self.negamax(board, eff_depth - 1, ply + 1, -alpha - 1, -alpha, cancel);
                }
                if probe > alpha && probe < beta && !self.aborted {
                    probe = -self.negamax(board, eff_depth - 1, ply + 1, -beta, -alpha, cancel);
                }
                probe
            };

            board.unmake_move(action, undo);

            if self.aborted {
                break;
            }
            if score > best_score {
                best_score = score;
                best_move = Some(action);
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        if !is_tactical {
                            self.ordering.record_killer(ply, action);
                            self.ordering.record_history(
                                board.side_to_move().index(),
                                action,
                                eff_depth,
                            );
                        }
                        break;
                    }
                }
            }
        }

        self.rep.pop_if(pushed_rep);

        if !self.aborted {
            let bound = classify_bound(best_score, orig_alpha, beta);
            self.tt
                .store(hash, best_move, best_score, eff_depth, bound, ply);
        }
        best_score
    }

    fn quiescence(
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

#[inline]
fn classify_bound(best_score: i32, orig_alpha: i32, beta: i32) -> BoundKind {
    if best_score <= orig_alpha {
        BoundKind::Upper
    } else if best_score >= beta {
        BoundKind::Lower
    } else {
        BoundKind::Exact
    }
}

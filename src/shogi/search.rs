//! Zero-allocation iterative-deepening PVS, quiescence, and bounded-memory Shogi search engine.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::core::{Action, AgentDecision, Board, SearchLimits, SearchStats};

use super::attacks::in_check;
use super::board::ShogiBoard;
use super::eval::evaluate;
use super::movegen::{generate_legal_actions, generate_legal_tactical_moves};
pub use super::ordering::MAX_SHOGI_PLY;
use super::ordering::{
    is_search_repetition, is_tactical_action, pick_next_move, score_move_list, ShogiSearchScratch,
    MAX_PATH_HASHES, MAX_Q_EXTRA_PLY, MAX_SCRATCH_PLY,
};
use super::tt::{
    pack_action, score_from_tt, ShogiTranspositionTable, MATE_SCORE, MATE_THRESHOLD,
    NO_PACKED_MOVE, TT_EXACT, TT_LOWER, TT_UPPER,
};

const INF_SCORE: i32 = 30_000;
const CANCEL_CHECK_MASK: u64 = 255;

struct SearchRuntime<'a> {
    cancel: &'a AtomicBool,
    deadline: Instant,
    max_nodes: u64,
    nodes: u64,
    tt_hits: u64,
    aborted: bool,
    base_hash_len: usize,
}

impl SearchRuntime<'_> {
    #[inline]
    fn check_abort(&mut self) -> bool {
        if self.aborted {
            return true;
        }
        if (self.nodes & CANCEL_CHECK_MASK) == 0
            && (self.cancel.load(Ordering::Relaxed)
                || Instant::now() >= self.deadline
                || (self.max_nodes > 0 && self.nodes >= self.max_nodes))
        {
            self.aborted = true;
            return true;
        }
        false
    }
}

/// Bounded-memory, zero-hot-path-allocation Shogi search engine.
pub struct ShogiSearchEngine {
    tt: ShogiTranspositionTable,
    scratch: Box<ShogiSearchScratch>,
}

impl ShogiSearchEngine {
    /// Constructs a Shogi search engine with a fixed transposition table budget in MiB (`1..=16`).
    pub fn new(tt_mib: usize) -> Self {
        Self {
            tt: ShogiTranspositionTable::new_mib(tt_mib),
            scratch: ShogiSearchScratch::new_boxed(),
        }
    }

    /// Returns the fixed heap byte footprint of the transposition table.
    #[inline]
    pub fn tt_byte_size(&self) -> usize {
        self.tt.byte_size()
    }

    /// Clears transposition entries, killers, and history scores without reallocating.
    pub fn reset(&mut self) {
        self.tt.clear();
        self.scratch.clear_all();
    }

    /// Runs iterative deepening PVS from `root` respecting `limits` and `cancel`.
    pub fn search(
        &mut self,
        root: &ShogiBoard,
        history_hashes: &[u64],
        limits: SearchLimits,
        cancel: &AtomicBool,
    ) -> Option<AgentDecision> {
        let limits = limits.clamped();
        let mut board = *root;
        generate_legal_actions(&mut board, &mut self.scratch.move_lists[0]);
        if self.scratch.move_lists[0].is_empty() {
            return None;
        }

        let start = Instant::now();
        let mut rt = SearchRuntime {
            cancel,
            deadline: start + Duration::from_millis(limits.max_time_ms),
            max_nodes: limits.max_nodes,
            nodes: 0,
            tt_hits: 0,
            aborted: false,
            base_hash_len: 0,
        };

        let copy_len = history_hashes.len().min(MAX_PATH_HASHES - MAX_SCRATCH_PLY);
        let start_slice = history_hashes.len().saturating_sub(copy_len);
        self.scratch.path_hashes[..copy_len]
            .copy_from_slice(&history_hashes[start_slice..start_slice + copy_len]);
        if copy_len == 0 || self.scratch.path_hashes[copy_len - 1] != board.zobrist_hash() {
            self.scratch.path_hashes[copy_len] = board.zobrist_hash();
            rt.base_hash_len = copy_len + 1;
        } else {
            rt.base_hash_len = copy_len;
        }

        self.tt.next_generation();
        self.scratch.decay_for_new_search();

        let mut best_action = self.scratch.move_lists[0].get(0)?;
        let mut best_score = 0i32;
        let mut completed_depth = 0u8;
        let max_depth = limits.max_depth.min(MAX_SHOGI_PLY as u8);

        for depth in 1..=max_depth {
            if depth > 1
                && (rt.cancel.load(Ordering::Relaxed)
                    || Instant::now() >= rt.deadline
                    || (rt.max_nodes > 0 && rt.nodes >= rt.max_nodes))
            {
                break;
            }
            let (iter_score, iter_move) = self.search_root(&mut board, depth, &mut rt);
            if !rt.aborted {
                if let Some(mv) = iter_move {
                    best_action = mv;
                    best_score = iter_score;
                    completed_depth = depth;
                    if best_score.abs() > MATE_THRESHOLD {
                        break;
                    }
                }
            } else {
                if completed_depth == 0 {
                    if let Some(mv) = iter_move {
                        best_action = mv;
                        best_score = iter_score;
                        completed_depth = 1;
                    }
                }
                break;
            }
        }

        Some(AgentDecision {
            action: best_action,
            stats: SearchStats {
                depth: completed_depth.max(1),
                nodes: rt.nodes.max(1),
                score_cp: best_score,
                elapsed_ms: start.elapsed().as_millis() as u64,
                tt_hits: rt.tt_hits,
            },
        })
    }

    fn search_root(
        &mut self,
        board: &mut ShogiBoard,
        depth: u8,
        rt: &mut SearchRuntime<'_>,
    ) -> (i32, Option<Action>) {
        let tt_move = self
            .tt
            .probe(board.zobrist_hash())
            .map_or(NO_PACKED_MOVE, |e| e.best_move);
        score_move_list(board, &mut self.scratch, 0, tt_move);

        let count = self.scratch.move_lists[0].len();
        let mut alpha = -INF_SCORE;
        let beta = INF_SCORE;
        let mut best_score = -INF_SCORE;
        let mut best_action = None;

        for idx in 0..count {
            let action = pick_next_move(&mut self.scratch, 0, idx);
            let Some(undo) = board.make_move(action) else {
                continue;
            };
            let score = if idx == 0 {
                -self.pvs(board, depth.saturating_sub(1), 1, -beta, -alpha, true, rt)
            } else {
                let mut s = -self.pvs(
                    board,
                    depth.saturating_sub(1),
                    1,
                    -alpha - 1,
                    -alpha,
                    true,
                    rt,
                );
                if !rt.aborted && s > alpha && s < beta {
                    s = -self.pvs(board, depth.saturating_sub(1), 1, -beta, -alpha, true, rt);
                }
                s
            };
            board.unmake_move(undo);

            if rt.aborted {
                return (best_score, best_action);
            }
            if score > best_score {
                best_score = score;
                best_action = Some(action);
                if score > alpha {
                    alpha = score;
                }
            }
        }

        if let Some(mv) = best_action {
            self.tt.store(
                board.zobrist_hash(),
                depth,
                best_score,
                0,
                TT_EXACT,
                pack_action(mv),
            );
        }
        (best_score, best_action)
    }

    #[allow(clippy::too_many_arguments)]
    fn pvs(
        &mut self,
        board: &mut ShogiBoard,
        depth: u8,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        allow_null: bool,
        rt: &mut SearchRuntime<'_>,
    ) -> i32 {
        rt.nodes += 1;
        if rt.check_abort() {
            return 0;
        }

        let hash = board.zobrist_hash();
        let path_idx = rt.base_hash_len + ply - 1;
        if is_search_repetition(&self.scratch.path_hashes, path_idx, rt.base_hash_len, hash) {
            return 0;
        }

        let checked = in_check(board, board.side_to_move());
        let eff_depth = if checked && ply + 1 < MAX_SHOGI_PLY {
            depth.saturating_add(1)
        } else {
            depth
        };

        if eff_depth == 0 || ply >= MAX_SHOGI_PLY {
            return self.qsearch(board, ply, alpha, beta, 0, rt);
        }

        let orig_alpha = alpha;
        let mut tt_move = NO_PACKED_MOVE;
        if let Some(entry) = self.tt.probe(hash) {
            rt.tt_hits += 1;
            tt_move = entry.best_move;
            if entry.depth >= eff_depth {
                let tt_score = score_from_tt(entry.score, ply);
                match entry.flag {
                    TT_EXACT => return tt_score,
                    TT_LOWER if tt_score >= beta => return tt_score,
                    TT_UPPER if tt_score <= alpha => return tt_score,
                    _ => {}
                }
            }
        }

        if path_idx < MAX_PATH_HASHES {
            self.scratch.path_hashes[path_idx] = hash;
        }

        if allow_null
            && !checked
            && eff_depth >= 3
            && beta.abs() < MATE_THRESHOLD
            && board.has_non_king_material(board.side_to_move())
        {
            board.make_null_move();
            let null_depth = eff_depth.saturating_sub(3);
            let score = -self.pvs(board, null_depth, ply + 1, -beta, -beta + 1, false, rt);
            board.unmake_null_move();
            if rt.aborted {
                return 0;
            }
            if score >= beta {
                return beta;
            }
        }

        generate_legal_actions(board, &mut self.scratch.move_lists[ply]);
        let count = self.scratch.move_lists[ply].len();
        if count == 0 {
            return -MATE_SCORE + (ply as i32);
        }

        score_move_list(board, &mut self.scratch, ply, tt_move);

        let mut best_score = -INF_SCORE;
        let mut best_packed = NO_PACKED_MOVE;

        for idx in 0..count {
            let action = pick_next_move(&mut self.scratch, ply, idx);
            let tactical = is_tactical_action(board, action);
            let packed = pack_action(action);

            let Some(undo) = board.make_move(action) else {
                continue;
            };
            let gives_check = in_check(board, board.side_to_move());

            let next_depth = eff_depth - 1;
            let score = if idx == 0 {
                -self.pvs(board, next_depth, ply + 1, -beta, -alpha, true, rt)
            } else {
                let reduce = eff_depth >= 3
                    && idx >= 4
                    && !checked
                    && !gives_check
                    && !tactical
                    && packed != self.scratch.killers[ply][0]
                    && packed != self.scratch.killers[ply][1];
                let reduced_depth = if reduce {
                    next_depth.saturating_sub(1)
                } else {
                    next_depth
                };
                let mut s = -self.pvs(board, reduced_depth, ply + 1, -alpha - 1, -alpha, true, rt);
                if !rt.aborted && reduce && s > alpha {
                    s = -self.pvs(board, next_depth, ply + 1, -alpha - 1, -alpha, true, rt);
                }
                if !rt.aborted && s > alpha && s < beta {
                    s = -self.pvs(board, next_depth, ply + 1, -beta, -alpha, true, rt);
                }
                s
            };
            board.unmake_move(undo);

            if rt.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_packed = packed;
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        if !tactical {
                            self.scratch.record_killer(ply, packed);
                            self.scratch.record_history(board, action, eff_depth);
                        }
                        break;
                    }
                }
            }
        }

        let flag = if best_score <= orig_alpha {
            TT_UPPER
        } else if best_score >= beta {
            TT_LOWER
        } else {
            TT_EXACT
        };
        self.tt
            .store(hash, eff_depth, best_score, ply, flag, best_packed);
        best_score
    }

    fn qsearch(
        &mut self,
        board: &mut ShogiBoard,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        q_ply: usize,
        rt: &mut SearchRuntime<'_>,
    ) -> i32 {
        rt.nodes += 1;
        if rt.check_abort() {
            return 0;
        }

        let checked = in_check(board, board.side_to_move());
        if !checked {
            let stand_pat = evaluate(board);
            if stand_pat >= beta {
                return beta;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        if ply >= MAX_SCRATCH_PLY - 1 || q_ply >= MAX_Q_EXTRA_PLY {
            return evaluate(board);
        }

        generate_legal_tactical_moves(board, &mut self.scratch.move_lists[ply]);
        let count = self.scratch.move_lists[ply].len();
        if count == 0 {
            if checked {
                return -MATE_SCORE + (ply as i32);
            }
            return alpha;
        }

        score_move_list(board, &mut self.scratch, ply, NO_PACKED_MOVE);

        for idx in 0..count {
            let action = pick_next_move(&mut self.scratch, ply, idx);
            let Some(undo) = board.make_move(action) else {
                continue;
            };
            let score = -self.qsearch(board, ply + 1, -beta, -alpha, q_ply + 1, rt);
            board.unmake_move(undo);

            if rt.aborted {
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

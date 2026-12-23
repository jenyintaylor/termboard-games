//! Bounded-memory, zero-allocation Go alpha-beta search engine with cooperative cancellation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::core::{Action, AgentDecision, Board, SearchLimits, SearchStats};

use super::board::GoBoard;
use super::candidates::{
    decode_action, generate_candidates, Candidate, INNER_BEAM, MAX_CANDIDATES, NO_MOVE, ROOT_BEAM,
};
use super::eval::{evaluate_position, evaluate_terminal, PASS_MOVE_INDEX, TERMINAL_WIN_SCORE};
use super::regions::RegionMap;
use super::rules::contains_stone_hash;
use super::tt::{GoTranspositionTable, TT_EXACT, TT_LOWER, TT_UPPER};
use super::zobrist::MAX_BOARD_CELLS;

const MAX_GO_PLY: usize = 24;
const MAX_SEARCH_HASHES: usize = 2080;
const CANCEL_CHECK_MASK: u64 = 255;
const INF_SCORE: i32 = 1_000_000;

struct GoSearchScratch {
    captured_bufs: [[u16; MAX_BOARD_CELLS]; MAX_GO_PLY],
    cand_bufs: [[Candidate; MAX_CANDIDATES]; MAX_GO_PLY],
    region_map: RegionMap,
    path_hashes: [u64; MAX_SEARCH_HASHES],
    history: [[i32; MAX_BOARD_CELLS]; 2],
}

impl GoSearchScratch {
    fn new_boxed() -> Box<Self> {
        Box::new(Self {
            captured_bufs: [[0u16; MAX_BOARD_CELLS]; MAX_GO_PLY],
            cand_bufs: [[Candidate::default(); MAX_CANDIDATES]; MAX_GO_PLY],
            region_map: RegionMap::new(),
            path_hashes: [0u64; MAX_SEARCH_HASHES],
            history: [[0i32; MAX_BOARD_CELLS]; 2],
        })
    }

    fn decay_history(&mut self) {
        for side_hist in &mut self.history {
            for cell in side_hist {
                *cell >>= 1;
            }
        }
    }
}

struct SearchRuntime<'a> {
    cancel: &'a AtomicBool,
    deadline: Instant,
    max_nodes: u64,
    nodes: u64,
    tt_hits: u64,
    aborted: bool,
    komi_halves: i32,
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

/// Bounded-memory, zero-hot-path-allocation Go search engine.
pub struct GoSearchEngine {
    tt: GoTranspositionTable,
    scratch: Box<GoSearchScratch>,
}

impl GoSearchEngine {
    /// Constructs a Go search engine with fixed TT size in MiB (`1..=16`).
    pub fn new(tt_mib: usize) -> Self {
        Self {
            tt: GoTranspositionTable::new_mib(tt_mib),
            scratch: GoSearchScratch::new_boxed(),
        }
    }

    /// Returns the fixed transposition table byte footprint.
    #[inline]
    pub fn tt_byte_size(&self) -> usize {
        self.tt.byte_size()
    }

    /// Resets cached search tables without heap allocation.
    pub fn reset(&mut self) {
        self.tt.clear();
        for side_hist in &mut self.scratch.history {
            side_hist.fill(0);
        }
    }

    /// Searches `board` under `limits` and `cancel` with zero heap allocations.
    pub fn search(
        &mut self,
        board: &GoBoard,
        position_hashes: &[u64],
        komi_halves: i32,
        limits: SearchLimits,
        cancel: &AtomicBool,
    ) -> Option<AgentDecision> {
        let clamped = limits.clamped();
        let started = Instant::now();
        let deadline = started + Duration::from_millis(clamped.max_time_ms);

        self.scratch.decay_history();
        let copy_len = position_hashes.len().min(MAX_SEARCH_HASHES - MAX_GO_PLY);
        let start_src = position_hashes.len().saturating_sub(copy_len);
        self.scratch.path_hashes[..copy_len].copy_from_slice(&position_hashes[start_src..]);

        let mut work_board = *board;
        let tt_move = self
            .tt
            .probe(work_board.zobrist_hash())
            .map(|e| e.best_move)
            .unwrap_or(NO_MOVE);

        let root_count = self.gen_ply_candidates(&mut work_board, 0, copy_len, tt_move, ROOT_BEAM);
        if root_count == 0 {
            return Some(AgentDecision {
                action: Action::Pass,
                stats: SearchStats {
                    depth: 1,
                    nodes: 1,
                    score_cp: evaluate_terminal(&work_board, komi_halves),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    tt_hits: 0,
                },
            });
        }

        let mut best_move = self.scratch.cand_bufs[0][0].index;
        let mut best_score = 0i32;
        let mut completed_depth = 1u8;

        if root_count == 1 && best_move == PASS_MOVE_INDEX {
            return Some(AgentDecision {
                action: Action::Pass,
                stats: SearchStats {
                    depth: 1,
                    nodes: 1,
                    score_cp: evaluate_terminal(&work_board, komi_halves),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    tt_hits: 0,
                },
            });
        }

        let max_depth = clamped.max_depth.min((MAX_GO_PLY - 2) as u8);
        let mut rt = SearchRuntime {
            cancel,
            deadline,
            max_nodes: clamped.max_nodes,
            nodes: 0,
            tt_hits: 0,
            aborted: false,
            komi_halves,
            base_hash_len: copy_len,
        };

        for depth in 1..=max_depth {
            if rt.cancel.load(Ordering::Relaxed)
                || Instant::now() >= rt.deadline
                || (rt.max_nodes > 0 && rt.nodes >= rt.max_nodes)
            {
                break;
            }
            let (score, mv) = self.search_root(&mut work_board, depth, best_move, &mut rt);
            if !rt.aborted && mv != NO_MOVE {
                best_move = mv;
                best_score = score;
                completed_depth = depth;
                if best_score.abs() >= TERMINAL_WIN_SCORE {
                    break;
                }
            } else if depth == 1 && mv != NO_MOVE {
                best_move = mv;
                best_score = score;
            }
            if rt.aborted {
                break;
            }
        }

        let action = decode_action(&work_board, best_move);
        Some(AgentDecision {
            action,
            stats: SearchStats {
                depth: completed_depth,
                nodes: rt.nodes.max(1),
                score_cp: best_score,
                elapsed_ms: started.elapsed().as_millis() as u64,
                tt_hits: rt.tt_hits,
            },
        })
    }

    fn gen_ply_candidates(
        &mut self,
        board: &mut GoBoard,
        ply: usize,
        hash_len: usize,
        tt_move: u16,
        beam: usize,
    ) -> usize {
        let scratch = &mut *self.scratch;
        generate_candidates(
            board,
            &scratch.path_hashes[..hash_len],
            tt_move,
            beam,
            &mut scratch.region_map,
            &mut scratch.captured_bufs[ply],
            &scratch.history,
            &mut scratch.cand_bufs[ply],
        )
    }

    fn search_root(
        &mut self,
        board: &mut GoBoard,
        depth: u8,
        prev_best: u16,
        rt: &mut SearchRuntime<'_>,
    ) -> (i32, u16) {
        let count = self.gen_ply_candidates(board, 0, rt.base_hash_len, prev_best, ROOT_BEAM);
        if count == 0 {
            return (evaluate_terminal(board, rt.komi_halves), PASS_MOVE_INDEX);
        }

        let mut alpha = -INF_SCORE;
        let beta = INF_SCORE;
        let mut best_score = -INF_SCORE;
        let mut best_mv = self.scratch.cand_bufs[0][0].index;

        for i in 0..count {
            if rt.check_abort() {
                break;
            }
            let mv = self.scratch.cand_bufs[0][i].index;
            let Some(score) = self.eval_child_move(board, 0, mv, depth, alpha, beta, rt) else {
                continue;
            };
            if rt.aborted {
                break;
            }
            if score > best_score {
                best_score = score;
                best_mv = mv;
                if score > alpha {
                    alpha = score;
                }
            }
        }

        if !rt.aborted {
            self.tt
                .store(board.zobrist_hash(), depth, best_score, TT_EXACT, best_mv);
        }
        (best_score, best_mv)
    }

    fn negamax(
        &mut self,
        board: &mut GoBoard,
        ply: usize,
        depth: u8,
        mut alpha: i32,
        beta: i32,
        rt: &mut SearchRuntime<'_>,
    ) -> i32 {
        rt.nodes += 1;
        if rt.check_abort() {
            return 0;
        }
        if board.consecutive_passes() >= 2 {
            return evaluate_terminal(board, rt.komi_halves);
        }
        if depth == 0 || ply + 1 >= MAX_GO_PLY {
            return evaluate_position(board, rt.komi_halves, &mut self.scratch.region_map);
        }

        let key = board.zobrist_hash();
        let orig_alpha = alpha;
        let mut tt_move = NO_MOVE;
        if let Some(entry) = self.tt.probe(key) {
            rt.tt_hits += 1;
            tt_move = entry.best_move;
            if entry.depth >= depth {
                match entry.flag {
                    TT_EXACT => return entry.score,
                    TT_LOWER if entry.score >= beta => return entry.score,
                    TT_UPPER if entry.score <= alpha => return entry.score,
                    _ => {}
                }
            }
        }

        let hash_len = rt.base_hash_len + ply;
        let count = self.gen_ply_candidates(board, ply, hash_len, tt_move, INNER_BEAM);
        if count == 0 {
            return evaluate_terminal(board, rt.komi_halves);
        }

        let mut best_score = -INF_SCORE;
        let mut best_mv = NO_MOVE;

        for i in 0..count {
            let mv = self.scratch.cand_bufs[ply][i].index;
            let Some(score) = self.eval_child_move(board, ply, mv, depth, alpha, beta, rt) else {
                continue;
            };
            if rt.aborted {
                return 0;
            }
            if score > best_score {
                best_score = score;
                best_mv = mv;
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        if mv < PASS_MOVE_INDEX {
                            let s = board.side_to_move().index();
                            let bonus = (depth as i32) * (depth as i32) * 8;
                            self.scratch.history[s][mv as usize] =
                                self.scratch.history[s][mv as usize].saturating_add(bonus);
                        }
                        break;
                    }
                }
            }
        }

        if best_mv == NO_MOVE {
            return evaluate_position(board, rt.komi_halves, &mut self.scratch.region_map);
        }

        let flag = if best_score <= orig_alpha {
            TT_UPPER
        } else if best_score >= beta {
            TT_LOWER
        } else {
            TT_EXACT
        };
        self.tt.store(key, depth, best_score, flag, best_mv);
        best_score
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_child_move(
        &mut self,
        board: &mut GoBoard,
        ply: usize,
        mv: u16,
        depth: u8,
        alpha: i32,
        beta: i32,
        rt: &mut SearchRuntime<'_>,
    ) -> Option<i32> {
        let hash_len = rt.base_hash_len + ply;
        if mv == PASS_MOVE_INDEX {
            let undo = board.play_pass();
            self.scratch.path_hashes[hash_len] = board.stone_hash();
            let score = -self.negamax(board, ply + 1, depth - 1, -beta, -alpha, rt);
            board.unmake_move(undo, &[]);
            return Some(score);
        }

        let undo = board
            .play_place_index(mv as usize, &mut self.scratch.captured_bufs[ply])
            .ok()?;
        let new_hash = board.stone_hash();
        if contains_stone_hash(&self.scratch.path_hashes[..hash_len], new_hash) {
            board.unmake_move(undo, &self.scratch.captured_bufs[ply]);
            return None;
        }
        self.scratch.path_hashes[hash_len] = new_hash;
        let score = -self.negamax(board, ply + 1, depth - 1, -beta, -alpha, rt);
        board.unmake_move(undo, &self.scratch.captured_bufs[ply]);
        Some(score)
    }
}

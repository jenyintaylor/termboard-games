//! Zero-allocation Shogi search scratch arena, killer/history tables, and move ordering.

use crate::core::{Action, ActionList, Coord};

use super::board::ShogiBoard;
use super::eval::board_piece_cp;
use super::piece::{ShogiPieceKind, SHOGI_KIND_COUNT};
use super::tt::{pack_action, NO_PACKED_MOVE};

/// Maximum search recursion depth in plies.
pub const MAX_SHOGI_PLY: usize = 48;

pub(super) const MAX_Q_EXTRA_PLY: usize = 8;
pub(super) const MAX_SCRATCH_PLY: usize = MAX_SHOGI_PLY + MAX_Q_EXTRA_PLY + 2;
pub(super) const MAX_PATH_HASHES: usize = 2048 + MAX_SCRATCH_PLY;

pub(super) struct ShogiSearchScratch {
    pub(super) move_lists: [ActionList<640>; MAX_SCRATCH_PLY],
    pub(super) score_lists: [[i32; 640]; MAX_SCRATCH_PLY],
    pub(super) killers: [[u16; 2]; MAX_SCRATCH_PLY],
    pub(super) history: [[[i32; 81]; SHOGI_KIND_COUNT]; 2],
    pub(super) path_hashes: [u64; MAX_PATH_HASHES],
}

impl ShogiSearchScratch {
    pub(super) fn new_boxed() -> Box<Self> {
        Box::new(Self {
            move_lists: std::array::from_fn(|_| ActionList::<640>::new()),
            score_lists: [[0i32; 640]; MAX_SCRATCH_PLY],
            killers: [[NO_PACKED_MOVE; 2]; MAX_SCRATCH_PLY],
            history: [[[0i32; 81]; SHOGI_KIND_COUNT]; 2],
            path_hashes: [0u64; MAX_PATH_HASHES],
        })
    }

    pub(super) fn clear_all(&mut self) {
        self.killers.fill([NO_PACKED_MOVE; 2]);
        for side in &mut self.history {
            side.fill([0i32; 81]);
        }
    }

    pub(super) fn decay_for_new_search(&mut self) {
        self.killers.fill([NO_PACKED_MOVE; 2]);
        for side in &mut self.history {
            for kind in side {
                for cell in kind {
                    *cell >>= 2;
                }
            }
        }
    }

    #[inline]
    pub(super) fn record_killer(&mut self, ply: usize, packed: u16) {
        if ply < MAX_SCRATCH_PLY && self.killers[ply][0] != packed {
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = packed;
        }
    }

    #[inline]
    pub(super) fn record_history(&mut self, board: &ShogiBoard, action: Action, depth: u8) {
        let side = board.side_to_move().index();
        let (kind_idx, to) = match action {
            Action::Move { from, to, .. } => {
                let Some(p) = board.get(from) else {
                    return;
                };
                (p.kind.id() as usize, to)
            }
            Action::Drop { piece_kind, to } => {
                let idx = piece_kind as usize;
                if idx >= SHOGI_KIND_COUNT {
                    return;
                }
                (idx, to)
            }
            Action::Place { .. } | Action::Pass | Action::Resign => return,
        };
        let sq = (to.row as usize) * 9 + (to.col as usize);
        let bonus = (depth as i32) * (depth as i32) * 8;
        let entry = &mut self.history[side][kind_idx][sq];
        *entry = (*entry + bonus).min(400_000);
    }
}

#[inline]
pub(super) fn is_tactical_action(board: &ShogiBoard, action: Action) -> bool {
    match action {
        Action::Move { to, promotion, .. } => board.get(to).is_some() || promotion.is_some(),
        Action::Drop { .. } | Action::Place { .. } | Action::Pass | Action::Resign => false,
    }
}

pub(super) fn score_move_list(
    board: &ShogiBoard,
    scratch: &mut ShogiSearchScratch,
    ply: usize,
    tt_move: u16,
) {
    let us = board.side_to_move();
    let opp_king = board.king_coord(us.opponent());
    let k0 = scratch.killers[ply][0];
    let k1 = scratch.killers[ply][1];
    let count = scratch.move_lists[ply].len();

    for i in 0..count {
        let action = scratch.move_lists[ply].as_slice()[i];
        let packed = pack_action(action);
        let score = if packed == tt_move && tt_move != NO_PACKED_MOVE {
            2_000_000
        } else {
            score_single_action(board, scratch, action, packed, k0, k1, opp_king)
        };
        scratch.score_lists[ply][i] = score;
    }
}

#[inline]
fn score_single_action(
    board: &ShogiBoard,
    scratch: &ShogiSearchScratch,
    action: Action,
    packed: u16,
    k0: u16,
    k1: u16,
    opp_king: Option<Coord>,
) -> i32 {
    let us = board.side_to_move().index();
    match action {
        Action::Move {
            from,
            to,
            promotion,
        } => {
            let attacker = board.get(from);
            let attacker_cp = attacker.map_or(100, |p| board_piece_cp(p.kind));
            let promo_bonus = if promotion.is_some() { 350 } else { 0 };
            if let Some(victim) = board.get(to) {
                return 1_000_000 + board_piece_cp(victim.kind) * 16 - attacker_cp + promo_bonus;
            }
            if promotion.is_some() {
                return 900_000 + attacker_cp;
            }
            if packed == k0 {
                return 700_000;
            }
            if packed == k1 {
                return 650_000;
            }
            let kind_idx = attacker.map_or(0, |p| p.kind.id() as usize);
            let sq = (to.row as usize) * 9 + (to.col as usize);
            let near_king = opp_king.map_or(0, |k| king_proximity_bonus(to, k));
            scratch.history[us][kind_idx][sq] + near_king
        }
        Action::Drop { piece_kind, to } => {
            let kind = ShogiPieceKind::from_id(piece_kind).unwrap_or(ShogiPieceKind::Pawn);
            let cp = board_piece_cp(kind);
            if let Some(k) = opp_king {
                let dr = (to.row as i8 - k.row as i8).abs();
                let dc = (to.col as i8 - k.col as i8).abs();
                let dist = dr.max(dc);
                if dist <= 1 {
                    return 860_000 + cp;
                }
                if dist == 2 {
                    return 760_000 + (cp / 2);
                }
                if (kind == ShogiPieceKind::Rook && (dr == 0 || dc == 0))
                    || (kind == ShogiPieceKind::Bishop && dr == dc)
                {
                    return 780_000 + (cp / 4);
                }
            }
            if packed == k0 {
                return 700_000;
            }
            if packed == k1 {
                return 650_000;
            }
            let sq = (to.row as usize) * 9 + (to.col as usize);
            scratch.history[us][kind.id() as usize][sq] - 10_000
        }
        Action::Place { .. } | Action::Pass | Action::Resign => -1_000_000,
    }
}

#[inline]
fn king_proximity_bonus(to: Coord, king: Coord) -> i32 {
    let dist = (to.row as i8 - king.row as i8)
        .abs()
        .max((to.col as i8 - king.col as i8).abs());
    match dist {
        1 => 1200,
        2 => 450,
        _ => 0,
    }
}

pub(super) const fn is_search_repetition(
    hashes: &[u64],
    current_len: usize,
    base_len: usize,
    key: u64,
) -> bool {
    let limit = if current_len < hashes.len() {
        current_len
    } else {
        hashes.len()
    };
    let mut prior = 0usize;
    let mut idx = limit;
    while idx > 0 {
        idx -= 1;
        if hashes[idx] == key {
            if idx >= base_len {
                return true;
            }
            prior += 1;
            if prior >= 3 {
                return true;
            }
        }
    }
    false
}

#[inline]
pub(super) fn pick_next_move(scratch: &mut ShogiSearchScratch, ply: usize, start: usize) -> Action {
    let count = scratch.move_lists[ply].len();
    let mut best_idx = start;
    let mut best_score = scratch.score_lists[ply][start];
    let mut i = start + 1;
    while i < count {
        if scratch.score_lists[ply][i] > best_score {
            best_score = scratch.score_lists[ply][i];
            best_idx = i;
        }
        i += 1;
    }
    if best_idx != start {
        scratch.move_lists[ply].swap(start, best_idx);
        scratch.score_lists[ply].swap(start, best_idx);
    }
    scratch.move_lists[ply].as_slice()[start]
}

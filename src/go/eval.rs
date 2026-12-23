//! Zero-allocation Go tactical move analyzer and static board evaluator.

use crate::core::{Piece, Side};

use super::board::GoBoard;
use super::regions::{is_true_eye, RegionMap};
use super::rules::{contains_stone_hash, score_board};
use super::types::CellBits;
use super::zobrist::MAX_BOARD_CELLS;

/// Base score magnitude for guaranteed terminal double-pass territory wins.
pub const TERMINAL_WIN_SCORE: i32 = 250_000;

/// Encoded pass move sentinel inside compact `u16` candidate indices.
pub const PASS_MOVE_INDEX: u16 = MAX_BOARD_CELLS as u16;

/// Compact tactical classification of a single legal stone placement.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct MoveTactics {
    /// Number of enemy stones immediately captured by this placement.
    pub captures: u16,
    /// Number of own stones currently in atari rescued to at least 2 liberties.
    pub saved_atari_stones: u16,
    /// Number of enemy stones placed into atari (1 liberty) by this move.
    pub enemy_atari_stones: u16,
    /// Resulting liberties of the mover's group (capped at 4).
    pub own_libs_after: u16,
    /// Resulting size of the mover's group.
    pub own_stones_after: u16,
    /// True if placement fills an own pure true eye.
    pub fills_true_eye: bool,
    /// True if placement captures nothing and leaves own group with only 1 liberty.
    pub is_self_atari: bool,
    /// True if placement is a self-atari that reduces an adjacent enemy group to 1 liberty.
    pub is_snapback_throw_in: bool,
    /// True if placement connects two distinct own groups.
    pub connects_groups: bool,
    /// True if placement is adjacent to two or more enemy stones (potential cut/wedge).
    pub cuts_enemy: bool,
}

/// Evaluates terminal exact Tromp-Taylor score from `side_to_move`'s perspective in centipoints.
#[inline]
pub fn evaluate_terminal(board: &GoBoard, komi_halves: i32) -> i32 {
    let score = score_board(board, komi_halves);
    let margin_black = score.margin_halves();
    let margin_stm = match board.side_to_move() {
        Side::First => margin_black,
        Side::Second => -margin_black,
    };
    if margin_stm > 0 {
        TERMINAL_WIN_SCORE + margin_stm * 50
    } else if margin_stm < 0 {
        -TERMINAL_WIN_SCORE + margin_stm * 50
    } else {
        0
    }
}

/// Evaluates a non-terminal Go board from `side_to_move`'s perspective in centipoints (zero alloc).
pub fn evaluate_position(board: &GoBoard, komi_halves: i32, regions: &mut RegionMap) -> i32 {
    if board.consecutive_passes() >= 2 {
        return evaluate_terminal(board, komi_halves);
    }

    regions.compute(board);
    let total = board.cell_count();
    let stm = board.side_to_move();

    let mut black_cp: i32 = (regions.black_stones as i32) * 100
        - (regions.white_stones as i32) * 100
        - komi_halves * 50;

    let mut visited_groups = CellBits::new();
    let mut stack = [0u16; MAX_BOARD_CELLS];
    let mut nb = [0usize; 4];
    let mut diag = [0usize; 4];

    for idx in 0..total {
        let Some(stone) = board.stone_at_index(idx) else {
            let owner = regions.owner[idx];
            let rsize = regions.size[idx];
            if owner != 0 && rsize <= 14 {
                let credit = if rsize <= 8 {
                    95
                } else {
                    95 - ((rsize - 8) as i32) * 8
                };
                let healthy_bonus = if regions.min_border_libs[idx] >= 2 {
                    credit
                } else {
                    credit / 3
                };
                if owner == 1 {
                    black_cp += healthy_bonus;
                } else {
                    black_cp -= healthy_bonus;
                }
            } else {
                let mut inf = 0i32;
                let n = board.neighbors_of(idx, &mut nb);
                for &adj in &nb[..n] {
                    if let Some(s) = board.stone_at_index(adj) {
                        inf += if s.side() == Side::First { 20 } else { -20 };
                    }
                }
                let dn = board.diagonals_of(idx, &mut diag);
                for &d in &diag[..dn] {
                    if let Some(s) = board.stone_at_index(d) {
                        inf += if s.side() == Side::First { 8 } else { -8 };
                    }
                }
                if owner == 1 && rsize <= 24 {
                    inf += 12;
                } else if owner == 2 && rsize <= 24 {
                    inf -= 12;
                }
                black_cp += inf.clamp(-65, 65);
            }

            if is_true_eye(board, idx, Side::First) {
                black_cp += 50;
            } else if is_true_eye(board, idx, Side::Second) {
                black_cp -= 50;
            }
            continue;
        };

        if visited_groups.get(idx) {
            continue;
        }
        let color = stone.side();
        let mut libs_seen = CellBits::new();
        let mut sp = 0usize;
        let mut g_stones = 0i32;
        let mut g_libs = 0i32;

        visited_groups.set(idx);
        stack[sp] = idx as u16;
        sp += 1;

        while sp > 0 {
            sp -= 1;
            let cur = stack[sp] as usize;
            g_stones += 1;
            let n = board.neighbors_of(cur, &mut nb);
            for &adj in &nb[..n] {
                match board.stone_at_index(adj) {
                    None => {
                        if !libs_seen.get(adj) {
                            libs_seen.set(adj);
                            g_libs += 1;
                        }
                    }
                    Some(s) if s.side() == color && !visited_groups.get(adj) => {
                        visited_groups.set(adj);
                        stack[sp] = adj as u16;
                        sp += 1;
                    }
                    Some(_) => {}
                }
            }
        }

        let health = if g_libs == 1 {
            if color != stm {
                -175 * g_stones
            } else {
                -55 * g_stones
            }
        } else if g_libs == 2 {
            -16 * g_stones
        } else {
            (g_libs.min(6) - 2) * 9
        };

        if color == Side::First {
            black_cp += health;
        } else {
            black_cp -= health;
        }
    }

    match stm {
        Side::First => black_cp,
        Side::Second => -black_cp,
    }
}

/// Analyzes a candidate placement on `board` via make/unmake with zero heap allocation.
pub fn analyze_move(
    board: &mut GoBoard,
    index: usize,
    position_hashes: &[u64],
    cap_buf: &mut [u16; MAX_BOARD_CELLS],
) -> Option<MoveTactics> {
    let side = board.side_to_move();
    let enemy = side.opponent();
    let fills_true_eye = is_true_eye(board, index, side);

    let mut nb = [0usize; 4];
    let n = board.neighbors_of(index, &mut nb);
    let mut pre_atari_stones = 0u16;
    let mut own_adj = 0usize;
    let mut enemy_adj = 0usize;
    for &adj in &nb[..n] {
        if let Some(s) = board.stone_at_index(adj) {
            if s.side() == side {
                own_adj += 1;
                let info = board.group_info_capped(adj, 2);
                if info.liberties == 1 {
                    pre_atari_stones = pre_atari_stones.saturating_add(info.stones);
                }
            } else {
                enemy_adj += 1;
            }
        }
    }

    let undo = board.play_place_index(index, cap_buf).ok()?;
    if contains_stone_hash(position_hashes, board.stone_hash()) {
        board.unmake_move(undo, cap_buf);
        return None;
    }

    let own_after = board.group_info_capped(index, 4);
    let mut enemy_atari_stones = 0u16;
    for &adj in &nb[..n] {
        if board.stone_at_index(adj).is_some_and(|s| s.side() == enemy) {
            let einfo = board.group_info_capped(adj, 2);
            if einfo.liberties == 1 {
                enemy_atari_stones = enemy_atari_stones.saturating_add(einfo.stones);
            }
        }
    }

    board.unmake_move(undo, cap_buf);

    let captures = undo.captured_count;
    let saved_atari_stones = if pre_atari_stones > 0 && own_after.liberties >= 2 {
        pre_atari_stones
    } else {
        0
    };
    let is_self_atari = captures == 0 && own_after.liberties <= 1;
    let is_snapback_throw_in = is_self_atari && enemy_atari_stones > 0;

    Some(MoveTactics {
        captures,
        saved_atari_stones,
        enemy_atari_stones,
        own_libs_after: own_after.liberties,
        own_stones_after: own_after.stones,
        fills_true_eye,
        is_self_atari,
        is_snapback_throw_in,
        connects_groups: own_adj >= 2,
        cuts_enemy: enemy_adj >= 2,
    })
}

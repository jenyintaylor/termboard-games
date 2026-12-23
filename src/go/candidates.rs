//! Zero-allocation tactical candidate generation, filtering, and ordering for `GoSearchEngine`.

use crate::core::{Action, Side};

use super::board::GoBoard;
use super::eval::{analyze_move, PASS_MOVE_INDEX};
use super::regions::{bad_shape_penalty, positional_line_bonus, RegionMap};
use super::zobrist::MAX_BOARD_CELLS;

pub(super) const MAX_CANDIDATES: usize = 28;
pub(super) const ROOT_BEAM: usize = 24;
pub(super) const INNER_BEAM: usize = 12;
pub(super) const NO_MOVE: u16 = u16::MAX;

#[derive(Copy, Clone, Default)]
pub(super) struct Candidate {
    pub(super) index: u16,
    pub(super) prior: i32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn generate_candidates(
    board: &mut GoBoard,
    position_hashes: &[u64],
    tt_move: u16,
    beam: usize,
    region_map: &mut RegionMap,
    cap_buf: &mut [u16; MAX_BOARD_CELLS],
    history: &[[i32; MAX_BOARD_CELLS]; 2],
    out: &mut [Candidate; MAX_CANDIDATES],
) -> usize {
    region_map.compute(board);
    let total = board.cell_count();
    let side = board.side_to_move();
    let own_code = if side == Side::First { 1u8 } else { 2u8 };
    let enemy_code = 3u8 - own_code;
    let black_stones = region_map.black_stones;
    let white_stones = region_map.white_stones;
    let total_stones = black_stones + white_stones;
    let both_present = black_stones >= 2 && white_stones >= 2;
    let last_mv = board.last_move();
    let dim = board.dim() as i32;
    let max_keep = beam.min(MAX_CANDIDATES - 1);

    let mut count = 0usize;

    for idx in 0..total {
        if board.stone_at_index(idx).is_some() {
            continue;
        }
        if board.ko_index() == Some(idx as u16) {
            continue;
        }

        let reg_owner = region_map.owner[idx];
        let reg_size = region_map.size[idx];
        let reg_libs = region_map.min_border_libs[idx];

        let Some(t) = analyze_move(board, idx, position_hashes, cap_buf) else {
            continue;
        };

        if t.fills_true_eye {
            continue;
        }
        if t.is_self_atari && !t.is_snapback_throw_in {
            continue;
        }
        if both_present
            && reg_owner == own_code
            && reg_libs >= 2
            && (reg_size as usize) <= total / 2
            && t.captures == 0
            && t.saved_atari_stones == 0
        {
            continue;
        }
        if both_present
            && reg_owner == enemy_code
            && reg_libs >= 3
            && reg_size <= 6
            && t.captures == 0
            && t.enemy_atari_stones == 0
        {
            continue;
        }

        let mut prior = positional_line_bonus(idx, board.size(), total_stones);
        if idx as u16 == tt_move {
            prior += 100_000;
        }
        if t.captures > 0 {
            prior += 3_600 + (t.captures as i32) * 950;
        }
        if t.saved_atari_stones > 0 {
            prior += 2_800 + (t.saved_atari_stones as i32) * 800;
        }
        if t.enemy_atari_stones > 0 && !t.is_self_atari {
            prior += 1_300 + (t.enemy_atari_stones as i32) * 380;
        }
        if t.is_snapback_throw_in {
            prior += 420;
        }
        if t.connects_groups {
            prior += 260;
        }
        if t.cuts_enemy {
            prior += 290;
        }
        if reg_owner == 0 && total_stones >= 6 {
            prior += 120;
        }
        if t.captures == 0 && t.saved_atari_stones == 0 {
            prior -= bad_shape_penalty(board, idx, side);
            if t.own_libs_after <= 2 && t.enemy_atari_stones == 0 {
                prior -= 220;
            }
        }
        if let Some(lm) = last_mv {
            let lr = (lm as i32) / dim;
            let lc = (lm as i32) % dim;
            let r = (idx as i32) / dim;
            let c = (idx as i32) % dim;
            let dist = (r - lr).abs() + (c - lc).abs();
            if dist <= 2 {
                prior += 185;
            } else if dist <= 3 {
                prior += 90;
            }
        }
        prior += (history[side.index()][idx] / 4).clamp(-400, 600);

        insert_candidate(
            out,
            &mut count,
            max_keep,
            Candidate {
                index: idx as u16,
                prior,
            },
        );
    }

    let min_pass_stones = (board.dim() as u16) * 2;
    if count == 0 || board.consecutive_passes() >= 1 || total_stones >= min_pass_stones {
        let pass_prior = if count == 0 {
            50_000
        } else if board.consecutive_passes() >= 1 {
            900
        } else {
            -150
        };
        out[count] = Candidate {
            index: PASS_MOVE_INDEX,
            prior: pass_prior,
        };
        count += 1;
    }

    count
}

fn insert_candidate(
    buf: &mut [Candidate; MAX_CANDIDATES],
    count: &mut usize,
    max_keep: usize,
    cand: Candidate,
) {
    if *count < max_keep {
        let mut pos = *count;
        while pos > 0 && buf[pos - 1].prior < cand.prior {
            buf[pos] = buf[pos - 1];
            pos -= 1;
        }
        buf[pos] = cand;
        *count += 1;
    } else if max_keep > 0 && cand.prior > buf[max_keep - 1].prior {
        let mut pos = max_keep - 1;
        while pos > 0 && buf[pos - 1].prior < cand.prior {
            buf[pos] = buf[pos - 1];
            pos -= 1;
        }
        buf[pos] = cand;
    }
}

pub(super) fn decode_action(board: &GoBoard, mv: u16) -> Action {
    if mv == PASS_MOVE_INDEX || mv == NO_MOVE {
        return Action::Pass;
    }
    match board.grid().geometry().coord_of(mv as usize) {
        Some(at) => Action::Place { at },
        None => Action::Pass,
    }
}

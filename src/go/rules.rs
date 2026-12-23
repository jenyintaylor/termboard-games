//! Tromp-Taylor area scoring, positional superko validation, and zero-alloc legal movegen.

use std::fmt::Write as _;

use crate::core::{Action, ActionList, Coord, InlineText, Piece, Side, MAX_GAME_ACTIONS};

use super::board::GoBoard;
use super::types::{CellBits, MoveReject, MoveUndo};
use super::zobrist::{MAX_BOARD_CELLS, ZOBRIST};

/// Default komi in half-points (`13` = `6.5` points awarded to White).
pub const DEFAULT_KOMI_HALVES: i32 = 13;

/// Exact Tromp-Taylor area score breakdown in integer stones, territory, and half-points.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct GoScore {
    /// Number of Black (`Side::First`) stones on the board.
    pub black_stones: u16,
    /// Number of White (`Side::Second`) stones on the board.
    pub white_stones: u16,
    /// Empty intersections strictly surrounded by Black stones.
    pub black_territory: u16,
    /// Empty intersections strictly surrounded by White stones.
    pub white_territory: u16,
    /// Neutral empty intersections touching both colors or neither color.
    pub dame: u16,
    /// Komi awarded to White expressed in exact half-points (`13` = `6.5`).
    pub komi_halves: i32,
}

impl GoScore {
    /// Returns Black's total area (`stones + surrounded territory`).
    #[inline]
    pub const fn black_area(self) -> u16 {
        self.black_stones + self.black_territory
    }

    /// Returns White's total area (`stones + surrounded territory`) before komi.
    #[inline]
    pub const fn white_area(self) -> u16 {
        self.white_stones + self.white_territory
    }

    /// Returns Black's final score in half-points.
    #[inline]
    pub const fn black_total_halves(self) -> i32 {
        (self.black_area() as i32) * 2
    }

    /// Returns White's final score including komi in half-points.
    #[inline]
    pub const fn white_total_halves(self) -> i32 {
        (self.white_area() as i32) * 2 + self.komi_halves
    }

    /// Returns signed margin in half-points from Black's perspective (`> 0` Black wins).
    #[inline]
    pub const fn margin_halves(self) -> i32 {
        self.black_total_halves() - self.white_total_halves()
    }

    /// Returns the winning side under Tromp-Taylor area scoring, or `None` on exact tie.
    #[inline]
    pub const fn winner(self) -> Option<Side> {
        let m = self.margin_halves();
        if m > 0 {
            Some(Side::First)
        } else if m < 0 {
            Some(Side::Second)
        } else {
            None
        }
    }

    /// Formats the result string in SGF notation (e.g. `"B+3.5"`, `"W+6.5"`, `"0"`).
    pub fn format_sgf_result(self) -> InlineText<16> {
        let mut out = InlineText::<16>::new();
        let m = self.margin_halves();
        if m == 0 {
            out.push_char('0');
            return out;
        }
        let prefix = if m > 0 { 'B' } else { 'W' };
        let abs_halves = m.unsigned_abs();
        let whole = abs_halves / 2;
        if abs_halves % 2 == 1 {
            let _ = write!(out, "{}+{}.5", prefix, whole);
        } else {
            let _ = write!(out, "{}+{}", prefix, whole);
        }
        out
    }
}

/// Computes exact Tromp-Taylor area scoring on `board` with zero heap allocation.
pub fn score_board(board: &GoBoard, komi_halves: i32) -> GoScore {
    let total = board.cell_count();
    let mut score = GoScore {
        komi_halves,
        ..GoScore::default()
    };
    let mut visited = CellBits::new();
    let mut stack = [0u16; MAX_BOARD_CELLS];
    let mut nb = [0usize; 4];

    for idx in 0..total {
        match board.stone_at_index(idx) {
            Some(s) if s.side() == Side::First => score.black_stones += 1,
            Some(_) => score.white_stones += 1,
            None => {
                if visited.get(idx) {
                    continue;
                }
                let mut sp = 0usize;
                let mut region_len = 0u16;
                let mut touches_black = false;
                let mut touches_white = false;

                visited.set(idx);
                stack[sp] = idx as u16;
                sp += 1;

                while sp > 0 {
                    sp -= 1;
                    let cur = stack[sp] as usize;
                    region_len += 1;
                    let n = board.neighbors_of(cur, &mut nb);
                    for &adj in &nb[..n] {
                        match board.stone_at_index(adj) {
                            Some(s) if s.side() == Side::First => touches_black = true,
                            Some(_) => touches_white = true,
                            None => {
                                if !visited.get(adj) {
                                    visited.set(adj);
                                    stack[sp] = adj as u16;
                                    sp += 1;
                                }
                            }
                        }
                    }
                }

                if touches_black && !touches_white {
                    score.black_territory += region_len;
                } else if touches_white && !touches_black {
                    score.white_territory += region_len;
                } else {
                    score.dame += region_len;
                }
            }
        }
    }

    score
}

/// Returns true if `hash` appears anywhere in the prior stone-hash history (positional superko).
#[inline]
pub fn contains_stone_hash(position_hashes: &[u64], hash: u64) -> bool {
    let mut i = position_hashes.len();
    while i > 0 {
        i -= 1;
        if position_hashes[i] == hash {
            return true;
        }
    }
    false
}

/// Applies a placement at `index` enforcing bounds, occupancy, suicide, and positional superko.
pub fn play_place_superko(
    board: &mut GoBoard,
    index: usize,
    position_hashes: &[u64],
    captured_out: &mut [u16; MAX_BOARD_CELLS],
) -> Result<MoveUndo, MoveReject> {
    let undo = board.play_place_index(index, captured_out)?;
    if contains_stone_hash(position_hashes, board.stone_hash()) {
        board.unmake_move(undo, captured_out);
        return Err(MoveReject::Superko);
    }
    Ok(undo)
}

/// Returns true if placing at `coord` is strictly legal under capture, suicide, and superko rules.
pub fn is_legal_place(board: &GoBoard, coord: Coord, position_hashes: &[u64]) -> bool {
    let Some(index) = board.grid().geometry().index_of(coord) else {
        return false;
    };
    is_legal_place_index(board, index, position_hashes)
}

/// Returns true if placing at linear `index` is strictly legal with zero heap allocations.
pub fn is_legal_place_index(board: &GoBoard, index: usize, position_hashes: &[u64]) -> bool {
    if index >= board.cell_count() || board.stone_at_index(index).is_some() {
        return false;
    }
    let mover = board.side_to_move();
    if board.has_empty_neighbor(index) && !board.has_enemy_neighbor(index, mover) {
        let next_hash = board.stone_hash() ^ ZOBRIST.stones[mover.index()][index];
        return !contains_stone_hash(position_hashes, next_hash);
    }
    let mut scratch = *board;
    let mut cap_buf = [0u16; MAX_BOARD_CELLS];
    match scratch.play_place_index(index, &mut cap_buf) {
        Ok(_) => !contains_stone_hash(position_hashes, scratch.stone_hash()),
        Err(_) => false,
    }
}

/// Writes all strictly legal Go actions (`Place` + `Pass`) into `out` with zero heap allocations.
pub fn generate_legal_actions(
    board: &GoBoard,
    position_hashes: &[u64],
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    out.clear();
    let total = board.cell_count();
    let geom = board.grid().geometry();
    let mover = board.side_to_move();
    let base_hash = board.stone_hash();
    let mut scratch = *board;
    let mut cap_buf = [0u16; MAX_BOARD_CELLS];

    for (idx, &stone_key) in ZOBRIST.stones[mover.index()].iter().enumerate().take(total) {
        if board.stone_at_index(idx).is_some() {
            continue;
        }
        let legal = if board.has_empty_neighbor(idx) && !board.has_enemy_neighbor(idx, mover) {
            let next_hash = base_hash ^ stone_key;
            !contains_stone_hash(position_hashes, next_hash)
        } else {
            match scratch.play_place_index(idx, &mut cap_buf) {
                Ok(undo) => {
                    let ok = !contains_stone_hash(position_hashes, scratch.stone_hash());
                    scratch.unmake_move(undo, &cap_buf);
                    ok
                }
                Err(_) => false,
            }
        };
        if legal {
            if let Some(coord) = geom.coord_of(idx) {
                let _ = out.push(Action::Place { at: coord });
            }
        }
    }
    let _ = out.push(Action::Pass);
}

//! Connected empty-region classification, true-eye detection, and Go shape heuristics.

use crate::core::{Piece, Side};

use super::board::GoBoard;
use super::types::{CellBits, GoSize};
use super::zobrist::MAX_BOARD_CELLS;

/// Stack-allocated per-intersection empty-region classification for eval and pass discipline.
pub struct RegionMap {
    /// Owner code per intersection (`0` = occupied/neutral, `1` = Black-only, `2` = White-only).
    pub owner: [u8; MAX_BOARD_CELLS],
    /// Size of the connected empty region containing each empty intersection.
    pub size: [u16; MAX_BOARD_CELLS],
    /// Minimum liberty count (capped at 4) among stones bordering this empty region.
    pub min_border_libs: [u8; MAX_BOARD_CELLS],
    /// Count of Black stones on the board.
    pub black_stones: u16,
    /// Count of White stones on the board.
    pub white_stones: u16,
}

impl Default for RegionMap {
    fn default() -> Self {
        Self::new()
    }
}

impl RegionMap {
    /// Creates a zeroed stack-allocated region map.
    pub const fn new() -> Self {
        Self {
            owner: [0; MAX_BOARD_CELLS],
            size: [0; MAX_BOARD_CELLS],
            min_border_libs: [0; MAX_BOARD_CELLS],
            black_stones: 0,
            white_stones: 0,
        }
    }

    /// Recomputes all connected empty regions and stone totals for `board` with zero allocation.
    pub fn compute(&mut self, board: &GoBoard) {
        let total = board.cell_count();
        self.black_stones = 0;
        self.white_stones = 0;
        for i in 0..total {
            self.owner[i] = 0;
            self.size[i] = 0;
            self.min_border_libs[i] = 4;
        }

        let mut visited = CellBits::new();
        let mut stack = [0u16; MAX_BOARD_CELLS];
        let mut region = [0u16; MAX_BOARD_CELLS];
        let mut nb = [0usize; 4];

        for idx in 0..total {
            match board.stone_at_index(idx) {
                Some(s) if s.side() == Side::First => self.black_stones += 1,
                Some(_) => self.white_stones += 1,
                None => {
                    if visited.get(idx) {
                        continue;
                    }
                    let mut sp = 0usize;
                    let mut rlen = 0usize;
                    let mut touches_black = false;
                    let mut touches_white = false;
                    let mut min_libs = 4u8;

                    visited.set(idx);
                    stack[sp] = idx as u16;
                    sp += 1;

                    while sp > 0 {
                        sp -= 1;
                        let cur = stack[sp] as usize;
                        region[rlen] = cur as u16;
                        rlen += 1;

                        let n = board.neighbors_of(cur, &mut nb);
                        for &adj in &nb[..n] {
                            match board.stone_at_index(adj) {
                                Some(s) => {
                                    if s.side() == Side::First {
                                        touches_black = true;
                                    } else {
                                        touches_white = true;
                                    }
                                    if min_libs > 1 {
                                        let libs = board.group_info_capped(adj, 4).liberties as u8;
                                        if libs < min_libs {
                                            min_libs = libs;
                                        }
                                    }
                                }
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

                    let owner = if touches_black && !touches_white {
                        1u8
                    } else if touches_white && !touches_black {
                        2u8
                    } else {
                        0u8
                    };
                    let rsize = rlen as u16;
                    for &cell in &region[..rlen] {
                        let ci = cell as usize;
                        self.owner[ci] = owner;
                        self.size[ci] = rsize;
                        self.min_border_libs[ci] = min_libs;
                    }
                }
            }
        }
    }
}

/// Returns true if `index` is a pure single-point true eye for `side` that should not be filled.
pub fn is_true_eye(board: &GoBoard, index: usize, side: Side) -> bool {
    if board.stone_at_index(index).is_some() {
        return false;
    }
    let mut nb = [0usize; 4];
    let n = board.neighbors_of(index, &mut nb);
    for &adj in &nb[..n] {
        match board.stone_at_index(adj) {
            Some(s) if s.side() == side => {
                if board.group_info_capped(adj, 2).liberties < 2 {
                    return false;
                }
            }
            _ => return false,
        }
    }

    let enemy = side.opponent();
    let mut diag = [0usize; 4];
    let dn = board.diagonals_of(index, &mut diag);
    let mut enemy_diags = 0usize;
    for &d in &diag[..dn] {
        if board.stone_at_index(d).is_some_and(|s| s.side() == enemy) {
            enemy_diags += 1;
        }
    }
    if dn < 4 {
        enemy_diags == 0
    } else {
        enemy_diags <= 1
    }
}

/// Computes positional opening and line-height prior for an intersection on `size`.
pub fn positional_line_bonus(index: usize, size: GoSize, total_stones: u16) -> i32 {
    let dim = size.dim() as usize;
    let row = index / dim;
    let col = index % dim;
    let dr = row.min(dim - 1 - row);
    let dc = col.min(dim - 1 - col);
    let edge_dist = dr.min(dc);
    let early = total_stones < (size.dim() as u16) * 2;

    let mut bonus = match edge_dist {
        0 => {
            if early {
                -220
            } else {
                -45
            }
        }
        1 => {
            if early {
                -40
            } else {
                10
            }
        }
        2 => 110,
        3 => 125,
        _ => 75,
    };

    if early {
        for &(sr, sc) in size.star_points() {
            if sr as usize == row && sc as usize == col {
                bonus += 95;
                break;
            }
        }
    }
    bonus
}

/// Penalizes inefficient solid 2x2 clumps and unforced empty triangles for `side` at `index`.
pub fn bad_shape_penalty(board: &GoBoard, index: usize, side: Side) -> i32 {
    let dim = board.dim() as i32;
    let r = (index as i32) / dim;
    let c = (index as i32) % dim;
    let enemy = side.opponent();
    let mut penalty = 0i32;

    for (dr, dc) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
        let nr = r + dr;
        let nc = c + dc;
        if nr < 0 || nr >= dim || nc < 0 || nc >= dim {
            continue;
        }
        let a = board.stone_at_index((nr * dim + c) as usize);
        let b = board.stone_at_index((r * dim + nc) as usize);
        let d = board.stone_at_index((nr * dim + nc) as usize);
        let own_a = a.is_some_and(|s| s.side() == side);
        let own_b = b.is_some_and(|s| s.side() == side);
        let own_d = d.is_some_and(|s| s.side() == side);
        let any_enemy = a.is_some_and(|s| s.side() == enemy)
            || b.is_some_and(|s| s.side() == enemy)
            || d.is_some_and(|s| s.side() == enemy);

        if own_a && own_b && own_d {
            penalty += 220;
        } else if !any_enemy && ((own_a && own_b) || (own_a && own_d) || (own_b && own_d)) {
            penalty += 75;
        }
    }
    penalty
}

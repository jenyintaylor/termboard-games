//! Connected-group liberty counting and dead-group capture resolution for `GoBoard`.

use crate::core::{Piece, Side};

use super::board::GoBoard;
use super::types::{CellBits, GroupInfo};
use super::zobrist::MAX_BOARD_CELLS;

impl GoBoard {
    /// Returns true if the connected stone group at `start` has at least one empty liberty.
    pub fn group_has_liberty(&self, start: usize) -> bool {
        let Some(root_stone) = self.stone_at_index(start) else {
            return true;
        };
        let color = root_stone.side();
        let mut visited = CellBits::new();
        let mut stack = [0u16; MAX_BOARD_CELLS];
        let mut sp = 0usize;
        visited.set(start);
        stack[sp] = start as u16;
        sp += 1;

        let mut nb = [0usize; 4];
        while sp > 0 {
            sp -= 1;
            let cur = stack[sp] as usize;
            let n = self.neighbors_of(cur, &mut nb);
            for &adj in &nb[..n] {
                match self.stone_at_index(adj) {
                    None => return true,
                    Some(s) if s.side() == color && !visited.get(adj) => {
                        visited.set(adj);
                        stack[sp] = adj as u16;
                        sp += 1;
                    }
                    Some(_) => {}
                }
            }
        }
        false
    }

    /// Computes stone count and exact liberty count for the group at `start` (zero allocation).
    pub fn group_info(&self, start: usize) -> GroupInfo {
        self.group_info_capped(start, MAX_BOARD_CELLS as u16)
    }

    /// Computes group stone count and distinct liberties up to `lib_cap` (zero allocation).
    pub fn group_info_capped(&self, start: usize, lib_cap: u16) -> GroupInfo {
        let Some(root_stone) = self.stone_at_index(start) else {
            return GroupInfo::default();
        };
        let color = root_stone.side();
        let mut visited = CellBits::new();
        let mut libs_seen = CellBits::new();
        let mut stack = [0u16; MAX_BOARD_CELLS];
        let mut sp = 0usize;
        visited.set(start);
        stack[sp] = start as u16;
        sp += 1;

        let mut info = GroupInfo::default();
        let mut nb = [0usize; 4];
        while sp > 0 {
            sp -= 1;
            let cur = stack[sp] as usize;
            info.stones += 1;
            let n = self.neighbors_of(cur, &mut nb);
            for &adj in &nb[..n] {
                match self.stone_at_index(adj) {
                    None => {
                        if !libs_seen.get(adj) {
                            libs_seen.set(adj);
                            if info.liberties == 0 {
                                info.first_liberty = adj as u16;
                            }
                            info.liberties += 1;
                            if info.liberties >= lib_cap {
                                return info;
                            }
                        }
                    }
                    Some(s) if s.side() == color && !visited.get(adj) => {
                        visited.set(adj);
                        stack[sp] = adj as u16;
                        sp += 1;
                    }
                    Some(_) => {}
                }
            }
        }
        info
    }

    pub(super) fn capture_if_dead(
        &mut self,
        start: usize,
        color: Side,
        captured_out: &mut [u16; MAX_BOARD_CELLS],
        out_offset: usize,
    ) -> usize {
        let mut visited = CellBits::new();
        let mut stack = [0u16; MAX_BOARD_CELLS];
        let mut group = [0u16; MAX_BOARD_CELLS];
        let mut sp = 0usize;
        let mut group_len = 0usize;

        visited.set(start);
        stack[sp] = start as u16;
        sp += 1;

        let mut nb = [0usize; 4];
        while sp > 0 {
            sp -= 1;
            let cur = stack[sp] as usize;
            group[group_len] = cur as u16;
            group_len += 1;

            let n = self.neighbors_of(cur, &mut nb);
            for &adj in &nb[..n] {
                match self.stone_at_index(adj) {
                    None => return 0,
                    Some(s) if s.side() == color && !visited.get(adj) => {
                        visited.set(adj);
                        stack[sp] = adj as u16;
                        sp += 1;
                    }
                    Some(_) => {}
                }
            }
        }

        for i in 0..group_len {
            let idx = group[i] as usize;
            self.remove_stone_raw(idx, color);
            captured_out[out_offset + i] = idx as u16;
        }
        group_len
    }
}

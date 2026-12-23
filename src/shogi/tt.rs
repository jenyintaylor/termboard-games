//! Bounded fixed power-of-2 transposition table and compact move packing for `ShogiSearchEngine`.

use crate::core::Action;

use super::piece::{HandPieceKind, ShogiPieceKind};

/// Minimum allowed Shogi transposition table allocation in MiB.
pub const MIN_SHOGI_TT_MIB: usize = 1;

/// Maximum allowed Shogi transposition table allocation in MiB.
pub const MAX_SHOGI_TT_MIB: usize = 16;

/// Default Shogi transposition table allocation in MiB.
pub const DEFAULT_SHOGI_TT_MIB: usize = 4;

/// Sentinel indicating no stored best move in a TT entry or killer slot.
pub const NO_PACKED_MOVE: u16 = 0xFFFF;

/// Immediate forced checkmate score sentinel.
pub const MATE_SCORE: i32 = 29_000;

/// Threshold above which a score represents a forced mate distance.
pub const MATE_THRESHOLD: i32 = 28_000;

pub(super) const TT_EMPTY: u8 = 0;
pub(super) const TT_EXACT: u8 = 1;
pub(super) const TT_LOWER: u8 = 2;
pub(super) const TT_UPPER: u8 = 3;

const DROP_BASE: u16 = 16_384;

/// Packs a Shogi board move or drop into a compact `u16` for TT and killer storage.
#[inline]
pub fn pack_action(action: Action) -> u16 {
    match action {
        Action::Move {
            from,
            to,
            promotion,
        } => {
            let f = (from.row as u16) * 9 + (from.col as u16);
            let t = (to.row as u16) * 9 + (to.col as u16);
            let promo = u16::from(
                promotion
                    .and_then(ShogiPieceKind::from_id)
                    .is_some_and(ShogiPieceKind::is_promoted),
            );
            f + t * 81 + promo * 6561
        }
        Action::Drop { piece_kind, to } => {
            if let Some(hk) = HandPieceKind::from_kind_id(piece_kind) {
                let t = (to.row as u16) * 9 + (to.col as u16);
                DROP_BASE + (hk.index() as u16) * 81 + t
            } else {
                NO_PACKED_MOVE
            }
        }
        Action::Place { .. } | Action::Pass | Action::Resign => NO_PACKED_MOVE,
    }
}

/// Converts a ply-relative search score into a ply-independent TT score.
#[inline]
pub const fn score_to_tt(score: i32, ply: usize) -> i16 {
    let adjusted = if score > MATE_THRESHOLD {
        score + ply as i32
    } else if score < -MATE_THRESHOLD {
        score - ply as i32
    } else {
        score
    };
    adjusted as i16
}

/// Restores a ply-independent TT score back to a ply-relative search score.
#[inline]
pub const fn score_from_tt(score: i16, ply: usize) -> i32 {
    let s = score as i32;
    if s > MATE_THRESHOLD {
        s - ply as i32
    } else if s < -MATE_THRESHOLD {
        s + ply as i32
    } else {
        s
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub(super) struct ShogiTtEntry {
    pub(super) key: u64,
    pub(super) score: i16,
    pub(super) best_move: u16,
    pub(super) depth: u8,
    pub(super) flag: u8,
    pub(super) generation: u8,
    pub(super) pad: u8,
}

/// Fixed-capacity power-of-2 transposition table for `ShogiSearchEngine`.
pub struct ShogiTranspositionTable {
    entries: Vec<ShogiTtEntry>,
    mask: usize,
    generation: u8,
}

impl ShogiTranspositionTable {
    /// Allocates one fixed power-of-2 table strictly clamped to `1..=16` MiB.
    pub fn new_mib(tt_mib: usize) -> Self {
        let clamped = tt_mib.clamp(MIN_SHOGI_TT_MIB, MAX_SHOGI_TT_MIB);
        let bytes = clamped * 1024 * 1024;
        let entry_size = std::mem::size_of::<ShogiTtEntry>();
        let raw_entries = (bytes / entry_size).max(1024);
        let cap = (raw_entries + 1).next_power_of_two() >> 1;
        let cap = cap.max(1024);
        Self {
            entries: vec![ShogiTtEntry::default(); cap],
            mask: cap - 1,
            generation: 0,
        }
    }

    /// Returns the fixed heap byte footprint of the table.
    #[inline]
    pub fn byte_size(&self) -> usize {
        self.entries.len() * std::mem::size_of::<ShogiTtEntry>()
    }

    /// Returns the power-of-2 entry capacity.
    #[inline]
    pub fn capacity_entries(&self) -> usize {
        self.entries.len()
    }

    /// Advances the table aging generation without reallocating.
    #[inline]
    pub fn next_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// Clears all stored entries without reallocating.
    pub fn clear(&mut self) {
        for e in &mut self.entries {
            *e = ShogiTtEntry::default();
        }
        self.generation = 0;
    }

    #[inline]
    pub(super) fn probe(&self, key: u64) -> Option<ShogiTtEntry> {
        let entry = self.entries[(key as usize) & self.mask];
        if entry.flag != TT_EMPTY && entry.key == key {
            Some(entry)
        } else {
            None
        }
    }

    #[inline]
    pub(super) fn store(
        &mut self,
        key: u64,
        depth: u8,
        score: i32,
        ply: usize,
        flag: u8,
        best_move: u16,
    ) {
        let slot = &mut self.entries[(key as usize) & self.mask];
        let replace = slot.flag == TT_EMPTY
            || slot.key == key
            || slot.generation != self.generation
            || depth >= slot.depth;
        if replace {
            let kept_move = if best_move != NO_PACKED_MOVE {
                best_move
            } else if slot.key == key {
                slot.best_move
            } else {
                NO_PACKED_MOVE
            };
            *slot = ShogiTtEntry {
                key,
                score: score_to_tt(score, ply),
                best_move: kept_move,
                depth,
                flag,
                generation: self.generation,
                pad: 0,
            };
        }
    }
}

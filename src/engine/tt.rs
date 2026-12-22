//! Strictly bounded power-of-two Zobrist transposition table with 16-byte entries.

use crate::chess::ChessPieceKind;
use crate::core::{Action, Coord};

/// Minimum allowed transposition table memory cap in MiB.
pub const MIN_TT_MIB: usize = 1;
/// Default transposition table memory cap in MiB.
pub const DEFAULT_TT_MIB: usize = 16;
/// Maximum allowed transposition table memory cap in MiB.
pub const MAX_TT_MIB: usize = 64;

const MATE_BOUNDARY: i32 = 28_000;

/// Score bound classification stored in each transposition table slot.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum BoundKind {
    /// Unused slot.
    Empty = 0,
    /// Exact principal-variation score.
    Exact = 1,
    /// Beta cutoff lower bound (`score >= beta`).
    Lower = 2,
    /// Alpha fail-low upper bound (`score <= alpha`).
    Upper = 3,
}

impl BoundKind {
    #[inline]
    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Exact,
            2 => Self::Lower,
            3 => Self::Upper,
            _ => Self::Empty,
        }
    }
}

/// Compact 16-byte transposition entry aligned for cache-line efficiency.
#[derive(Copy, Clone, Default, Debug)]
#[repr(C)]
struct TtEntry {
    key: u64,
    best_move: u16,
    score: i16,
    depth: u8,
    bound: u8,
    age: u8,
    reserved: u8,
}

/// Probed result returned from a matching transposition table entry.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TtProbe {
    /// Cached best move for move ordering, if present.
    pub best_move: Option<Action>,
    /// Ply-adjusted cached score in centipawns.
    pub score: i32,
    /// Remaining search depth when stored.
    pub depth: u8,
    /// Exact, lower, or upper bound flag.
    pub bound: BoundKind,
}

#[inline]
fn pack_action(action: Option<Action>) -> u16 {
    let Some(Action::Move {
        from,
        to,
        promotion,
    }) = action
    else {
        return 0;
    };
    let from_idx = ((from.row as u16) * 8 + (from.col as u16)) & 0x3f;
    let to_idx = ((to.row as u16) * 8 + (to.col as u16)) & 0x3f;
    let promo_bits: u16 = match promotion.and_then(ChessPieceKind::from_id) {
        Some(ChessPieceKind::Knight) => 1,
        Some(ChessPieceKind::Bishop) => 2,
        Some(ChessPieceKind::Rook) => 3,
        Some(ChessPieceKind::Queen) => 4,
        _ => 0,
    };
    0x8000 | (promo_bits << 12) | (to_idx << 6) | from_idx
}

#[inline]
fn unpack_action(packed: u16) -> Option<Action> {
    if (packed & 0x8000) == 0 {
        return None;
    }
    let from_idx = (packed & 0x3f) as u8;
    let to_idx = ((packed >> 6) & 0x3f) as u8;
    let promo_bits = (packed >> 12) & 0x07;
    let promotion = match promo_bits {
        1 => Some(ChessPieceKind::Knight as u8),
        2 => Some(ChessPieceKind::Bishop as u8),
        3 => Some(ChessPieceKind::Rook as u8),
        4 => Some(ChessPieceKind::Queen as u8),
        _ => None,
    };
    Some(Action::Move {
        from: Coord::new(from_idx / 8, from_idx % 8),
        to: Coord::new(to_idx / 8, to_idx % 8),
        promotion,
    })
}

#[inline]
fn score_to_tt(score: i32, ply: usize) -> i16 {
    let adjusted = if score >= MATE_BOUNDARY {
        score + ply as i32
    } else if score <= -MATE_BOUNDARY {
        score - ply as i32
    } else {
        score
    };
    adjusted.clamp(i16::MIN as i32 + 1, i16::MAX as i32) as i16
}

#[inline]
fn score_from_tt(score: i16, ply: usize) -> i32 {
    let s = score as i32;
    if s >= MATE_BOUNDARY {
        s - ply as i32
    } else if s <= -MATE_BOUNDARY {
        s + ply as i32
    } else {
        s
    }
}

/// Fixed-capacity Zobrist transposition table that allocates once and never resizes.
pub struct TranspositionTable {
    entries: Vec<TtEntry>,
    mask: usize,
    generation: u8,
}

impl TranspositionTable {
    /// Allocates a power-of-two table strictly within `[MIN_TT_MIB, MAX_TT_MIB]`.
    pub fn new_mib(mib: usize) -> Self {
        let clamped_mib = mib.clamp(MIN_TT_MIB, MAX_TT_MIB);
        let max_bytes = clamped_mib * 1024 * 1024;
        let entry_size = std::mem::size_of::<TtEntry>();
        let raw_count = (max_bytes / entry_size).max(1024);
        let count =
            raw_count.next_power_of_two() >> if raw_count.is_power_of_two() { 0 } else { 1 };
        let count = count.max(1024);
        Self {
            entries: vec![TtEntry::default(); count],
            mask: count - 1,
            generation: 1,
        }
    }

    /// Returns the exact heap memory occupied by the table entries in bytes.
    #[inline]
    pub fn byte_size(&self) -> usize {
        self.entries.len() * std::mem::size_of::<TtEntry>()
    }

    /// Returns the fixed number of entry slots.
    #[inline]
    pub fn capacity_entries(&self) -> usize {
        self.entries.len()
    }

    /// Advances the table age for a new search without zeroing memory.
    #[inline]
    pub fn next_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.generation = 1;
        }
    }

    /// Clears every entry in place without freeing or reallocating the backing buffer.
    pub fn clear(&mut self) {
        self.entries.fill(TtEntry::default());
        self.generation = 1;
    }

    /// Probes the table for `hash` and adjusts mate scores to `ply`.
    #[inline]
    pub fn probe(&self, hash: u64, ply: usize) -> Option<TtProbe> {
        let slot = self.entries[(hash as usize) & self.mask];
        if slot.key == hash && slot.bound != BoundKind::Empty as u8 {
            Some(TtProbe {
                best_move: unpack_action(slot.best_move),
                score: score_from_tt(slot.score, ply),
                depth: slot.depth,
                bound: BoundKind::from_u8(slot.bound),
            })
        } else {
            None
        }
    }

    /// Stores a position evaluation using depth-and-age preferred replacement.
    #[inline]
    pub fn store(
        &mut self,
        hash: u64,
        best_move: Option<Action>,
        score: i32,
        depth: u8,
        bound: BoundKind,
        ply: usize,
    ) {
        let idx = (hash as usize) & self.mask;
        let existing = self.entries[idx];
        let replace = existing.bound == BoundKind::Empty as u8
            || existing.key != hash
            || existing.age != self.generation
            || depth >= existing.depth
            || bound == BoundKind::Exact;
        if replace {
            let packed_move = if best_move.is_some() {
                pack_action(best_move)
            } else if existing.key == hash {
                existing.best_move
            } else {
                0
            };
            self.entries[idx] = TtEntry {
                key: hash,
                best_move: packed_move,
                score: score_to_tt(score, ply),
                depth,
                bound: bound as u8,
                age: self.generation,
                reserved: 0,
            };
        }
    }
}

const REP_STACK_CAP: usize = 512;

/// Fixed-capacity stack of irreversible-window Zobrist hashes for repetition detection.
pub struct RepetitionStack {
    hashes: [u64; REP_STACK_CAP],
    len: usize,
}

impl RepetitionStack {
    /// Creates an empty fixed-capacity repetition stack.
    pub const fn new() -> Self {
        Self {
            hashes: [0u64; REP_STACK_CAP],
            len: 0,
        }
    }

    /// Loads the irreversible history slice and ensures `root_hash` sits at the top.
    pub fn load(&mut self, root_hash: u64, history_hashes: &[u64], halfmove: u16, max_ply: usize) {
        let keep = (halfmove as usize + 1)
            .min(history_hashes.len())
            .min(REP_STACK_CAP.saturating_sub(max_ply + 1));
        let start = history_hashes.len().saturating_sub(keep);
        let slice = &history_hashes[start..];
        self.len = slice.len();
        self.hashes[..self.len].copy_from_slice(slice);
        if self.len == 0 || self.hashes[self.len - 1] != root_hash {
            self.hashes[self.len] = root_hash;
            self.len += 1;
        }
    }

    /// Returns true if `hash` already occurred in the current irreversible window.
    #[inline]
    pub fn contains(&self, hash: u64) -> bool {
        self.hashes[..self.len].contains(&hash)
    }

    /// Pushes a position hash onto the stack, returning true when pushed.
    #[inline]
    pub fn push(&mut self, hash: u64) -> bool {
        if self.len < REP_STACK_CAP {
            self.hashes[self.len] = hash;
            self.len += 1;
            true
        } else {
            false
        }
    }

    /// Pops the top hash if `pushed` was true.
    #[inline]
    pub fn pop_if(&mut self, pushed: bool) {
        if pushed && self.len > 0 {
            self.len -= 1;
        }
    }
}

impl Default for RepetitionStack {
    fn default() -> Self {
        Self::new()
    }
}

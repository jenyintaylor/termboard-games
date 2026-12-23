//! Fixed-capacity bounded transposition table for `GoSearchEngine`.

/// Minimum allowed Go transposition table allocation in MiB.
pub const MIN_GO_TT_MIB: usize = 1;

/// Maximum allowed Go transposition table allocation in MiB.
pub const MAX_GO_TT_MIB: usize = 16;

/// Default Go transposition table allocation in MiB.
pub const DEFAULT_GO_TT_MIB: usize = 2;

pub(super) const TT_EMPTY: u8 = 0;
pub(super) const TT_EXACT: u8 = 1;
pub(super) const TT_LOWER: u8 = 2;
pub(super) const TT_UPPER: u8 = 3;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub(super) struct GoTtEntry {
    pub(super) key: u64,
    pub(super) score: i32,
    pub(super) best_move: u16,
    pub(super) depth: u8,
    pub(super) flag: u8,
}

/// Fixed-capacity power-of-2 transposition table for `GoSearchEngine`.
pub struct GoTranspositionTable {
    entries: Vec<GoTtEntry>,
    mask: usize,
}

impl GoTranspositionTable {
    /// Allocates a bounded transposition table sized strictly to `tt_mib` clamped to `1..=16` MiB.
    pub fn new_mib(tt_mib: usize) -> Self {
        let clamped = tt_mib.clamp(MIN_GO_TT_MIB, MAX_GO_TT_MIB);
        let bytes = clamped * 1024 * 1024;
        let entry_size = std::mem::size_of::<GoTtEntry>();
        let raw_entries = (bytes / entry_size).max(1024);
        let cap = (raw_entries + 1).next_power_of_two() >> 1;
        let cap = cap.max(1024);
        Self {
            entries: vec![GoTtEntry::default(); cap],
            mask: cap - 1,
        }
    }

    /// Returns the fixed heap byte footprint of the table.
    #[inline]
    pub fn byte_size(&self) -> usize {
        self.entries.len() * std::mem::size_of::<GoTtEntry>()
    }

    /// Returns the power-of-2 entry capacity.
    #[inline]
    pub fn capacity_entries(&self) -> usize {
        self.entries.len()
    }

    /// Clears all stored entries without reallocating.
    pub fn clear(&mut self) {
        for e in &mut self.entries {
            *e = GoTtEntry::default();
        }
    }

    #[inline]
    pub(super) fn probe(&self, key: u64) -> Option<GoTtEntry> {
        let entry = self.entries[(key as usize) & self.mask];
        if entry.flag != TT_EMPTY && entry.key == key {
            Some(entry)
        } else {
            None
        }
    }

    #[inline]
    pub(super) fn store(&mut self, key: u64, depth: u8, score: i32, flag: u8, best_move: u16) {
        let slot = &mut self.entries[(key as usize) & self.mask];
        if slot.flag == TT_EMPTY || slot.key == key || depth >= slot.depth {
            *slot = GoTtEntry {
                key,
                score,
                best_move,
                depth,
                flag,
            };
        }
    }
}

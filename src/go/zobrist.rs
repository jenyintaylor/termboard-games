//! Compile-time deterministic Zobrist hashing tables for Go positions.

/// Maximum number of intersections supported by `GoBoard` (`19 * 19`).
pub const MAX_BOARD_CELLS: usize = 361;

/// Precomputed 64-bit Zobrist hash keys stored in static read-only memory.
pub struct GoZobristKeys {
    /// Random keys indexed by `[side_index][cell_index]`.
    pub stones: [[u64; MAX_BOARD_CELLS]; 2],
    /// Random salt per board dimension (`0` = 9x9, `1` = 13x13, `2` = 19x19).
    pub size_salt: [u64; 3],
    /// Random key XORed into full position hash when White (`Side::Second`) is to move.
    pub side_to_move: u64,
    /// Random keys indexed by clamped consecutive pass count (`0..=2`).
    pub pass_count: [u64; 3],
}

const fn splitmix64_next(state: u64) -> (u64, u64) {
    let next = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (next, z ^ (z >> 31))
}

impl GoZobristKeys {
    /// Generates deterministic Go Zobrist keys at compile time with zero runtime allocation.
    pub const fn generate() -> Self {
        let mut seed = 0x5445_524d_474f_5f31u64;
        let mut stones = [[0u64; MAX_BOARD_CELLS]; 2];
        let mut side = 0;
        while side < 2 {
            let mut idx = 0;
            while idx < MAX_BOARD_CELLS {
                let (next, val) = splitmix64_next(seed);
                seed = next;
                stones[side][idx] = val;
                idx += 1;
            }
            side += 1;
        }
        let mut size_salt = [0u64; 3];
        let mut s = 0;
        while s < 3 {
            let (next, val) = splitmix64_next(seed);
            seed = next;
            size_salt[s] = val;
            s += 1;
        }
        let (next, side_to_move) = splitmix64_next(seed);
        seed = next;
        let mut pass_count = [0u64; 3];
        let mut p = 0;
        while p < 3 {
            let (next, val) = splitmix64_next(seed);
            seed = next;
            pass_count[p] = val;
            p += 1;
        }
        Self {
            stones,
            size_salt,
            side_to_move,
            pass_count,
        }
    }
}

/// Global constant Go Zobrist key table.
pub const ZOBRIST: GoZobristKeys = GoZobristKeys::generate();

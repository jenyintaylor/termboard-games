//! Compile-time deterministic Zobrist hashing tables for Chess positions.

/// Precomputed 64-bit Zobrist hash keys stored in static read-only memory.
pub struct ZobristKeys {
    /// Random keys indexed by `[side][piece_kind][square_index]`.
    pub pieces: [[[u64; 64]; 6]; 2],
    /// Random keys indexed by 4-bit castling rights mask (`0..16`).
    pub castling: [u64; 16],
    /// Random keys indexed by en passant file (`0..8`).
    pub ep_file: [u64; 8],
    /// Random key XORed when `Side::Second` (Black) is to move.
    pub side_to_move: u64,
}

const fn splitmix64_next(state: u64) -> (u64, u64) {
    let next = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (next, z ^ (z >> 31))
}

impl ZobristKeys {
    /// Generates deterministic Zobrist keys at compile time with zero runtime allocation.
    pub const fn generate() -> Self {
        let mut seed = 0x5445_524d_4348_4553u64;
        let mut pieces = [[[0u64; 64]; 6]; 2];
        let mut side = 0;
        while side < 2 {
            let mut kind = 0;
            while kind < 6 {
                let mut sq = 0;
                while sq < 64 {
                    let (next, val) = splitmix64_next(seed);
                    seed = next;
                    pieces[side][kind][sq] = val;
                    sq += 1;
                }
                kind += 1;
            }
            side += 1;
        }
        let mut castling = [0u64; 16];
        let mut c = 0;
        while c < 16 {
            let (next, val) = splitmix64_next(seed);
            seed = next;
            castling[c] = val;
            c += 1;
        }
        let mut ep_file = [0u64; 8];
        let mut f = 0;
        while f < 8 {
            let (next, val) = splitmix64_next(seed);
            seed = next;
            ep_file[f] = val;
            f += 1;
        }
        let (_, side_to_move) = splitmix64_next(seed);
        Self {
            pieces,
            castling,
            ep_file,
            side_to_move,
        }
    }
}

/// Global constant Zobrist key table.
pub const ZOBRIST: ZobristKeys = ZobristKeys::generate();

//! Compile-time deterministic Zobrist hashing keys for Shogi board, hands, and side to move.

use super::piece::{HAND_KIND_COUNT, SHOGI_KIND_COUNT};

/// Total squares on a standard 9x9 Shogi board.
pub const SHOGI_SQUARES: usize = 81;

/// Maximum tracked count per hand piece slot (`0..=18`, covering up to 18 pawns).
pub const MAX_HAND_COUNT: usize = 18;

/// Precomputed Zobrist keys covering pieces, hand counts, and turn state.
pub struct ShogiZobristKeys {
    /// Hash keys indexed by `[side][kind_id][square_index]`.
    pub piece: [[[u64; SHOGI_SQUARES]; SHOGI_KIND_COUNT]; 2],
    /// Hash keys indexed by `[side][hand_kind_index][count]` (index `0` is always `0`).
    pub hand: [[[u64; MAX_HAND_COUNT + 1]; HAND_KIND_COUNT]; 2],
    /// Key XORed when `Side::Second` (Gote) is to move.
    pub side_to_move: u64,
}

const fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

const fn build_keys() -> ShogiZobristKeys {
    let mut state = 0x5448_4f47_495f_5a4f;
    let mut piece = [[[0u64; SHOGI_SQUARES]; SHOGI_KIND_COUNT]; 2];
    let mut side = 0;
    while side < 2 {
        let mut kind = 0;
        while kind < SHOGI_KIND_COUNT {
            let mut sq = 0;
            while sq < SHOGI_SQUARES {
                piece[side][kind][sq] = splitmix64(&mut state);
                sq += 1;
            }
            kind += 1;
        }
        side += 1;
    }

    let mut hand = [[[0u64; MAX_HAND_COUNT + 1]; HAND_KIND_COUNT]; 2];
    let mut side = 0;
    while side < 2 {
        let mut hkind = 0;
        while hkind < HAND_KIND_COUNT {
            let mut count = 1;
            while count <= MAX_HAND_COUNT {
                hand[side][hkind][count] = splitmix64(&mut state);
                count += 1;
            }
            hkind += 1;
        }
        side += 1;
    }

    let side_to_move = splitmix64(&mut state);
    ShogiZobristKeys {
        piece,
        hand,
        side_to_move,
    }
}

/// Global compile-time Zobrist table for Shogi incremental hashing.
pub static ZOBRIST: ShogiZobristKeys = build_keys();

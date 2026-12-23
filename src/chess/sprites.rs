//! Compile-time embedded `12x6` and `16x8` chess silhouette masks for quadrant sprites.

use crate::core::SpriteMask;

use super::piece::ChessPieceKind;

const MASK_THRESHOLD: u8 = 50;
const W12: usize = 12;
const H12: usize = 6;
const L12: usize = W12 * H12;
const W16: usize = 16;
const H16: usize = 8;
const L16: usize = W16 * H16;

const KING_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/king.txt"));
const QUEEN_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/queen.txt"));
const ROOK_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/rook.txt"));
const BISHOP_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/bishop.txt"));
const KNIGHT_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/knight.txt"));
const PAWN_12X6: [u8; L12] = parse_mask(include_str!("../../assets/chess/12x6/pawn.txt"));

const KING_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/king.txt"));
const QUEEN_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/queen.txt"));
const ROOK_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/rook.txt"));
const BISHOP_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/bishop.txt"));
const KNIGHT_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/knight.txt"));
const PAWN_16X8: [u8; L16] = parse_mask(include_str!("../../assets/chess/16x8/pawn.txt"));

const KING_MASKS: [SpriteMask; 2] = [mask_12x6(&KING_12X6), mask_16x8(&KING_16X8)];
const QUEEN_MASKS: [SpriteMask; 2] = [mask_12x6(&QUEEN_12X6), mask_16x8(&QUEEN_16X8)];
const ROOK_MASKS: [SpriteMask; 2] = [mask_12x6(&ROOK_12X6), mask_16x8(&ROOK_16X8)];
const BISHOP_MASKS: [SpriteMask; 2] = [mask_12x6(&BISHOP_12X6), mask_16x8(&BISHOP_16X8)];
const KNIGHT_MASKS: [SpriteMask; 2] = [mask_12x6(&KNIGHT_12X6), mask_16x8(&KNIGHT_16X8)];
const PAWN_MASKS: [SpriteMask; 2] = [mask_12x6(&PAWN_12X6), mask_16x8(&PAWN_16X8)];

/// Returns the default scalable silhouette mask (`16x8`) for the given chess piece kind.
#[inline]
pub const fn chess_sprite(kind: ChessPieceKind) -> SpriteMask {
    match kind {
        ChessPieceKind::King => mask_16x8(&KING_16X8),
        ChessPieceKind::Queen => mask_16x8(&QUEEN_16X8),
        ChessPieceKind::Rook => mask_16x8(&ROOK_16X8),
        ChessPieceKind::Bishop => mask_16x8(&BISHOP_16X8),
        ChessPieceKind::Knight => mask_16x8(&KNIGHT_16X8),
        ChessPieceKind::Pawn => mask_16x8(&PAWN_16X8),
    }
}

/// Returns all resolution-matched silhouette masks (`12x6` and `16x8`) for a chess piece kind.
#[inline]
pub const fn chess_sprite_masks(kind: ChessPieceKind) -> &'static [SpriteMask] {
    match kind {
        ChessPieceKind::King => &KING_MASKS,
        ChessPieceKind::Queen => &QUEEN_MASKS,
        ChessPieceKind::Rook => &ROOK_MASKS,
        ChessPieceKind::Bishop => &BISHOP_MASKS,
        ChessPieceKind::Knight => &KNIGHT_MASKS,
        ChessPieceKind::Pawn => &PAWN_MASKS,
    }
}

const fn mask_12x6(samples: &'static [u8]) -> SpriteMask {
    SpriteMask {
        width: W12 as u8,
        height: H12 as u8,
        samples,
        threshold: MASK_THRESHOLD,
    }
}

const fn mask_16x8(samples: &'static [u8]) -> SpriteMask {
    SpriteMask {
        width: W16 as u8,
        height: H16 as u8,
        samples,
        threshold: MASK_THRESHOLD,
    }
}

const fn parse_mask<const N: usize>(raw: &str) -> [u8; N] {
    let bytes = raw.as_bytes();
    let mut out = [0u8; N];
    let mut i = 0usize;
    let mut o = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if b == b'\n' || b == b'\r' {
            continue;
        }
        assert!(o < N, "sprite mask exceeds expected dimensions");
        out[o] = match b {
            b'.' => 0,
            b'1'..=b'9' => b - b'0',
            b'#' => 10,
            _ => panic!("invalid sprite mask character"),
        };
        o += 1;
    }
    assert!(o == N, "sprite mask does not match expected dimensions");
    out
}

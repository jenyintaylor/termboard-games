//! Compile-time embedded `12x6` and `16x8` pentagonal Shogi koma masks for quadrant sprites.

use crate::core::SpriteMask;

use super::piece::ShogiPieceKind;

const MASK_THRESHOLD: u8 = 50;
const W12: usize = 12;
const H12: usize = 6;
const L12: usize = W12 * H12;
const W16: usize = 16;
const H16: usize = 8;
const L16: usize = W16 * H16;

const KING_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/king.txt"));
const ROOK_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/rook.txt"));
const BISHOP_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/bishop.txt"));
const GOLD_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/gold.txt"));
const SILVER_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/silver.txt"));
const KNIGHT_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/knight.txt"));
const LANCE_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/lance.txt"));
const PAWN_12X6: [u8; L12] = parse_mask(include_str!("../../assets/shogi/12x6/pawn.txt"));

const KING_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/king.txt"));
const ROOK_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/rook.txt"));
const BISHOP_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/bishop.txt"));
const GOLD_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/gold.txt"));
const SILVER_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/silver.txt"));
const KNIGHT_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/knight.txt"));
const LANCE_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/lance.txt"));
const PAWN_16X8: [u8; L16] = parse_mask(include_str!("../../assets/shogi/16x8/pawn.txt"));

const KING_MASKS: [SpriteMask; 2] = [mask_12x6(&KING_12X6), mask_16x8(&KING_16X8)];
const ROOK_MASKS: [SpriteMask; 2] = [mask_12x6(&ROOK_12X6), mask_16x8(&ROOK_16X8)];
const BISHOP_MASKS: [SpriteMask; 2] = [mask_12x6(&BISHOP_12X6), mask_16x8(&BISHOP_16X8)];
const GOLD_MASKS: [SpriteMask; 2] = [mask_12x6(&GOLD_12X6), mask_16x8(&GOLD_16X8)];
const SILVER_MASKS: [SpriteMask; 2] = [mask_12x6(&SILVER_12X6), mask_16x8(&SILVER_16X8)];
const KNIGHT_MASKS: [SpriteMask; 2] = [mask_12x6(&KNIGHT_12X6), mask_16x8(&KNIGHT_16X8)];
const LANCE_MASKS: [SpriteMask; 2] = [mask_12x6(&LANCE_12X6), mask_16x8(&LANCE_16X8)];
const PAWN_MASKS: [SpriteMask; 2] = [mask_12x6(&PAWN_12X6), mask_16x8(&PAWN_16X8)];

/// Returns the default scalable upward-pointing koma silhouette (`16x8`) for `kind`.
#[inline]
pub const fn shogi_sprite(kind: ShogiPieceKind) -> SpriteMask {
    match kind.demote() {
        ShogiPieceKind::King => mask_16x8(&KING_16X8),
        ShogiPieceKind::Rook => mask_16x8(&ROOK_16X8),
        ShogiPieceKind::Bishop => mask_16x8(&BISHOP_16X8),
        ShogiPieceKind::Gold => mask_16x8(&GOLD_16X8),
        ShogiPieceKind::Silver => mask_16x8(&SILVER_16X8),
        ShogiPieceKind::Knight => mask_16x8(&KNIGHT_16X8),
        ShogiPieceKind::Lance => mask_16x8(&LANCE_16X8),
        ShogiPieceKind::Pawn => mask_16x8(&PAWN_16X8),
        _ => mask_16x8(&PAWN_16X8),
    }
}

/// Returns all resolution-matched upward-pointing koma silhouettes (`12x6`, `16x8`) for `kind`.
#[inline]
pub const fn shogi_sprite_masks(kind: ShogiPieceKind) -> &'static [SpriteMask] {
    match kind.demote() {
        ShogiPieceKind::King => &KING_MASKS,
        ShogiPieceKind::Rook => &ROOK_MASKS,
        ShogiPieceKind::Bishop => &BISHOP_MASKS,
        ShogiPieceKind::Gold => &GOLD_MASKS,
        ShogiPieceKind::Silver => &SILVER_MASKS,
        ShogiPieceKind::Knight => &KNIGHT_MASKS,
        ShogiPieceKind::Lance => &LANCE_MASKS,
        ShogiPieceKind::Pawn => &PAWN_MASKS,
        _ => &PAWN_MASKS,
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
        assert!(o < N, "shogi sprite mask exceeds expected dimensions");
        out[o] = match b {
            b'.' => 0,
            b'1'..=b'9' => b - b'0',
            b'#' => 10,
            _ => panic!("invalid shogi sprite mask character"),
        };
        o += 1;
    }
    assert!(
        o == N,
        "shogi sprite mask does not match expected dimensions"
    );
    out
}

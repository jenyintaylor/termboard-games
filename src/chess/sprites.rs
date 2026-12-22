//! Compile-time embedded 32x32 sprite mask assets sampled from Nerd Font v3 chess glyphs.

use crate::core::{Side, SpriteMask};

use super::piece::ChessPieceKind;

const SPRITE_DIM: usize = 32;
const SPRITE_LEN: usize = SPRITE_DIM * SPRITE_DIM;
const WHITE_THRESHOLD: u8 = 25;
const BLACK_THRESHOLD: u8 = 41;

const WHITE_KING: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/white/king.txt"));
const WHITE_QUEEN: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/white/queen.txt"));
const WHITE_ROOK: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/white/rook.txt"));
const WHITE_BISHOP: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/white/bishop.txt"));
const WHITE_KNIGHT: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/white/knight.txt"));
const WHITE_PAWN: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/white/pawn.txt"));

const BLACK_KING: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/black/king.txt"));
const BLACK_QUEEN: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/black/queen.txt"));
const BLACK_ROOK: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/black/rook.txt"));
const BLACK_BISHOP: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/black/bishop.txt"));
const BLACK_KNIGHT: [u8; SPRITE_LEN] =
    parse_mask(include_str!("../../assets/chess/black/knight.txt"));
const BLACK_PAWN: [u8; SPRITE_LEN] = parse_mask(include_str!("../../assets/chess/black/pawn.txt"));

/// Returns the embedded canonical sprite mask for the given chess side and piece kind.
#[inline]
pub const fn chess_sprite(side: Side, kind: ChessPieceKind) -> SpriteMask {
    let (samples, threshold): (&'static [u8], u8) = match (side, kind) {
        (Side::First, ChessPieceKind::King) => (&WHITE_KING, WHITE_THRESHOLD),
        (Side::First, ChessPieceKind::Queen) => (&WHITE_QUEEN, WHITE_THRESHOLD),
        (Side::First, ChessPieceKind::Rook) => (&WHITE_ROOK, WHITE_THRESHOLD),
        (Side::First, ChessPieceKind::Bishop) => (&WHITE_BISHOP, WHITE_THRESHOLD),
        (Side::First, ChessPieceKind::Knight) => (&WHITE_KNIGHT, WHITE_THRESHOLD),
        (Side::First, ChessPieceKind::Pawn) => (&WHITE_PAWN, WHITE_THRESHOLD),
        (Side::Second, ChessPieceKind::King) => (&BLACK_KING, BLACK_THRESHOLD),
        (Side::Second, ChessPieceKind::Queen) => (&BLACK_QUEEN, BLACK_THRESHOLD),
        (Side::Second, ChessPieceKind::Rook) => (&BLACK_ROOK, BLACK_THRESHOLD),
        (Side::Second, ChessPieceKind::Bishop) => (&BLACK_BISHOP, BLACK_THRESHOLD),
        (Side::Second, ChessPieceKind::Knight) => (&BLACK_KNIGHT, BLACK_THRESHOLD),
        (Side::Second, ChessPieceKind::Pawn) => (&BLACK_PAWN, BLACK_THRESHOLD),
    };
    SpriteMask {
        width: SPRITE_DIM as u8,
        height: SPRITE_DIM as u8,
        samples,
        threshold,
    }
}

const fn parse_mask(raw: &str) -> [u8; SPRITE_LEN] {
    let bytes = raw.as_bytes();
    let mut out = [0u8; SPRITE_LEN];
    let mut i = 0usize;
    let mut o = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if b == b'\n' || b == b'\r' {
            continue;
        }
        assert!(o < SPRITE_LEN, "sprite mask exceeds 32x32 pixels");
        out[o] = match b {
            b'.' => 0,
            b'1'..=b'9' => b - b'0',
            b'#' => 10,
            _ => panic!("invalid sprite mask character"),
        };
        o += 1;
    }
    assert!(o == SPRITE_LEN, "sprite mask must be exactly 32x32 pixels");
    out
}

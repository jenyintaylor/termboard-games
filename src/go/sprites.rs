//! Compile-time embedded `8x4`, `12x6`, and `16x8` round Go stone silhouette masks.

use crate::core::SpriteMask;

const MASK_THRESHOLD: u8 = 50;
const W8: usize = 8;
const H8: usize = 4;
const L8: usize = W8 * H8;
const W12: usize = 12;
const H12: usize = 6;
const L12: usize = W12 * H12;
const W16: usize = 16;
const H16: usize = 8;
const L16: usize = W16 * H16;

const STONE_8X4: [u8; L8] = parse_mask(include_str!("../../assets/go/8x4/stone.txt"));
const STONE_12X6: [u8; L12] = parse_mask(include_str!("../../assets/go/12x6/stone.txt"));
const STONE_16X8: [u8; L16] = parse_mask(include_str!("../../assets/go/16x8/stone.txt"));

const STONE_MASKS: [SpriteMask; 3] = [
    SpriteMask {
        width: W8 as u8,
        height: H8 as u8,
        samples: &STONE_8X4,
        threshold: MASK_THRESHOLD,
    },
    SpriteMask {
        width: W12 as u8,
        height: H12 as u8,
        samples: &STONE_12X6,
        threshold: MASK_THRESHOLD,
    },
    SpriteMask {
        width: W16 as u8,
        height: H16 as u8,
        samples: &STONE_16X8,
        threshold: MASK_THRESHOLD,
    },
];

/// Returns the default scalable Go stone silhouette (`16x8`).
#[inline]
pub const fn go_stone_sprite() -> SpriteMask {
    STONE_MASKS[2]
}

/// Returns all resolution-matched Go stone silhouettes (`8x4`, `12x6`, `16x8`).
#[inline]
pub const fn go_stone_masks() -> &'static [SpriteMask] {
    &STONE_MASKS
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
        assert!(o < N, "go sprite mask exceeds expected dimensions");
        out[o] = match b {
            b'.' => 0,
            b'1'..=b'9' => b - b'0',
            b'#' => 10,
            _ => panic!("invalid go sprite mask character"),
        };
        o += 1;
    }
    assert!(o == N, "go sprite mask does not match expected dimensions");
    out
}

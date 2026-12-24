//! Concrete Go stone piece implementing `core::Piece`.

use crate::core::{Piece, Side, SpriteMask};

use super::sprites::{go_stone_masks, go_stone_sprite};

/// Concrete Go stone belonging to Black (`Side::First`) or White (`Side::Second`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct GoStone {
    side: Side,
}

impl GoStone {
    /// Creates a Go stone owned by `side`.
    #[inline]
    pub const fn new(side: Side) -> Self {
        Self { side }
    }

    /// Creates a Black (`Side::First`) stone.
    #[inline]
    pub const fn black() -> Self {
        Self { side: Side::First }
    }

    /// Creates a White (`Side::Second`) stone.
    #[inline]
    pub const fn white() -> Self {
        Self { side: Side::Second }
    }
}

impl Piece for GoStone {
    #[inline]
    fn side(&self) -> Side {
        self.side
    }

    #[inline]
    fn kind_id(&self) -> u8 {
        0
    }

    #[inline]
    fn symbol_unicode(&self) -> &'static str {
        "●"
    }

    #[inline]
    fn symbol_ascii(&self) -> char {
        match self.side {
            Side::First => 'X',
            Side::Second => 'O',
        }
    }

    #[inline]
    fn sprite(&self) -> Option<SpriteMask> {
        Some(go_stone_sprite())
    }

    #[inline]
    fn sprite_masks(&self) -> &'static [SpriteMask] {
        go_stone_masks()
    }

    #[inline]
    fn name(&self) -> &'static str {
        "Stone"
    }

    #[inline]
    fn material_value(&self) -> u16 {
        1
    }
}

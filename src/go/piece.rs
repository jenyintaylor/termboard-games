//! Concrete Go stone piece implementing `core::Piece`.

use crate::core::{Piece, Side};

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
        match self.side {
            Side::First => "●",
            Side::Second => "○",
        }
    }

    #[inline]
    fn symbol_ascii(&self) -> char {
        match self.side {
            Side::First => 'X',
            Side::Second => 'O',
        }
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

//! Polymorphic piece contract and zero-allocation piece view descriptor.

/// Active side in a two-player turn-based board game.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Side {
    /// First-moving player (White in Chess, Sente in Shogi, Black in Go).
    First = 0,
    /// Second-moving player (Black in Chess, Gote in Shogi, White in Go).
    Second = 1,
}

impl Side {
    /// Returns the opposing side.
    #[inline]
    pub const fn opponent(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    /// Returns `0` for `First` and `1` for `Second`.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts a zero-based side index into a `Side`.
    #[inline]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::First),
            1 => Some(Self::Second),
            _ => None,
        }
    }
}

/// Normalized grayscale sprite coverage mask (`samples` values `0..=10`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct SpriteMask {
    /// Mask width in source pixels.
    pub width: u8,
    /// Mask height in source pixels.
    pub height: u8,
    /// Row-major coverage levels in `0..=10` (`0` = empty, `10` = solid).
    pub samples: &'static [u8],
    /// Fill threshold in `0..=100` used when sampling sub-cell quadrants.
    pub threshold: u8,
}

/// Stack-allocated polymorphic descriptor of any game piece for UI and inspection.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct PieceView {
    /// Owning side of the piece.
    pub side: Side,
    /// Compact game-specific piece kind identifier.
    pub kind_id: u8,
    /// Preferred Nerd Font v3 display glyph.
    pub nerd: &'static str,
    /// Standard Unicode display glyph.
    pub unicode: &'static str,
    /// Fallback ASCII display glyph.
    pub ascii: char,
    /// Optional high-resolution sprite mask sampled into multi-cell quadrant sprites.
    pub sprite: Option<SpriteMask>,
    /// Optional resolution-specific sprite masks matched by exact quadrant dimensions.
    pub sprite_masks: &'static [SpriteMask],
    /// Human-readable piece name.
    pub name: &'static str,
    /// Whether the piece is in a promoted state.
    pub promoted: bool,
    /// Standard material point value for UI telemetry (`0` if unvalued).
    pub value: u16,
    /// True when the piece visually points toward the opponent (e.g., Shogi koma).
    pub directional: bool,
    /// Optional 1-2 character carved identity badge rendered inside or alongside sprites.
    pub badge: &'static str,
}

impl PieceView {
    /// Selects an exact `2x2` quadrant mask for `(draw_w, draw_h)` or falls back to `sprite`.
    #[inline]
    pub fn sprite_for(&self, draw_w: u16, draw_h: u16) -> Option<SpriteMask> {
        let target_w = draw_w.saturating_mul(2);
        let target_h = draw_h.saturating_mul(2);
        for mask in self.sprite_masks {
            if mask.width as u16 == target_w && mask.height as u16 == target_h {
                return Some(*mask);
            }
        }
        self.sprite
    }
}

/// Fundamental piece object contract implemented by concrete board-game pieces.
pub trait Piece: Copy + Eq + Send + Sync + 'static {
    /// Returns the side that controls this piece.
    fn side(&self) -> Side;

    /// Returns the compact game-defined piece kind identifier.
    fn kind_id(&self) -> u8;

    /// Returns the Nerd Font v3 glyph for terminal rendering (defaults to Unicode).
    #[inline]
    fn symbol_nerd(&self) -> &'static str {
        self.symbol_unicode()
    }

    /// Returns the Unicode glyph for terminal rendering.
    fn symbol_unicode(&self) -> &'static str;

    /// Returns the ASCII fallback glyph for minimal terminals.
    fn symbol_ascii(&self) -> char;

    /// Returns an optional scalable sprite mask asset for larger terminal squares.
    #[inline]
    fn sprite(&self) -> Option<SpriteMask> {
        None
    }

    /// Returns optional resolution-specific sprite masks for exact quadrant sizes.
    #[inline]
    fn sprite_masks(&self) -> &'static [SpriteMask] {
        &[]
    }

    /// Returns the display name of this piece.
    fn name(&self) -> &'static str;

    /// Returns true if this piece is promoted (used by Shogi and promoted Chess pieces).
    #[inline]
    fn is_promoted(&self) -> bool {
        false
    }

    /// Returns standard material value in game points (`0` when unvalued).
    #[inline]
    fn material_value(&self) -> u16 {
        0
    }

    /// Returns true if this piece points toward the opponent and should mirror by side/flip.
    #[inline]
    fn is_directional(&self) -> bool {
        false
    }

    /// Returns an optional 1-2 character identity badge rendered inside or alongside sprites.
    #[inline]
    fn symbol_badge(&self) -> &'static str {
        ""
    }

    /// Builds a stack-allocated `PieceView` without heap allocation.
    #[inline]
    fn to_view(&self) -> PieceView {
        PieceView {
            side: self.side(),
            kind_id: self.kind_id(),
            nerd: self.symbol_nerd(),
            unicode: self.symbol_unicode(),
            ascii: self.symbol_ascii(),
            sprite: self.sprite(),
            sprite_masks: self.sprite_masks(),
            name: self.name(),
            promoted: self.is_promoted(),
            value: self.material_value(),
            directional: self.is_directional(),
            badge: self.symbol_badge(),
        }
    }
}

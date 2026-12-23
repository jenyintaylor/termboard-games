//! Canonical 7 droppable Shogi hand piece kinds and SFEN/material metadata.

use super::piece::ShogiPieceKind;

/// Canonical 7 droppable base piece kinds stored in a player's hand.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[repr(u8)]
pub enum HandPieceKind {
    /// Captured Rook in hand.
    Rook = 0,
    /// Captured Bishop in hand.
    Bishop = 1,
    /// Captured Gold General in hand.
    Gold = 2,
    /// Captured Silver General in hand.
    Silver = 3,
    /// Captured Knight in hand.
    Knight = 4,
    /// Captured Lance in hand.
    Lance = 5,
    /// Captured Pawn in hand.
    Pawn = 6,
}

/// Total number of droppable piece kinds in a Shogi hand.
pub const HAND_KIND_COUNT: usize = 7;

impl HandPieceKind {
    /// Canonical SFEN hand ordering from highest to lowest value.
    pub const ALL: [Self; HAND_KIND_COUNT] = [
        Self::Rook,
        Self::Bishop,
        Self::Gold,
        Self::Silver,
        Self::Knight,
        Self::Lance,
        Self::Pawn,
    ];

    /// Converts a zero-based hand slot index (`0..7`) into a `HandPieceKind`.
    #[inline]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Rook),
            1 => Some(Self::Bishop),
            2 => Some(Self::Gold),
            3 => Some(Self::Silver),
            4 => Some(Self::Knight),
            5 => Some(Self::Lance),
            6 => Some(Self::Pawn),
            _ => None,
        }
    }

    /// Returns the zero-based hand array index (`0..7`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts this hand piece kind into its corresponding unpromoted `ShogiPieceKind`.
    #[inline]
    pub const fn to_piece_kind(self) -> ShogiPieceKind {
        match self {
            Self::Rook => ShogiPieceKind::Rook,
            Self::Bishop => ShogiPieceKind::Bishop,
            Self::Gold => ShogiPieceKind::Gold,
            Self::Silver => ShogiPieceKind::Silver,
            Self::Knight => ShogiPieceKind::Knight,
            Self::Lance => ShogiPieceKind::Lance,
            Self::Pawn => ShogiPieceKind::Pawn,
        }
    }

    /// Converts a `ShogiPieceKind::id()` (`1..=7`) into a `HandPieceKind`.
    #[inline]
    pub const fn from_kind_id(kind_id: u8) -> Option<Self> {
        match kind_id {
            1 => Some(Self::Rook),
            2 => Some(Self::Bishop),
            3 => Some(Self::Gold),
            4 => Some(Self::Silver),
            5 => Some(Self::Knight),
            6 => Some(Self::Lance),
            7 => Some(Self::Pawn),
            _ => None,
        }
    }

    /// Maximum legal count of this piece family in a standard Shogi set.
    #[inline]
    pub const fn max_total_count(self) -> u8 {
        match self {
            Self::Rook | Self::Bishop => 2,
            Self::Gold | Self::Silver | Self::Knight | Self::Lance => 4,
            Self::Pawn => 18,
        }
    }

    /// Returns the uppercase SFEN letter for this hand piece kind.
    #[inline]
    pub const fn sfen_upper(self) -> char {
        match self {
            Self::Rook => 'R',
            Self::Bishop => 'B',
            Self::Gold => 'G',
            Self::Silver => 'S',
            Self::Knight => 'N',
            Self::Lance => 'L',
            Self::Pawn => 'P',
        }
    }

    /// Parses an uppercase SFEN hand piece letter.
    #[inline]
    pub const fn from_sfen_upper(ch: char) -> Option<Self> {
        match ch {
            'R' => Some(Self::Rook),
            'B' => Some(Self::Bishop),
            'G' => Some(Self::Gold),
            'S' => Some(Self::Silver),
            'N' => Some(Self::Knight),
            'L' => Some(Self::Lance),
            'P' => Some(Self::Pawn),
            _ => None,
        }
    }
}

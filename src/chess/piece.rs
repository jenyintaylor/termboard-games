//! Chess piece types, display symbols, FEN encoding, and promotion metadata.

use crate::core::{Piece, PromotionChoice, Side, SpriteMask};

use super::sprites::{chess_sprite, chess_sprite_masks};

/// Canonical chess piece kind encoded as a compact `u8`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[repr(u8)]
pub enum ChessPieceKind {
    /// Chess pawn.
    Pawn = 0,
    /// Chess knight.
    Knight = 1,
    /// Chess bishop.
    Bishop = 2,
    /// Chess rook.
    Rook = 3,
    /// Chess queen.
    Queen = 4,
    /// Chess king.
    King = 5,
}

impl ChessPieceKind {
    /// Converts a compact `kind_id` into a `ChessPieceKind`.
    #[inline]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Pawn),
            1 => Some(Self::Knight),
            2 => Some(Self::Bishop),
            3 => Some(Self::Rook),
            4 => Some(Self::Queen),
            5 => Some(Self::King),
            _ => None,
        }
    }

    /// Returns the compact index (`0..6`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns true if this piece kind is a legal pawn promotion target.
    #[inline]
    pub const fn is_valid_promotion(self) -> bool {
        matches!(self, Self::Knight | Self::Bishop | Self::Rook | Self::Queen)
    }

    /// Returns standard material points for HUD advantage reporting.
    #[inline]
    pub const fn material_points(self) -> i32 {
        match self {
            Self::Pawn => 1,
            Self::Knight | Self::Bishop => 3,
            Self::Rook => 5,
            Self::Queen => 9,
            Self::King => 0,
        }
    }

    /// Returns uppercase SAN piece letter (empty for pawns).
    #[inline]
    pub const fn san_letter(self) -> Option<char> {
        match self {
            Self::Pawn => None,
            Self::Knight => Some('N'),
            Self::Bishop => Some('B'),
            Self::Rook => Some('R'),
            Self::Queen => Some('Q'),
            Self::King => Some('K'),
        }
    }

    /// Returns lowercase UCI promotion character if promotable.
    #[inline]
    pub const fn uci_promo_char(self) -> Option<char> {
        match self {
            Self::Knight => Some('n'),
            Self::Bishop => Some('b'),
            Self::Rook => Some('r'),
            Self::Queen => Some('q'),
            Self::Pawn | Self::King => None,
        }
    }

    /// Parses a UCI promotion letter (`q`, `r`, `b`, `n`).
    #[inline]
    pub const fn from_uci_promo(ch: char) -> Option<Self> {
        match ch {
            'q' | 'Q' => Some(Self::Queen),
            'r' | 'R' => Some(Self::Rook),
            'b' | 'B' => Some(Self::Bishop),
            'n' | 'N' => Some(Self::Knight),
            _ => None,
        }
    }
}

/// Ordered promotion choices presented when a pawn reaches its final rank.
pub const PROMOTION_CHOICES: [PromotionChoice; 4] = [
    PromotionChoice {
        kind_id: ChessPieceKind::Queen as u8,
        key: 'q',
        label: "Queen",
        nerd: "\u{ED65}",
        unicode: "♕",
        ascii: 'Q',
    },
    PromotionChoice {
        kind_id: ChessPieceKind::Rook as u8,
        key: 'r',
        label: "Rook",
        nerd: "\u{ED66}",
        unicode: "♖",
        ascii: 'R',
    },
    PromotionChoice {
        kind_id: ChessPieceKind::Bishop as u8,
        key: 'b',
        label: "Bishop",
        nerd: "\u{ED60}",
        unicode: "♗",
        ascii: 'B',
    },
    PromotionChoice {
        kind_id: ChessPieceKind::Knight as u8,
        key: 'n',
        label: "Knight",
        nerd: "\u{ED63}",
        unicode: "♘",
        ascii: 'N',
    },
];

/// Concrete Chess piece object implementing `core::Piece`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ChessPiece {
    /// Owning side (`Side::First` = White, `Side::Second` = Black).
    pub side: Side,
    /// Kind of chess piece.
    pub kind: ChessPieceKind,
    /// Whether this piece arose via pawn promotion.
    pub promoted: bool,
}

impl ChessPiece {
    /// Constructs a non-promoted chess piece.
    #[inline]
    pub const fn new(side: Side, kind: ChessPieceKind) -> Self {
        Self {
            side,
            kind,
            promoted: false,
        }
    }

    /// Constructs a promoted chess piece.
    #[inline]
    pub const fn promoted(side: Side, kind: ChessPieceKind) -> Self {
        Self {
            side,
            kind,
            promoted: true,
        }
    }

    /// Parses a single FEN character (`P..K` white, `p..k` black).
    #[inline]
    pub const fn from_fen_char(ch: char) -> Option<Self> {
        match ch {
            'P' => Some(Self::new(Side::First, ChessPieceKind::Pawn)),
            'N' => Some(Self::new(Side::First, ChessPieceKind::Knight)),
            'B' => Some(Self::new(Side::First, ChessPieceKind::Bishop)),
            'R' => Some(Self::new(Side::First, ChessPieceKind::Rook)),
            'Q' => Some(Self::new(Side::First, ChessPieceKind::Queen)),
            'K' => Some(Self::new(Side::First, ChessPieceKind::King)),
            'p' => Some(Self::new(Side::Second, ChessPieceKind::Pawn)),
            'n' => Some(Self::new(Side::Second, ChessPieceKind::Knight)),
            'b' => Some(Self::new(Side::Second, ChessPieceKind::Bishop)),
            'r' => Some(Self::new(Side::Second, ChessPieceKind::Rook)),
            'q' => Some(Self::new(Side::Second, ChessPieceKind::Queen)),
            'k' => Some(Self::new(Side::Second, ChessPieceKind::King)),
            _ => None,
        }
    }

    /// Converts this piece to its canonical FEN letter.
    #[inline]
    pub const fn to_fen_char(self) -> char {
        match (self.side, self.kind) {
            (Side::First, ChessPieceKind::Pawn) => 'P',
            (Side::First, ChessPieceKind::Knight) => 'N',
            (Side::First, ChessPieceKind::Bishop) => 'B',
            (Side::First, ChessPieceKind::Rook) => 'R',
            (Side::First, ChessPieceKind::Queen) => 'Q',
            (Side::First, ChessPieceKind::King) => 'K',
            (Side::Second, ChessPieceKind::Pawn) => 'p',
            (Side::Second, ChessPieceKind::Knight) => 'n',
            (Side::Second, ChessPieceKind::Bishop) => 'b',
            (Side::Second, ChessPieceKind::Rook) => 'r',
            (Side::Second, ChessPieceKind::Queen) => 'q',
            (Side::Second, ChessPieceKind::King) => 'k',
        }
    }
}

impl Piece for ChessPiece {
    #[inline]
    fn side(&self) -> Side {
        self.side
    }

    #[inline]
    fn kind_id(&self) -> u8 {
        self.kind as u8
    }

    #[inline]
    fn symbol_nerd(&self) -> &'static str {
        match (self.side, self.kind) {
            (Side::First, ChessPieceKind::Pawn) => "\u{ED64}",
            (Side::First, ChessPieceKind::Knight) => "\u{ED63}",
            (Side::First, ChessPieceKind::Bishop) => "\u{ED60}",
            (Side::First, ChessPieceKind::Rook) => "\u{ED66}",
            (Side::First, ChessPieceKind::Queen) => "\u{ED65}",
            (Side::First, ChessPieceKind::King) => "\u{ED62}",
            (Side::Second, ChessPieceKind::Pawn) => "\u{F0859}",
            (Side::Second, ChessPieceKind::Knight) => "\u{F0858}",
            (Side::Second, ChessPieceKind::Bishop) => "\u{F085C}",
            (Side::Second, ChessPieceKind::Rook) => "\u{F085B}",
            (Side::Second, ChessPieceKind::Queen) => "\u{F085A}",
            (Side::Second, ChessPieceKind::King) => "\u{F0857}",
        }
    }

    #[inline]
    fn symbol_unicode(&self) -> &'static str {
        match (self.side, self.kind) {
            (Side::First, ChessPieceKind::Pawn) => "♙",
            (Side::First, ChessPieceKind::Knight) => "♘",
            (Side::First, ChessPieceKind::Bishop) => "♗",
            (Side::First, ChessPieceKind::Rook) => "♖",
            (Side::First, ChessPieceKind::Queen) => "♕",
            (Side::First, ChessPieceKind::King) => "♔",
            (Side::Second, ChessPieceKind::Pawn) => "♟",
            (Side::Second, ChessPieceKind::Knight) => "♞",
            (Side::Second, ChessPieceKind::Bishop) => "♝",
            (Side::Second, ChessPieceKind::Rook) => "♜",
            (Side::Second, ChessPieceKind::Queen) => "♛",
            (Side::Second, ChessPieceKind::King) => "♚",
        }
    }

    #[inline]
    fn symbol_ascii(&self) -> char {
        self.to_fen_char()
    }

    #[inline]
    fn sprite(&self) -> Option<SpriteMask> {
        Some(chess_sprite(self.kind))
    }

    #[inline]
    fn sprite_masks(&self) -> &'static [SpriteMask] {
        chess_sprite_masks(self.kind)
    }

    #[inline]
    fn name(&self) -> &'static str {
        match self.kind {
            ChessPieceKind::Pawn => "Pawn",
            ChessPieceKind::Knight => "Knight",
            ChessPieceKind::Bishop => "Bishop",
            ChessPieceKind::Rook => "Rook",
            ChessPieceKind::Queen => "Queen",
            ChessPieceKind::King => "King",
        }
    }

    #[inline]
    fn is_promoted(&self) -> bool {
        self.promoted
    }

    #[inline]
    fn material_value(&self) -> u16 {
        self.kind.material_points() as u16
    }
}

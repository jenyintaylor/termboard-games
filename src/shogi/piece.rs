//! Shogi piece kinds, hand piece indexing, and crisp zero-tofu piece visuals.

use crate::core::{Piece, Side};

pub use super::hand::{HandPieceKind, HAND_KIND_COUNT};

/// All 14 Shogi piece kinds (8 base pieces and 6 promoted forms).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[repr(u8)]
pub enum ShogiPieceKind {
    /// Royal piece (`K` / Ou / Gyoku). Cannot promote or be dropped.
    King = 0,
    /// Orthogonal slider (`R` / Hisha). Promotes to `Dragon`.
    Rook = 1,
    /// Diagonal slider (`B` / Kaku). Promotes to `Horse`.
    Bishop = 2,
    /// Gold General (`G` / Kin). Cannot promote.
    Gold = 3,
    /// Silver General (`S` / Gin). Promotes to `PromotedSilver`.
    Silver = 4,
    /// Forward L-leaper (`N` / Keima). Promotes to `PromotedKnight`.
    Knight = 5,
    /// Forward ray slider (`L` / Kyousha). Promotes to `PromotedLance`.
    Lance = 6,
    /// Forward single-stepper (`P` / Fu). Promotes to `Tokin`.
    Pawn = 7,
    /// Promoted Rook (`+R` / Ryuu): Rook + King diagonal steps.
    Dragon = 8,
    /// Promoted Bishop (`+B` / Uma): Bishop + King orthogonal steps.
    Horse = 9,
    /// Promoted Silver (`+S` / Narigin): moves like Gold.
    PromotedSilver = 10,
    /// Promoted Knight (`+N` / Narikei): moves like Gold.
    PromotedKnight = 11,
    /// Promoted Lance (`+L` / Narikyou): moves like Gold.
    PromotedLance = 12,
    /// Promoted Pawn (`+P` / Tokin): moves like Gold.
    Tokin = 13,
}

/// Total number of distinct `ShogiPieceKind` variants.
pub const SHOGI_KIND_COUNT: usize = 14;

impl ShogiPieceKind {
    /// Returns the numeric kind identifier (`0..14`).
    #[inline]
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Converts a numeric kind identifier (`0..14`) back into a `ShogiPieceKind`.
    #[inline]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::King),
            1 => Some(Self::Rook),
            2 => Some(Self::Bishop),
            3 => Some(Self::Gold),
            4 => Some(Self::Silver),
            5 => Some(Self::Knight),
            6 => Some(Self::Lance),
            7 => Some(Self::Pawn),
            8 => Some(Self::Dragon),
            9 => Some(Self::Horse),
            10 => Some(Self::PromotedSilver),
            11 => Some(Self::PromotedKnight),
            12 => Some(Self::PromotedLance),
            13 => Some(Self::Tokin),
            _ => None,
        }
    }

    /// Returns true if this piece kind is already in a promoted state.
    #[inline]
    pub const fn is_promoted(self) -> bool {
        (self as u8) >= 8
    }

    /// Returns true if this piece kind is eligible to promote.
    #[inline]
    pub const fn can_promote(self) -> bool {
        matches!(
            self,
            Self::Rook | Self::Bishop | Self::Silver | Self::Knight | Self::Lance | Self::Pawn
        )
    }

    /// Returns the promoted counterpart if this piece can promote.
    #[inline]
    pub const fn promote(self) -> Option<Self> {
        match self {
            Self::Rook => Some(Self::Dragon),
            Self::Bishop => Some(Self::Horse),
            Self::Silver => Some(Self::PromotedSilver),
            Self::Knight => Some(Self::PromotedKnight),
            Self::Lance => Some(Self::PromotedLance),
            Self::Pawn => Some(Self::Tokin),
            _ => None,
        }
    }

    /// Returns the unpromoted base piece kind (demotes captured promoted pieces).
    #[inline]
    pub const fn demote(self) -> Self {
        match self {
            Self::Dragon => Self::Rook,
            Self::Horse => Self::Bishop,
            Self::PromotedSilver => Self::Silver,
            Self::PromotedKnight => Self::Knight,
            Self::PromotedLance => Self::Lance,
            Self::Tokin => Self::Pawn,
            other => other,
        }
    }

    /// Returns the hand slot kind when this piece is captured (`None` for King).
    #[inline]
    pub const fn hand_kind(self) -> Option<HandPieceKind> {
        match self.demote() {
            Self::King => None,
            Self::Rook => Some(HandPieceKind::Rook),
            Self::Bishop => Some(HandPieceKind::Bishop),
            Self::Gold => Some(HandPieceKind::Gold),
            Self::Silver => Some(HandPieceKind::Silver),
            Self::Knight => Some(HandPieceKind::Knight),
            Self::Lance => Some(HandPieceKind::Lance),
            Self::Pawn => Some(HandPieceKind::Pawn),
            _ => None,
        }
    }

    /// Returns true if this piece moves identically to a Gold General.
    #[inline]
    pub const fn moves_like_gold(self) -> bool {
        matches!(
            self,
            Self::Gold
                | Self::PromotedSilver
                | Self::PromotedKnight
                | Self::PromotedLance
                | Self::Tokin
        )
    }

    /// Returns the human-readable piece name.
    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::King => "King",
            Self::Rook => "Rook",
            Self::Bishop => "Bishop",
            Self::Gold => "Gold",
            Self::Silver => "Silver",
            Self::Knight => "Knight",
            Self::Lance => "Lance",
            Self::Pawn => "Pawn",
            Self::Dragon => "Dragon",
            Self::Horse => "Horse",
            Self::PromotedSilver => "Promoted Silver",
            Self::PromotedKnight => "Promoted Knight",
            Self::PromotedLance => "Promoted Lance",
            Self::Tokin => "Tokin",
        }
    }

    /// Returns the algebraic notation prefix (`K`, `R`, `+R`, `+P`, etc.).
    #[inline]
    pub const fn notation_prefix(self) -> &'static str {
        match self {
            Self::King => "K",
            Self::Rook => "R",
            Self::Bishop => "B",
            Self::Gold => "G",
            Self::Silver => "S",
            Self::Knight => "N",
            Self::Lance => "L",
            Self::Pawn => "P",
            Self::Dragon => "+R",
            Self::Horse => "+B",
            Self::PromotedSilver => "+S",
            Self::PromotedKnight => "+N",
            Self::PromotedLance => "+L",
            Self::Tokin => "+P",
        }
    }

    /// Returns the uppercase SFEN base letter for this piece.
    #[inline]
    pub const fn sfen_base_upper(self) -> char {
        match self.demote() {
            Self::King => 'K',
            Self::Rook => 'R',
            Self::Bishop => 'B',
            Self::Gold => 'G',
            Self::Silver => 'S',
            Self::Knight => 'N',
            Self::Lance => 'L',
            Self::Pawn => 'P',
            _ => '?',
        }
    }

    /// Returns the single-character ASCII symbol distinguishing base and promoted pieces.
    #[inline]
    pub const fn ascii_char(self) -> char {
        match self {
            Self::King => 'K',
            Self::Rook => 'R',
            Self::Bishop => 'B',
            Self::Gold => 'G',
            Self::Silver => 'S',
            Self::Knight => 'N',
            Self::Lance => 'L',
            Self::Pawn => 'P',
            Self::Dragon => 'D',
            Self::Horse => 'H',
            Self::PromotedSilver => 's',
            Self::PromotedKnight => 'n',
            Self::PromotedLance => 'l',
            Self::Tokin => 'T',
        }
    }

    /// Returns a crisp, universally renderable single-character Unicode glyph (zero CJK tofu).
    #[inline]
    pub const fn unicode_glyph(self, side: Side) -> &'static str {
        match (self, side) {
            (Self::King, Side::First) => "♔",
            (Self::King, Side::Second) => "♚",
            (Self::Rook, Side::First) => "♖",
            (Self::Rook, Side::Second) => "♜",
            (Self::Bishop, Side::First) => "♗",
            (Self::Bishop, Side::Second) => "♝",
            (Self::Gold, Side::First) => "★",
            (Self::Gold, Side::Second) => "☆",
            (Self::Silver, Side::First) => "◆",
            (Self::Silver, Side::Second) => "◇",
            (Self::Knight, Side::First) => "♘",
            (Self::Knight, Side::Second) => "♞",
            (Self::Lance, Side::First) => "▲",
            (Self::Lance, Side::Second) => "▼",
            (Self::Pawn, Side::First) => "♙",
            (Self::Pawn, Side::Second) => "♟",
            (Self::Dragon, Side::First) => "♕",
            (Self::Dragon, Side::Second) => "♛",
            (Self::Horse, Side::First) => "✦",
            (Self::Horse, Side::Second) => "✧",
            (Self::PromotedSilver, _) => "◈",
            (Self::PromotedKnight, _) => "⊕",
            (Self::PromotedLance, Side::First) => "⇑",
            (Self::PromotedLance, Side::Second) => "⇓",
            (Self::Tokin, _) => "✚",
        }
    }

    /// Returns standard material points for UI telemetry (`King = 0`).
    #[inline]
    pub const fn material_value(self) -> u16 {
        match self {
            Self::King => 0,
            Self::Pawn => 1,
            Self::Lance => 3,
            Self::Knight => 4,
            Self::Silver => 5,
            Self::Gold
            | Self::PromotedSilver
            | Self::PromotedKnight
            | Self::PromotedLance
            | Self::Tokin => 6,
            Self::Bishop => 8,
            Self::Rook => 10,
            Self::Horse => 11,
            Self::Dragon => 13,
        }
    }
}

/// Concrete Shogi piece value implementing `core::Piece`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ShogiPiece {
    /// Controlling player (`Side::First` = Sente, `Side::Second` = Gote).
    pub side: Side,
    /// Piece kind (base or promoted).
    pub kind: ShogiPieceKind,
}

impl ShogiPiece {
    /// Creates a new Shogi piece.
    #[inline]
    pub const fn new(side: Side, kind: ShogiPieceKind) -> Self {
        Self { side, kind }
    }

    /// Returns the promoted form of this piece if eligible.
    #[inline]
    pub const fn promoted(self) -> Option<Self> {
        match self.kind.promote() {
            Some(kind) => Some(Self {
                side: self.side,
                kind,
            }),
            None => None,
        }
    }

    /// Returns the demoted piece flipped to the capturing player's side.
    #[inline]
    pub const fn captured_by(self, capturer: Side) -> Self {
        Self {
            side: capturer,
            kind: self.kind.demote(),
        }
    }
}

impl Piece for ShogiPiece {
    #[inline]
    fn side(&self) -> Side {
        self.side
    }

    #[inline]
    fn kind_id(&self) -> u8 {
        self.kind.id()
    }

    #[inline]
    fn symbol_unicode(&self) -> &'static str {
        self.kind.unicode_glyph(self.side)
    }

    #[inline]
    fn symbol_ascii(&self) -> char {
        self.kind.ascii_char()
    }

    #[inline]
    fn name(&self) -> &'static str {
        self.kind.name()
    }

    #[inline]
    fn is_promoted(&self) -> bool {
        self.kind.is_promoted()
    }

    #[inline]
    fn material_value(&self) -> u16 {
        self.kind.material_value()
    }
}

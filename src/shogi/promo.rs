//! Static zero-allocation `PromotionChoice` tables for optional and mandatory Shogi promotions.

use crate::core::{PromotionChoice, Side};

use super::piece::ShogiPieceKind;

const fn make_choice(
    kind: ShogiPieceKind,
    side: Side,
    key: char,
    label: &'static str,
) -> PromotionChoice {
    let glyph = kind.unicode_glyph(side);
    PromotionChoice {
        kind_id: kind.id(),
        key,
        label,
        nerd: glyph,
        unicode: glyph,
        ascii: kind.ascii_char(),
    }
}

const OPT_ROOK_SENTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Dragon, Side::First, 'p', "Promote (+R)"),
    make_choice(ShogiPieceKind::Rook, Side::First, 'k', "Keep (R)"),
];
const OPT_ROOK_GOTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Dragon, Side::Second, 'p', "Promote (+R)"),
    make_choice(ShogiPieceKind::Rook, Side::Second, 'k', "Keep (R)"),
];
const OPT_BISHOP_SENTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Horse, Side::First, 'p', "Promote (+B)"),
    make_choice(ShogiPieceKind::Bishop, Side::First, 'k', "Keep (B)"),
];
const OPT_BISHOP_GOTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Horse, Side::Second, 'p', "Promote (+B)"),
    make_choice(ShogiPieceKind::Bishop, Side::Second, 'k', "Keep (B)"),
];
const OPT_SILVER_SENTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedSilver,
        Side::First,
        'p',
        "Promote (+S)",
    ),
    make_choice(ShogiPieceKind::Silver, Side::First, 'k', "Keep (S)"),
];
const OPT_SILVER_GOTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedSilver,
        Side::Second,
        'p',
        "Promote (+S)",
    ),
    make_choice(ShogiPieceKind::Silver, Side::Second, 'k', "Keep (S)"),
];
const OPT_KNIGHT_SENTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedKnight,
        Side::First,
        'p',
        "Promote (+N)",
    ),
    make_choice(ShogiPieceKind::Knight, Side::First, 'k', "Keep (N)"),
];
const OPT_KNIGHT_GOTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedKnight,
        Side::Second,
        'p',
        "Promote (+N)",
    ),
    make_choice(ShogiPieceKind::Knight, Side::Second, 'k', "Keep (N)"),
];
const OPT_LANCE_SENTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedLance,
        Side::First,
        'p',
        "Promote (+L)",
    ),
    make_choice(ShogiPieceKind::Lance, Side::First, 'k', "Keep (L)"),
];
const OPT_LANCE_GOTE: [PromotionChoice; 2] = [
    make_choice(
        ShogiPieceKind::PromotedLance,
        Side::Second,
        'p',
        "Promote (+L)",
    ),
    make_choice(ShogiPieceKind::Lance, Side::Second, 'k', "Keep (L)"),
];
const OPT_PAWN_SENTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Tokin, Side::First, 'p', "Promote (+P)"),
    make_choice(ShogiPieceKind::Pawn, Side::First, 'k', "Keep (P)"),
];
const OPT_PAWN_GOTE: [PromotionChoice; 2] = [
    make_choice(ShogiPieceKind::Tokin, Side::Second, 'p', "Promote (+P)"),
    make_choice(ShogiPieceKind::Pawn, Side::Second, 'k', "Keep (P)"),
];

const MAND_KNIGHT_SENTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::PromotedKnight,
    Side::First,
    'p',
    "Promote (+N)",
)];
const MAND_KNIGHT_GOTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::PromotedKnight,
    Side::Second,
    'p',
    "Promote (+N)",
)];
const MAND_LANCE_SENTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::PromotedLance,
    Side::First,
    'p',
    "Promote (+L)",
)];
const MAND_LANCE_GOTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::PromotedLance,
    Side::Second,
    'p',
    "Promote (+L)",
)];
const MAND_PAWN_SENTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::Tokin,
    Side::First,
    'p',
    "Promote (+P)",
)];
const MAND_PAWN_GOTE: [PromotionChoice; 1] = [make_choice(
    ShogiPieceKind::Tokin,
    Side::Second,
    'p',
    "Promote (+P)",
)];

/// Returns `[Promote, Keep]` choices for an optional promotion of `kind` by `side`.
#[inline]
pub const fn optional_promotion_choices(
    kind: ShogiPieceKind,
    side: Side,
) -> &'static [PromotionChoice] {
    match (kind, side) {
        (ShogiPieceKind::Rook, Side::First) => &OPT_ROOK_SENTE,
        (ShogiPieceKind::Rook, Side::Second) => &OPT_ROOK_GOTE,
        (ShogiPieceKind::Bishop, Side::First) => &OPT_BISHOP_SENTE,
        (ShogiPieceKind::Bishop, Side::Second) => &OPT_BISHOP_GOTE,
        (ShogiPieceKind::Silver, Side::First) => &OPT_SILVER_SENTE,
        (ShogiPieceKind::Silver, Side::Second) => &OPT_SILVER_GOTE,
        (ShogiPieceKind::Knight, Side::First) => &OPT_KNIGHT_SENTE,
        (ShogiPieceKind::Knight, Side::Second) => &OPT_KNIGHT_GOTE,
        (ShogiPieceKind::Lance, Side::First) => &OPT_LANCE_SENTE,
        (ShogiPieceKind::Lance, Side::Second) => &OPT_LANCE_GOTE,
        (ShogiPieceKind::Pawn, Side::First) => &OPT_PAWN_SENTE,
        (ShogiPieceKind::Pawn, Side::Second) => &OPT_PAWN_GOTE,
        _ => &[],
    }
}

/// Returns `[Promote]` only for a mandatory promotion of `kind` by `side`.
#[inline]
pub const fn mandatory_promotion_choices(
    kind: ShogiPieceKind,
    side: Side,
) -> &'static [PromotionChoice] {
    match (kind, side) {
        (ShogiPieceKind::Knight, Side::First) => &MAND_KNIGHT_SENTE,
        (ShogiPieceKind::Knight, Side::Second) => &MAND_KNIGHT_GOTE,
        (ShogiPieceKind::Lance, Side::First) => &MAND_LANCE_SENTE,
        (ShogiPieceKind::Lance, Side::Second) => &MAND_LANCE_GOTE,
        (ShogiPieceKind::Pawn, Side::First) => &MAND_PAWN_SENTE,
        (ShogiPieceKind::Pawn, Side::Second) => &MAND_PAWN_GOTE,
        _ => &[],
    }
}

//! Exact directional Shogi geometry helpers, attack queries, and check detection.

use crate::core::{Coord, Side};

use super::board::ShogiBoard;
use super::piece::ShogiPieceKind;

/// Signed row advance direction for `side` (`-1` for Sente moving up, `+1` for Gote moving down).
#[inline]
pub const fn forward_delta(side: Side) -> i8 {
    match side {
        Side::First => -1,
        Side::Second => 1,
    }
}

/// Returns true if `row` lies inside `side`'s 3-rank opponent promotion zone.
#[inline]
pub const fn in_promotion_zone(side: Side, row: u8) -> bool {
    match side {
        Side::First => row <= 2,
        Side::Second => row >= 6,
    }
}

/// Returns the final rank for `side` (`0` for Sente, `8` for Gote).
#[inline]
pub const fn last_rank(side: Side) -> u8 {
    match side {
        Side::First => 0,
        Side::Second => 8,
    }
}

/// Returns true if an unpromoted `kind` of `side` has zero future legal moves on `row`.
#[inline]
pub const fn is_dead_rank(side: Side, kind: ShogiPieceKind, row: u8) -> bool {
    match (kind, side) {
        (ShogiPieceKind::Pawn | ShogiPieceKind::Lance, Side::First) => row == 0,
        (ShogiPieceKind::Pawn | ShogiPieceKind::Lance, Side::Second) => row == 8,
        (ShogiPieceKind::Knight, Side::First) => row <= 1,
        (ShogiPieceKind::Knight, Side::Second) => row >= 7,
        _ => false,
    }
}

/// Returns true if `target` is attacked by at least one piece belonging to `by_side`.
pub fn is_square_attacked(board: &ShogiBoard, target: Coord, by_side: Side) -> bool {
    let geom = board.geometry();
    let atk_fwd = forward_delta(by_side);
    let back = -atk_fwd;

    if let Some(src) = geom.step(target, back, 0) {
        if let Some(p) = board.get(src) {
            if p.side == by_side
                && matches!(
                    p.kind,
                    ShogiPieceKind::Pawn
                        | ShogiPieceKind::Silver
                        | ShogiPieceKind::Lance
                        | ShogiPieceKind::Rook
                        | ShogiPieceKind::Dragon
                        | ShogiPieceKind::Horse
                        | ShogiPieceKind::King
                        | ShogiPieceKind::Gold
                        | ShogiPieceKind::PromotedSilver
                        | ShogiPieceKind::PromotedKnight
                        | ShogiPieceKind::PromotedLance
                        | ShogiPieceKind::Tokin
                )
            {
                return true;
            }
        }
    }

    for dc in [-1i8, 1i8] {
        if let Some(src) = geom.step(target, back * 2, dc) {
            if let Some(p) = board.get(src) {
                if p.side == by_side && p.kind == ShogiPieceKind::Knight {
                    return true;
                }
            }
        }
    }

    for dc in [-1i8, 1i8] {
        if let Some(src) = geom.step(target, back, dc) {
            if let Some(p) = board.get(src) {
                if p.side == by_side
                    && (p.kind.moves_like_gold()
                        || matches!(
                            p.kind,
                            ShogiPieceKind::King
                                | ShogiPieceKind::Silver
                                | ShogiPieceKind::Bishop
                                | ShogiPieceKind::Horse
                                | ShogiPieceKind::Dragon
                        ))
                {
                    return true;
                }
            }
        }
    }

    for dc in [-1i8, 1i8] {
        if let Some(src) = geom.step(target, atk_fwd, dc) {
            if let Some(p) = board.get(src) {
                if p.side == by_side
                    && matches!(
                        p.kind,
                        ShogiPieceKind::King
                            | ShogiPieceKind::Silver
                            | ShogiPieceKind::Bishop
                            | ShogiPieceKind::Horse
                            | ShogiPieceKind::Dragon
                    )
                {
                    return true;
                }
            }
        }
    }

    for (dr, dc) in [(0i8, -1i8), (0i8, 1i8), (atk_fwd, 0i8)] {
        if let Some(src) = geom.step(target, dr, dc) {
            if let Some(p) = board.get(src) {
                if p.side == by_side
                    && (p.kind.moves_like_gold()
                        || matches!(
                            p.kind,
                            ShogiPieceKind::King
                                | ShogiPieceKind::Rook
                                | ShogiPieceKind::Dragon
                                | ShogiPieceKind::Horse
                        ))
                {
                    return true;
                }
            }
        }
    }

    for (dr, dc) in [(-1i8, 0i8), (1i8, 0i8), (0i8, -1i8), (0i8, 1i8)] {
        let allows_lance = dr == back && dc == 0;
        let mut cur = target;
        while let Some(next) = geom.step(cur, dr, dc) {
            cur = next;
            if let Some(p) = board.get(cur) {
                if p.side == by_side
                    && (matches!(p.kind, ShogiPieceKind::Rook | ShogiPieceKind::Dragon)
                        || (allows_lance && p.kind == ShogiPieceKind::Lance))
                {
                    return true;
                }
                break;
            }
        }
    }

    for (dr, dc) in [(-1i8, -1i8), (-1i8, 1i8), (1i8, -1i8), (1i8, 1i8)] {
        let mut cur = target;
        while let Some(next) = geom.step(cur, dr, dc) {
            cur = next;
            if let Some(p) = board.get(cur) {
                if p.side == by_side
                    && matches!(p.kind, ShogiPieceKind::Bishop | ShogiPieceKind::Horse)
                {
                    return true;
                }
                break;
            }
        }
    }

    false
}

/// Returns true if `side`'s king is currently under attack by `side.opponent()`.
#[inline]
pub fn in_check(board: &ShogiBoard, side: Side) -> bool {
    match board.king_coord(side) {
        Some(king_sq) => is_square_attacked(board, king_sq, side.opponent()),
        None => false,
    }
}

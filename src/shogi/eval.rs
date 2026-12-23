//! Zero-allocation Shogi-aware static evaluator covering material, hands, promotion, and king safety.

use crate::core::Side;

use super::attacks::{forward_delta, is_square_attacked};
use super::board::{ShogiBoard, SHOGI_GEOMETRY};
use super::piece::{HandPieceKind, ShogiPieceKind};

const FILE_CENTER_BONUS: [i32; 9] = [0, 4, 8, 12, 16, 12, 8, 4, 0];

const KING_RING_DELTAS: [(i8, i8); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

/// Returns centipawn value of an on-board Shogi piece.
#[inline]
pub const fn board_piece_cp(kind: ShogiPieceKind) -> i32 {
    match kind {
        ShogiPieceKind::King => 0,
        ShogiPieceKind::Pawn => 100,
        ShogiPieceKind::Lance => 340,
        ShogiPieceKind::Knight => 400,
        ShogiPieceKind::Silver => 540,
        ShogiPieceKind::Gold => 620,
        ShogiPieceKind::Bishop => 860,
        ShogiPieceKind::Rook => 1020,
        ShogiPieceKind::PromotedLance => 610,
        ShogiPieceKind::PromotedKnight => 620,
        ShogiPieceKind::PromotedSilver => 640,
        ShogiPieceKind::Tokin => 660,
        ShogiPieceKind::Horse => 1160,
        ShogiPieceKind::Dragon => 1360,
    }
}

/// Returns centipawn value of a piece held in hand (includes drop liquidity bonus).
#[inline]
pub const fn hand_piece_cp(kind: HandPieceKind) -> i32 {
    match kind {
        HandPieceKind::Pawn => 115,
        HandPieceKind::Lance => 365,
        HandPieceKind::Knight => 425,
        HandPieceKind::Silver => 575,
        HandPieceKind::Gold => 665,
        HandPieceKind::Bishop => 910,
        HandPieceKind::Rook => 1080,
    }
}

/// Evaluates `board` in centipawns from `board.side_to_move()`'s perspective with zero allocation.
pub fn evaluate(board: &ShogiBoard) -> i32 {
    let mut score = 0i32;
    let mut hand_power = [0i32; 2];

    for side in [Side::First, Side::Second] {
        let sign = if side == Side::First { 1 } else { -1 };
        let mut hsum = 0i32;
        for hk in HandPieceKind::ALL {
            let cnt = board.hand_count(side, hk) as i32;
            if cnt > 0 {
                let val = cnt * hand_piece_cp(hk);
                hsum += val;
            }
        }
        hand_power[side.index()] = hsum;
        score += sign * hsum;
    }

    for sq in 0..81usize {
        let Some(piece) = board.get_index(sq) else {
            continue;
        };
        let row = (sq / 9) as u8;
        let col = (sq % 9) as u8;
        let sign = if piece.side == Side::First { 1 } else { -1 };
        let advance = match piece.side {
            Side::First => (8 - row) as i32,
            Side::Second => row as i32,
        };
        let center = FILE_CENTER_BONUS[col as usize];

        let mut val = board_piece_cp(piece.kind);
        val += positional_bonus(board, piece.side, piece.kind, advance, col, center);
        score += sign * val;
    }

    score += king_safety(board, Side::First, hand_power[Side::Second.index()]);
    score -= king_safety(board, Side::Second, hand_power[Side::First.index()]);

    if board.side_to_move() == Side::First {
        score
    } else {
        -score
    }
}

#[inline]
fn positional_bonus(
    board: &ShogiBoard,
    side: Side,
    kind: ShogiPieceKind,
    advance: i32,
    col: u8,
    center: i32,
) -> i32 {
    match kind {
        ShogiPieceKind::King => {
            let back_bonus = match advance {
                0 => 24,
                1 => 16,
                2 => -6,
                _ => -28 - (advance - 2) * 8,
            };
            let castle_file = match col {
                1 | 2 | 6 | 7 => 18,
                3 | 5 => 8,
                4 => 0,
                _ => -10,
            };
            back_bonus + castle_file
        }
        ShogiPieceKind::Pawn => {
            let adv = (advance - 2).max(0) * 14;
            let zone_bonus = if advance >= 5 { 24 } else { 0 };
            adv + zone_bonus + (center / 4)
        }
        ShogiPieceKind::Lance => (advance * 6) + if advance >= 5 { 18 } else { 0 },
        ShogiPieceKind::Knight => {
            let adv = (advance - 1).max(0) * 12;
            let edge_pen = if col == 0 || col == 8 { -12 } else { 8 };
            adv + edge_pen
        }
        ShogiPieceKind::Silver => (advance * 11) + center,
        ShogiPieceKind::Gold => {
            let rank_val = match advance {
                0..=2 => 10 + advance * 6,
                3..=6 => 22 + (advance - 3) * 8,
                _ => 36,
            };
            rank_val + center
        }
        ShogiPieceKind::PromotedSilver
        | ShogiPieceKind::PromotedKnight
        | ShogiPieceKind::PromotedLance
        | ShogiPieceKind::Tokin => {
            let target_bonus = match advance {
                5..=7 => 48,
                4 | 8 => 30,
                _ => 12,
            };
            target_bonus + center
        }
        ShogiPieceKind::Bishop => (advance * 9) + center,
        ShogiPieceKind::Horse => {
            let camp = if advance >= 5 { 40 } else { 18 };
            camp + center * 2
        }
        ShogiPieceKind::Rook => {
            let open_file = if board.unpromoted_pawn_count(side, col) == 0 {
                28
            } else {
                0
            };
            let camp = if advance >= 5 { 34 } else { advance * 5 };
            open_file + camp + (center / 2)
        }
        ShogiPieceKind::Dragon => {
            let open_file = if board.unpromoted_pawn_count(side, col) == 0 {
                24
            } else {
                0
            };
            let camp = if advance >= 5 { 55 } else { 22 };
            open_file + camp + center
        }
    }
}

fn king_safety(board: &ShogiBoard, side: Side, opp_hand_power: i32) -> i32 {
    let Some(king_sq) = board.king_coord(side) else {
        return 0;
    };
    let opp = side.opponent();
    let mut defenders = 0i32;
    let mut attacked_ring = 0i32;

    for (dr, dc) in KING_RING_DELTAS {
        let Some(sq) = SHOGI_GEOMETRY.step(king_sq, dr, dc) else {
            continue;
        };
        if let Some(p) = board.get(sq) {
            if p.side == side {
                if p.kind.moves_like_gold() || p.kind == ShogiPieceKind::Silver {
                    defenders += 2;
                } else if p.kind == ShogiPieceKind::Pawn {
                    defenders += 1;
                }
            }
        }
        if is_square_attacked(board, sq, opp) {
            attacked_ring += 1;
        }
    }

    let shelter = defenders.min(7) * 16;
    let mut danger = attacked_ring * 32;

    if let Some(head) = SHOGI_GEOMETRY.step(king_sq, forward_delta(side), 0) {
        if board.get(head).is_none() && opp_hand_power >= 500 {
            danger += 24;
            if is_square_attacked(board, head, opp) {
                danger += 35;
            }
        }
    }

    shelter - danger
}

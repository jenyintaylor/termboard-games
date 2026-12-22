//! Attack detection and material analysis queries over `ChessBoard`.

use crate::core::{Action, Coord, Side};

use super::board::{ChessBoard, CHESS_GEOMETRY};
use super::piece::ChessPieceKind;

/// Returns true if `sq` is attacked by any piece belonging to `by_side`.
pub fn is_square_attacked(board: &ChessBoard, sq: Coord, by_side: Side) -> bool {
    let pawn_row = match by_side {
        Side::First => sq.row as i8 + 1,
        Side::Second => sq.row as i8 - 1,
    };
    if (0..8).contains(&pawn_row) {
        for dc in [-1i8, 1i8] {
            let pc = sq.col as i8 + dc;
            if (0..8).contains(&pc) {
                if let Some(p) = board.get(Coord::new(pawn_row as u8, pc as u8)) {
                    if p.side == by_side && p.kind == ChessPieceKind::Pawn {
                        return true;
                    }
                }
            }
        }
    }

    const KNIGHT_OFFSETS: [(i8, i8); 8] = [
        (-2, -1),
        (-2, 1),
        (-1, -2),
        (-1, 2),
        (1, -2),
        (1, 2),
        (2, -1),
        (2, 1),
    ];
    for (dr, dc) in KNIGHT_OFFSETS {
        if let Some(nc) = CHESS_GEOMETRY.step(sq, dr, dc) {
            if let Some(p) = board.get(nc) {
                if p.side == by_side && p.kind == ChessPieceKind::Knight {
                    return true;
                }
            }
        }
    }

    const KING_OFFSETS: [(i8, i8); 8] = [
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, -1),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
    ];
    for (dr, dc) in KING_OFFSETS {
        if let Some(kc) = CHESS_GEOMETRY.step(sq, dr, dc) {
            if let Some(p) = board.get(kc) {
                if p.side == by_side && p.kind == ChessPieceKind::King {
                    return true;
                }
            }
        }
    }

    const ORTHO_DIRS: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    for (dr, dc) in ORTHO_DIRS {
        let mut cur = sq;
        while let Some(next) = CHESS_GEOMETRY.step(cur, dr, dc) {
            if let Some(p) = board.get(next) {
                if p.side == by_side
                    && matches!(p.kind, ChessPieceKind::Rook | ChessPieceKind::Queen)
                {
                    return true;
                }
                break;
            }
            cur = next;
        }
    }

    const DIAG_DIRS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
    for (dr, dc) in DIAG_DIRS {
        let mut cur = sq;
        while let Some(next) = CHESS_GEOMETRY.step(cur, dr, dc) {
            if let Some(p) = board.get(next) {
                if p.side == by_side
                    && matches!(p.kind, ChessPieceKind::Bishop | ChessPieceKind::Queen)
                {
                    return true;
                }
                break;
            }
            cur = next;
        }
    }

    false
}

/// Returns true if `side` holds at least one knight, bishop, rook, or queen.
pub fn has_non_pawn_material(board: &ChessBoard, side: Side) -> bool {
    for (_, p) in board.grid().iter_occupied() {
        if p.side == side && !matches!(p.kind, ChessPieceKind::Pawn | ChessPieceKind::King) {
            return true;
        }
    }
    false
}

/// Returns true if neither side possesses sufficient mating material.
pub fn is_insufficient_material(board: &ChessBoard) -> bool {
    let mut minor_count = 0u8;
    let mut bishop_colors = [0u8; 2];
    for (coord, p) in board.grid().iter_occupied() {
        match p.kind {
            ChessPieceKind::King => {}
            ChessPieceKind::Pawn | ChessPieceKind::Rook | ChessPieceKind::Queen => {
                return false;
            }
            ChessPieceKind::Knight => {
                minor_count += 1;
            }
            ChessPieceKind::Bishop => {
                minor_count += 1;
                bishop_colors[((coord.row as usize) + (coord.col as usize)) & 1] += 1;
            }
        }
    }
    if minor_count <= 1 {
        return true;
    }
    let total_bishops = bishop_colors[0] + bishop_colors[1];
    total_bishops == minor_count && (bishop_colors[0] == 0 || bishop_colors[1] == 0)
}

/// Computes signed material balance (White minus Black) in standard chess points.
pub fn material_delta(board: &ChessBoard) -> i32 {
    let mut delta = 0i32;
    for (_, p) in board.grid().iter_occupied() {
        let pts = p.kind.material_points();
        match p.side {
            Side::First => delta += pts,
            Side::Second => delta -= pts,
        }
    }
    delta
}

/// Returns true if the active side has at least one strictly legal en passant capture onto `ep`.
pub fn has_legal_en_passant(board: &ChessBoard, ep: Coord) -> bool {
    let mover = board.side_to_move();
    let from_row = match mover {
        Side::First => 3u8,
        Side::Second => 4u8,
    };
    let expected_ep_row = match mover {
        Side::First => 2u8,
        Side::Second => 5u8,
    };
    if ep.row != expected_ep_row || board.get(ep).is_some() {
        return false;
    }
    let Some(victim) = board.get(Coord::new(from_row, ep.col)) else {
        return false;
    };
    if victim.side != mover.opponent() || victim.kind != ChessPieceKind::Pawn {
        return false;
    }
    for dc in [-1i8, 1i8] {
        let fc = ep.col as i8 + dc;
        if !(0..8).contains(&fc) {
            continue;
        }
        let from = Coord::new(from_row, fc as u8);
        if let Some(p) = board.get(from) {
            if p.side == mover && p.kind == ChessPieceKind::Pawn {
                let mut probe = *board;
                let act = Action::Move {
                    from,
                    to: ep,
                    promotion: None,
                };
                if probe.make_move(act).is_some() && !probe.in_check(mover) {
                    return true;
                }
            }
        }
    }
    false
}

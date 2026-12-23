//! Zero-allocation legal Shogi move and drop generator enforcing promotions, Nifu, and Uchifuzume.

use crate::core::{Action, ActionList, Coord, Side, MAX_GAME_ACTIONS};

use super::attacks::{forward_delta, in_check, in_promotion_zone, is_dead_rank};
use super::board::{ShogiBoard, SHOGI_GEOMETRY};
use super::piece::{HandPieceKind, ShogiPiece, ShogiPieceKind};

const KING_DELTAS: [(i8, i8); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

const ORTHO_DIRS: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const DIAG_DIRS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];

/// Generates all strictly legal Shogi board moves and hand drops into `out` without allocating.
pub fn generate_legal_actions(board: &mut ShogiBoard, out: &mut ActionList<MAX_GAME_ACTIONS>) {
    out.clear();
    generate_legal_board_moves(board, false, out);
    generate_legal_drops(board, out);
}

/// Non-mutating wrapper generating all strictly legal Shogi actions into `out`.
pub fn generate_legal_actions_ref(board: &ShogiBoard, out: &mut ActionList<MAX_GAME_ACTIONS>) {
    let mut copy = *board;
    generate_legal_actions(&mut copy, out);
}

/// Generates legal tactical actions (captures and promotions; all evasions when in check).
pub fn generate_legal_tactical_moves(
    board: &mut ShogiBoard,
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    out.clear();
    let us = board.side_to_move();
    if in_check(board, us) {
        generate_legal_board_moves(board, false, out);
        generate_legal_drops(board, out);
    } else {
        generate_legal_board_moves(board, true, out);
    }
}

/// Returns true if the active side has at least one strictly legal board move or drop.
pub fn has_any_legal_action(board: &mut ShogiBoard) -> bool {
    let mut tmp = ActionList::<MAX_GAME_ACTIONS>::new();
    generate_legal_actions(board, &mut tmp);
    !tmp.is_empty()
}

fn generate_legal_board_moves(
    board: &mut ShogiBoard,
    tactical_only: bool,
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    let us = board.side_to_move();
    let f = forward_delta(us);

    for sq in 0..81usize {
        let Some(piece) = board.get_index(sq) else {
            continue;
        };
        if piece.side != us {
            continue;
        }
        let from = Coord::new((sq / 9) as u8, (sq % 9) as u8);
        match piece.kind {
            ShogiPieceKind::King => {
                for (dr, dc) in KING_DELTAS {
                    try_step_move(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Gold
            | ShogiPieceKind::PromotedSilver
            | ShogiPieceKind::PromotedKnight
            | ShogiPieceKind::PromotedLance
            | ShogiPieceKind::Tokin => {
                let deltas = [(f, -1), (f, 0), (f, 1), (0, -1), (0, 1), (-f, 0)];
                for (dr, dc) in deltas {
                    try_step_move(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Silver => {
                let deltas = [(f, -1), (f, 0), (f, 1), (-f, -1), (-f, 1)];
                for (dr, dc) in deltas {
                    try_step_move(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Knight => {
                for dc in [-1i8, 1i8] {
                    try_step_move(board, from, piece, f * 2, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Pawn => {
                try_step_move(board, from, piece, f, 0, tactical_only, out);
            }
            ShogiPieceKind::Lance => {
                try_ray_moves(board, from, piece, f, 0, tactical_only, out);
            }
            ShogiPieceKind::Rook => {
                for (dr, dc) in ORTHO_DIRS {
                    try_ray_moves(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Bishop => {
                for (dr, dc) in DIAG_DIRS {
                    try_ray_moves(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Dragon => {
                for (dr, dc) in ORTHO_DIRS {
                    try_ray_moves(board, from, piece, dr, dc, tactical_only, out);
                }
                for (dr, dc) in DIAG_DIRS {
                    try_step_move(board, from, piece, dr, dc, tactical_only, out);
                }
            }
            ShogiPieceKind::Horse => {
                for (dr, dc) in DIAG_DIRS {
                    try_ray_moves(board, from, piece, dr, dc, tactical_only, out);
                }
                for (dr, dc) in ORTHO_DIRS {
                    try_step_move(board, from, piece, dr, dc, tactical_only, out);
                }
            }
        }
    }
}

#[inline]
fn try_step_move(
    board: &mut ShogiBoard,
    from: Coord,
    piece: ShogiPiece,
    dr: i8,
    dc: i8,
    tactical_only: bool,
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    let Some(to) = SHOGI_GEOMETRY.step(from, dr, dc) else {
        return;
    };
    if let Some(target) = board.get(to) {
        if target.side == piece.side {
            return;
        }
    }
    emit_if_legal_board_move(board, from, to, piece, tactical_only, out);
}

fn try_ray_moves(
    board: &mut ShogiBoard,
    from: Coord,
    piece: ShogiPiece,
    dr: i8,
    dc: i8,
    tactical_only: bool,
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    let mut cur = from;
    while let Some(to) = SHOGI_GEOMETRY.step(cur, dr, dc) {
        cur = to;
        if let Some(target) = board.get(to) {
            if target.side != piece.side {
                emit_if_legal_board_move(board, from, to, piece, tactical_only, out);
            }
            break;
        }
        emit_if_legal_board_move(board, from, to, piece, tactical_only, out);
    }
}

fn emit_if_legal_board_move(
    board: &mut ShogiBoard,
    from: Coord,
    to: Coord,
    piece: ShogiPiece,
    tactical_only: bool,
    out: &mut ActionList<MAX_GAME_ACTIONS>,
) {
    let us = piece.side;
    let is_capture = board.get(to).is_some();
    let can_prom = piece.kind.can_promote()
        && (in_promotion_zone(us, from.row) || in_promotion_zone(us, to.row));

    if tactical_only && !is_capture && !can_prom {
        return;
    }

    let probe = Action::Move {
        from,
        to,
        promotion: None,
    };
    let Some(undo) = board.make_move(probe) else {
        return;
    };
    let legal = !in_check(board, us);
    board.unmake_move(undo);

    if !legal {
        return;
    }

    if can_prom {
        let prom_id = piece.kind.promote().map(ShogiPieceKind::id);
        out.push(Action::Move {
            from,
            to,
            promotion: prom_id,
        });
        let must_prom = is_dead_rank(us, piece.kind, to.row);
        if !must_prom && (!tactical_only || is_capture) {
            out.push(Action::Move {
                from,
                to,
                promotion: None,
            });
        }
    } else if !tactical_only || is_capture {
        out.push(Action::Move {
            from,
            to,
            promotion: None,
        });
    }
}

fn generate_legal_drops(board: &mut ShogiBoard, out: &mut ActionList<MAX_GAME_ACTIONS>) {
    let us = board.side_to_move();
    if !board.has_any_hand_piece(us) {
        return;
    }
    let currently_in_check = in_check(board, us);
    let opp_king = board.king_coord(us.opponent());
    let pawn_check_sq = opp_king.and_then(|k| SHOGI_GEOMETRY.step(k, -forward_delta(us), 0));

    for hk in HandPieceKind::ALL {
        if board.hand_count(us, hk) == 0 {
            continue;
        }
        let kind = hk.to_piece_kind();
        for row in 0..9u8 {
            if is_dead_rank(us, kind, row) {
                continue;
            }
            for col in 0..9u8 {
                if kind == ShogiPieceKind::Pawn && board.unpromoted_pawn_count(us, col) > 0 {
                    continue;
                }
                let to = Coord::new(row, col);
                if board.get(to).is_some() {
                    continue;
                }
                let action = Action::Drop {
                    piece_kind: kind.id(),
                    to,
                };
                if currently_in_check {
                    let Some(undo) = board.make_move(action) else {
                        continue;
                    };
                    let resolves = !in_check(board, us);
                    board.unmake_move(undo);
                    if !resolves {
                        continue;
                    }
                }
                if kind == ShogiPieceKind::Pawn
                    && Some(to) == pawn_check_sq
                    && is_uchifuzume(board, to)
                {
                    continue;
                }
                out.push(action);
            }
        }
    }
}

/// Returns true if dropping an unpromoted pawn on `drop_sq` delivers immediate illegal checkmate.
pub fn is_uchifuzume(board: &mut ShogiBoard, drop_sq: Coord) -> bool {
    let drop_action = Action::Drop {
        piece_kind: ShogiPieceKind::Pawn.id(),
        to: drop_sq,
    };
    let Some(drop_undo) = board.make_move(drop_action) else {
        return false;
    };
    let defender = board.side_to_move();
    let escaped = defender_can_escape_adjacent_pawn_check(board, defender, drop_sq);
    board.unmake_move(drop_undo);
    !escaped
}

fn defender_can_escape_adjacent_pawn_check(
    board: &mut ShogiBoard,
    defender: Side,
    pawn_sq: Coord,
) -> bool {
    if let Some(king_sq) = board.king_coord(defender) {
        for (dr, dc) in KING_DELTAS {
            let Some(target) = SHOGI_GEOMETRY.step(king_sq, dr, dc) else {
                continue;
            };
            if let Some(occ) = board.get(target) {
                if occ.side == defender {
                    continue;
                }
            }
            let mv = Action::Move {
                from: king_sq,
                to: target,
                promotion: None,
            };
            if let Some(undo) = board.make_move(mv) {
                let safe = !in_check(board, defender);
                board.unmake_move(undo);
                if safe {
                    return true;
                }
            }
        }
    }

    for sq in 0..81usize {
        let Some(piece) = board.get_index(sq) else {
            continue;
        };
        if piece.side != defender || piece.kind == ShogiPieceKind::King {
            continue;
        }
        let from = Coord::new((sq / 9) as u8, (sq % 9) as u8);
        if !piece_pseudo_reaches(board, from, piece, pawn_sq) {
            continue;
        }
        let mv = Action::Move {
            from,
            to: pawn_sq,
            promotion: None,
        };
        if let Some(undo) = board.make_move(mv) {
            let safe = !in_check(board, defender);
            board.unmake_move(undo);
            if safe {
                return true;
            }
        }
    }

    false
}

fn piece_pseudo_reaches(board: &ShogiBoard, from: Coord, piece: ShogiPiece, target: Coord) -> bool {
    let dr = target.row as i8 - from.row as i8;
    let dc = target.col as i8 - from.col as i8;
    let f = forward_delta(piece.side);

    match piece.kind {
        ShogiPieceKind::King => dr.abs() <= 1 && dc.abs() <= 1 && (dr != 0 || dc != 0),
        ShogiPieceKind::Pawn => dr == f && dc == 0,
        ShogiPieceKind::Knight => dr == f * 2 && dc.abs() == 1,
        ShogiPieceKind::Gold
        | ShogiPieceKind::PromotedSilver
        | ShogiPieceKind::PromotedKnight
        | ShogiPieceKind::PromotedLance
        | ShogiPieceKind::Tokin => {
            (dr == f && dc.abs() <= 1) || (dr == 0 && dc.abs() == 1) || (dr == -f && dc == 0)
        }
        ShogiPieceKind::Silver => (dr == f && dc.abs() <= 1) || (dr == -f && dc.abs() == 1),
        ShogiPieceKind::Lance => dc == 0 && dr.signum() == f && ray_clear(board, from, target),
        ShogiPieceKind::Rook => (dr == 0 || dc == 0) && ray_clear(board, from, target),
        ShogiPieceKind::Bishop => dr.abs() == dc.abs() && ray_clear(board, from, target),
        ShogiPieceKind::Dragon => {
            (dr.abs() <= 1 && dc.abs() <= 1)
                || ((dr == 0 || dc == 0) && ray_clear(board, from, target))
        }
        ShogiPieceKind::Horse => {
            (dr.abs() <= 1 && dc.abs() <= 1)
                || (dr.abs() == dc.abs() && ray_clear(board, from, target))
        }
    }
}

fn ray_clear(board: &ShogiBoard, from: Coord, target: Coord) -> bool {
    let step_r = (target.row as i8 - from.row as i8).signum();
    let step_c = (target.col as i8 - from.col as i8).signum();
    let mut cur = from;
    while let Some(next) = SHOGI_GEOMETRY.step(cur, step_r, step_c) {
        if next == target {
            return true;
        }
        if board.get(next).is_some() {
            return false;
        }
        cur = next;
    }
    false
}

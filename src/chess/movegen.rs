//! Zero-allocation legal and capture move generation plus exact Perft traversal.

use crate::core::{Action, ActionList, Coord, Side};

use super::board::{ChessBoard, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ, CHESS_GEOMETRY};
use super::piece::ChessPieceKind;

const PROMO_KINDS: [u8; 4] = [
    ChessPieceKind::Queen as u8,
    ChessPieceKind::Rook as u8,
    ChessPieceKind::Bishop as u8,
    ChessPieceKind::Knight as u8,
];

fn push_pawn_moves(
    board: &ChessBoard,
    from: Coord,
    side: Side,
    captures_only: bool,
    out: &mut ActionList<256>,
) {
    let (dir, start_row, promo_row): (i8, u8, u8) = match side {
        Side::First => (-1, 6, 0),
        Side::Second => (1, 1, 7),
    };

    if let Some(one_step) = CHESS_GEOMETRY.step(from, dir, 0) {
        if board.get(one_step).is_none() {
            if one_step.row == promo_row {
                if captures_only {
                    out.push(Action::Move {
                        from,
                        to: one_step,
                        promotion: Some(ChessPieceKind::Queen as u8),
                    });
                } else {
                    for kind in PROMO_KINDS {
                        out.push(Action::Move {
                            from,
                            to: one_step,
                            promotion: Some(kind),
                        });
                    }
                }
            } else if !captures_only {
                out.push(Action::Move {
                    from,
                    to: one_step,
                    promotion: None,
                });
                if from.row == start_row {
                    if let Some(two_step) = CHESS_GEOMETRY.step(one_step, dir, 0) {
                        if board.get(two_step).is_none() {
                            out.push(Action::Move {
                                from,
                                to: two_step,
                                promotion: None,
                            });
                        }
                    }
                }
            }
        }
    }

    for dc in [-1i8, 1i8] {
        if let Some(target) = CHESS_GEOMETRY.step(from, dir, dc) {
            let is_capture = board.get(target).is_some_and(|p| p.side != side);
            let is_ep = board.en_passant() == Some(target);
            if is_capture || is_ep {
                if target.row == promo_row {
                    if captures_only {
                        out.push(Action::Move {
                            from,
                            to: target,
                            promotion: Some(ChessPieceKind::Queen as u8),
                        });
                    } else {
                        for kind in PROMO_KINDS {
                            out.push(Action::Move {
                                from,
                                to: target,
                                promotion: Some(kind),
                            });
                        }
                    }
                } else {
                    out.push(Action::Move {
                        from,
                        to: target,
                        promotion: None,
                    });
                }
            }
        }
    }
}

fn push_step_moves(
    board: &ChessBoard,
    from: Coord,
    side: Side,
    offsets: &[(i8, i8)],
    captures_only: bool,
    out: &mut ActionList<256>,
) {
    for &(dr, dc) in offsets {
        if let Some(to) = CHESS_GEOMETRY.step(from, dr, dc) {
            match board.get(to) {
                None => {
                    if !captures_only {
                        out.push(Action::Move {
                            from,
                            to,
                            promotion: None,
                        });
                    }
                }
                Some(occ) if occ.side != side => {
                    out.push(Action::Move {
                        from,
                        to,
                        promotion: None,
                    });
                }
                Some(_) => {}
            }
        }
    }
}

fn push_slider_moves(
    board: &ChessBoard,
    from: Coord,
    side: Side,
    dirs: &[(i8, i8)],
    captures_only: bool,
    out: &mut ActionList<256>,
) {
    for &(dr, dc) in dirs {
        let mut cur = from;
        while let Some(to) = CHESS_GEOMETRY.step(cur, dr, dc) {
            match board.get(to) {
                None => {
                    if !captures_only {
                        out.push(Action::Move {
                            from,
                            to,
                            promotion: None,
                        });
                    }
                    cur = to;
                }
                Some(occ) => {
                    if occ.side != side {
                        out.push(Action::Move {
                            from,
                            to,
                            promotion: None,
                        });
                    }
                    break;
                }
            }
        }
    }
}

fn push_castling_moves(board: &ChessBoard, from: Coord, side: Side, out: &mut ActionList<256>) {
    let (home_row, ks_bit, qs_bit) = match side {
        Side::First => (7u8, CASTLE_WK, CASTLE_WQ),
        Side::Second => (0u8, CASTLE_BK, CASTLE_BQ),
    };
    if from != Coord::new(home_row, 4) {
        return;
    }
    let rights = board.castling_rights();
    let enemy = side.opponent();
    if board.is_square_attacked(from, enemy) {
        return;
    }

    if (rights & ks_bit) != 0
        && board.get(Coord::new(home_row, 5)).is_none()
        && board.get(Coord::new(home_row, 6)).is_none()
        && board
            .get(Coord::new(home_row, 7))
            .is_some_and(|p| p.side == side && p.kind == ChessPieceKind::Rook)
        && !board.is_square_attacked(Coord::new(home_row, 5), enemy)
        && !board.is_square_attacked(Coord::new(home_row, 6), enemy)
    {
        out.push(Action::Move {
            from,
            to: Coord::new(home_row, 6),
            promotion: None,
        });
    }

    if (rights & qs_bit) != 0
        && board.get(Coord::new(home_row, 3)).is_none()
        && board.get(Coord::new(home_row, 2)).is_none()
        && board.get(Coord::new(home_row, 1)).is_none()
        && board
            .get(Coord::new(home_row, 0))
            .is_some_and(|p| p.side == side && p.kind == ChessPieceKind::Rook)
        && !board.is_square_attacked(Coord::new(home_row, 3), enemy)
        && !board.is_square_attacked(Coord::new(home_row, 2), enemy)
    {
        out.push(Action::Move {
            from,
            to: Coord::new(home_row, 2),
            promotion: None,
        });
    }
}

fn generate_pseudo_moves(board: &ChessBoard, captures_only: bool, out: &mut ActionList<256>) {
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
    const ORTHO_DIRS: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    const DIAG_DIRS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
    const ALL_DIRS: [(i8, i8); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (-1, 1),
        (1, -1),
        (1, 1),
    ];

    out.clear();
    let side = board.side_to_move();
    for idx in 0..64usize {
        let Some(piece) = board.get_index(idx) else {
            continue;
        };
        if piece.side != side {
            continue;
        }
        let from = Coord::new((idx / 8) as u8, (idx % 8) as u8);
        match piece.kind {
            ChessPieceKind::Pawn => push_pawn_moves(board, from, side, captures_only, out),
            ChessPieceKind::Knight => {
                push_step_moves(board, from, side, &KNIGHT_OFFSETS, captures_only, out)
            }
            ChessPieceKind::Bishop => {
                push_slider_moves(board, from, side, &DIAG_DIRS, captures_only, out)
            }
            ChessPieceKind::Rook => {
                push_slider_moves(board, from, side, &ORTHO_DIRS, captures_only, out)
            }
            ChessPieceKind::Queen => {
                push_slider_moves(board, from, side, &ALL_DIRS, captures_only, out)
            }
            ChessPieceKind::King => {
                push_step_moves(board, from, side, &KING_OFFSETS, captures_only, out);
                if !captures_only {
                    push_castling_moves(board, from, side, out);
                }
            }
        }
    }
}

/// Generates all strictly legal moves into `out` using zero heap allocation.
pub fn generate_legal_moves(board: &mut ChessBoard, out: &mut ActionList<256>) {
    let mut pseudo = ActionList::<256>::new();
    generate_pseudo_moves(board, false, &mut pseudo);
    out.clear();
    let mover = board.side_to_move();
    for action in pseudo.iter() {
        if let Some(undo) = board.make_move(action) {
            let king_safe = !board.in_check(mover);
            board.unmake_move(action, undo);
            if king_safe {
                out.push(action);
            }
        }
    }
}

/// Generates all strictly legal moves from an immutable board reference via stack copy.
pub fn generate_legal_moves_ref(board: &ChessBoard, out: &mut ActionList<256>) {
    let mut scratch = *board;
    generate_legal_moves(&mut scratch, out);
}

/// Generates all strictly legal captures and queen promotions into `out` for quiescence search.
pub fn generate_legal_captures(board: &mut ChessBoard, out: &mut ActionList<256>) {
    let mut pseudo = ActionList::<256>::new();
    generate_pseudo_moves(board, true, &mut pseudo);
    out.clear();
    let mover = board.side_to_move();
    for action in pseudo.iter() {
        if let Some(undo) = board.make_move(action) {
            let king_safe = !board.in_check(mover);
            board.unmake_move(action, undo);
            if king_safe {
                out.push(action);
            }
        }
    }
}

/// Counts exact legal leaf nodes at `depth` plies from `board` with zero heap allocation.
pub fn perft(board: &mut ChessBoard, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut moves = ActionList::<256>::new();
    generate_legal_moves(board, &mut moves);
    if depth == 1 {
        return moves.len() as u64;
    }
    let mut nodes = 0u64;
    for action in moves.iter() {
        if let Some(undo) = board.make_move(action) {
            nodes += perft(board, depth - 1);
            board.unmake_move(action, undo);
        }
    }
    nodes
}

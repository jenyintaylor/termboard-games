//! Fail-closed SFEN parsing/export, USI helpers, and zero-alloc Shogi algebraic notation.

use std::fmt::Write;

use crate::core::{Action, ActionList, Coord, GameError, InlineText, Side, MAX_GAME_ACTIONS};

use super::attacks::{in_check, in_promotion_zone, is_dead_rank};
use super::board::ShogiBoard;
use super::piece::{HandPieceKind, ShogiPiece, ShogiPieceKind, HAND_KIND_COUNT};

/// Standard initial Japanese Shogi position in canonical SFEN format.
pub const START_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

/// Converts a board coordinate into two Shogi ASCII bytes (`1a`..`9i`).
#[inline]
pub const fn coord_to_shogi(coord: Coord) -> [u8; 2] {
    [b'9' - coord.col, b'a' + coord.row]
}

/// Parses a two-character Shogi coordinate (`1a`..`9i`) into a `Coord`.
#[inline]
pub fn shogi_to_coord(text: &str) -> Option<Coord> {
    let b = text.as_bytes();
    if b.len() != 2 {
        return None;
    }
    if !(b'1'..=b'9').contains(&b[0]) || !(b'a'..=b'i').contains(&b[1]) {
        return None;
    }
    Some(Coord::new(b[1] - b'a', b'9' - b[0]))
}

/// Strictly parses a 4-field SFEN string into a validated `ShogiBoard`.
pub fn parse_sfen(sfen: &str) -> Result<ShogiBoard, GameError> {
    if !sfen.is_ascii() {
        return Err(GameError::InvalidStateFormat);
    }
    let mut parts = sfen.split_whitespace();
    let placement = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let side_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let hand_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let move_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    if parts.next().is_some() {
        return Err(GameError::InvalidStateFormat);
    }

    let mut board = ShogiBoard::empty();
    let mut first_kings = 0u8;
    let mut second_kings = 0u8;
    let mut family_counts = [0u8; HAND_KIND_COUNT];
    let mut rank_count = 0u8;

    for rank in placement.split('/') {
        if rank_count >= 9 || rank.is_empty() {
            return Err(GameError::InvalidStateFormat);
        }
        let mut col = 0u8;
        let bytes = rank.as_bytes();
        let mut idx = 0usize;
        let mut prev_was_digit = false;

        while idx < bytes.len() {
            let b = bytes[idx];
            if (b'1'..=b'9').contains(&b) {
                if prev_was_digit {
                    return Err(GameError::InvalidStateFormat);
                }
                col = col.saturating_add(b - b'0');
                prev_was_digit = true;
                idx += 1;
                continue;
            }
            prev_was_digit = false;

            let promoted = if b == b'+' {
                idx += 1;
                if idx >= bytes.len() {
                    return Err(GameError::InvalidStateFormat);
                }
                true
            } else {
                false
            };

            let piece = parse_board_piece_byte(bytes[idx], promoted)
                .ok_or(GameError::InvalidStateFormat)?;
            idx += 1;

            if col >= 9 || is_dead_rank(piece.side, piece.kind, rank_count) {
                return Err(GameError::InvalidStateFormat);
            }

            if piece.kind == ShogiPieceKind::King {
                match piece.side {
                    Side::First => first_kings += 1,
                    Side::Second => second_kings += 1,
                }
            } else if let Some(hk) = piece.kind.hand_kind() {
                family_counts[hk.index()] = family_counts[hk.index()].saturating_add(1);
            }

            board.set_piece(Coord::new(rank_count, col), Some(piece));
            if piece.kind == ShogiPieceKind::Pawn
                && board.unpromoted_pawn_count(piece.side, col) > 1
            {
                return Err(GameError::InvalidStateFormat);
            }
            col += 1;
        }

        if col != 9 {
            return Err(GameError::InvalidStateFormat);
        }
        rank_count += 1;
    }

    if rank_count != 9 || first_kings != 1 || second_kings != 1 {
        return Err(GameError::InvalidStateFormat);
    }

    let side = match side_str {
        "b" => Side::First,
        "w" => Side::Second,
        _ => return Err(GameError::InvalidStateFormat),
    };
    board.set_side_to_move(side);

    parse_sfen_hands(hand_str, &mut board, &mut family_counts)?;

    for hk in HandPieceKind::ALL {
        if family_counts[hk.index()] > hk.max_total_count() {
            return Err(GameError::InvalidStateFormat);
        }
    }

    let move_num: u16 = move_str
        .parse()
        .map_err(|_| GameError::InvalidStateFormat)?;
    if move_num == 0 {
        return Err(GameError::InvalidStateFormat);
    }
    board.set_move_number(move_num);

    if in_check(&board, side.opponent()) {
        return Err(GameError::InvalidStateFormat);
    }

    Ok(board)
}

fn parse_board_piece_byte(b: u8, promoted: bool) -> Option<ShogiPiece> {
    let side = if b.is_ascii_uppercase() {
        Side::First
    } else if b.is_ascii_lowercase() {
        Side::Second
    } else {
        return None;
    };
    let base = match b.to_ascii_uppercase() {
        b'K' => ShogiPieceKind::King,
        b'R' => ShogiPieceKind::Rook,
        b'B' => ShogiPieceKind::Bishop,
        b'G' => ShogiPieceKind::Gold,
        b'S' => ShogiPieceKind::Silver,
        b'N' => ShogiPieceKind::Knight,
        b'L' => ShogiPieceKind::Lance,
        b'P' => ShogiPieceKind::Pawn,
        _ => return None,
    };
    let kind = if promoted { base.promote()? } else { base };
    Some(ShogiPiece::new(side, kind))
}

fn parse_sfen_hands(
    hand_str: &str,
    board: &mut ShogiBoard,
    family_counts: &mut [u8; HAND_KIND_COUNT],
) -> Result<(), GameError> {
    if hand_str == "-" {
        return Ok(());
    }
    if hand_str.is_empty() {
        return Err(GameError::InvalidStateFormat);
    }

    let mut seen = [[false; HAND_KIND_COUNT]; 2];
    let bytes = hand_str.as_bytes();
    let mut idx = 0usize;

    while idx < bytes.len() {
        let count = if bytes[idx].is_ascii_digit() {
            if bytes[idx] == b'0' {
                return Err(GameError::InvalidStateFormat);
            }
            let mut val: u16 = 0;
            while idx < bytes.len() && bytes[idx].is_ascii_digit() {
                val = val * 10 + (bytes[idx] - b'0') as u16;
                if val > 18 {
                    return Err(GameError::InvalidStateFormat);
                }
                idx += 1;
            }
            if val < 2 || idx >= bytes.len() {
                return Err(GameError::InvalidStateFormat);
            }
            val as u8
        } else {
            1u8
        };

        let ch = bytes[idx] as char;
        idx += 1;
        let side = if ch.is_ascii_uppercase() {
            Side::First
        } else if ch.is_ascii_lowercase() {
            Side::Second
        } else {
            return Err(GameError::InvalidStateFormat);
        };
        let hk = HandPieceKind::from_sfen_upper(ch.to_ascii_uppercase())
            .ok_or(GameError::InvalidStateFormat)?;

        if seen[side.index()][hk.index()] {
            return Err(GameError::InvalidStateFormat);
        }
        seen[side.index()][hk.index()] = true;
        family_counts[hk.index()] = family_counts[hk.index()].saturating_add(count);
        board.set_hand_count(side, hk, count);
    }

    Ok(())
}

/// Serializes `board` into canonical 4-field SFEN format.
pub fn to_sfen(board: &ShogiBoard) -> String {
    let mut out = String::with_capacity(96);
    for row in 0..9u8 {
        if row > 0 {
            out.push('/');
        }
        let mut empty = 0u8;
        for col in 0..9u8 {
            if let Some(piece) = board.get(Coord::new(row, col)) {
                if empty > 0 {
                    out.push((b'0' + empty) as char);
                    empty = 0;
                }
                if piece.kind.is_promoted() {
                    out.push('+');
                }
                let base = piece.kind.sfen_base_upper();
                match piece.side {
                    Side::First => out.push(base),
                    Side::Second => out.push(base.to_ascii_lowercase()),
                }
            } else {
                empty += 1;
            }
        }
        if empty > 0 {
            out.push((b'0' + empty) as char);
        }
    }

    out.push(' ');
    out.push(match board.side_to_move() {
        Side::First => 'b',
        Side::Second => 'w',
    });
    out.push(' ');

    let mut any_hand = false;
    for side in [Side::First, Side::Second] {
        for hk in HandPieceKind::ALL {
            let count = board.hand_count(side, hk);
            if count > 0 {
                any_hand = true;
                if count > 1 {
                    let _ = write!(out, "{count}");
                }
                let base = hk.sfen_upper();
                match side {
                    Side::First => out.push(base),
                    Side::Second => out.push(base.to_ascii_lowercase()),
                }
            }
        }
    }
    if !any_hand {
        out.push('-');
    }

    let _ = write!(out, " {}", board.move_number());
    out
}

/// Formats a Shogi action in compact standard Western Shogi algebraic notation without allocating.
pub fn format_shogi_action(
    board_before: &ShogiBoard,
    action: Action,
    legal: &ActionList<MAX_GAME_ACTIONS>,
) -> InlineText<16> {
    let mut out = InlineText::<16>::new();
    match action {
        Action::Resign => {
            out.push_str("resign");
            return out;
        }
        Action::Drop { piece_kind, to } => {
            if let Some(kind) = ShogiPieceKind::from_id(piece_kind) {
                out.push_str(kind.notation_prefix());
                out.push_char('*');
                let sq = coord_to_shogi(to);
                out.push_char(sq[0] as char);
                out.push_char(sq[1] as char);
            }
            return out;
        }
        Action::Move {
            from,
            to,
            promotion,
        } => {
            let Some(piece) = board_before.get(from) else {
                return out;
            };
            out.push_str(piece.kind.notation_prefix());

            let ambiguous = legal.iter().any(|other| {
                if let Action::Move {
                    from: of, to: ot, ..
                } = other
                {
                    ot == to
                        && of != from
                        && board_before
                            .get(of)
                            .is_some_and(|op| op.side == piece.side && op.kind == piece.kind)
                } else {
                    false
                }
            });
            if ambiguous {
                let fsq = coord_to_shogi(from);
                out.push_char(fsq[0] as char);
                out.push_char(fsq[1] as char);
            }

            let is_capture = board_before.get(to).is_some();
            out.push_char(if is_capture { 'x' } else { '-' });
            let tsq = coord_to_shogi(to);
            out.push_char(tsq[0] as char);
            out.push_char(tsq[1] as char);

            let did_promote = promotion.is_some_and(|pid| pid != piece.kind.id());
            if did_promote {
                out.push_char('+');
            } else if piece.kind.can_promote()
                && (in_promotion_zone(piece.side, from.row)
                    || in_promotion_zone(piece.side, to.row))
            {
                out.push_char('=');
            }
        }
        Action::Place { .. } | Action::Pass => {}
    }
    out
}

/// Formats a Shogi action in compact USI notation (`7g7f`, `2b3c+`, `P*5e`) without allocating.
pub fn format_usi(action: Action) -> InlineText<8> {
    let mut out = InlineText::<8>::new();
    match action {
        Action::Move {
            from,
            to,
            promotion,
        } => {
            let f = coord_to_shogi(from);
            let t = coord_to_shogi(to);
            out.push_char(f[0] as char);
            out.push_char(f[1] as char);
            out.push_char(t[0] as char);
            out.push_char(t[1] as char);
            if let Some(pid) = promotion {
                if ShogiPieceKind::from_id(pid).is_some_and(ShogiPieceKind::is_promoted) {
                    out.push_char('+');
                }
            }
        }
        Action::Drop { piece_kind, to } => {
            if let Some(hk) = HandPieceKind::from_kind_id(piece_kind) {
                let t = coord_to_shogi(to);
                out.push_char(hk.sfen_upper());
                out.push_char('*');
                out.push_char(t[0] as char);
                out.push_char(t[1] as char);
            }
        }
        Action::Place { .. } | Action::Pass | Action::Resign => {}
    }
    out
}

/// Parses a USI move or drop string (`7g7f`, `2b3c+`, `P*5e`) against `board` fail-closed.
pub fn parse_usi(text: &str, board: &ShogiBoard) -> Option<Action> {
    let bytes = text.as_bytes();
    if bytes.len() == 4 && bytes[1] == b'*' {
        let hk = HandPieceKind::from_sfen_upper(bytes[0] as char)?;
        let to = shogi_to_coord(&text[2..4])?;
        return Some(Action::Drop {
            piece_kind: hk.to_piece_kind().id(),
            to,
        });
    }
    if bytes.len() == 4 || (bytes.len() == 5 && bytes[4] == b'+') {
        let from = shogi_to_coord(&text[0..2])?;
        let to = shogi_to_coord(&text[2..4])?;
        let promotion = if bytes.len() == 5 {
            let piece = board.get(from)?;
            Some(piece.kind.promote()?.id())
        } else {
            None
        };
        return Some(Action::Move {
            from,
            to,
            promotion,
        });
    }
    None
}

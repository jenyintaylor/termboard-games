//! Fail-closed FEN parser/exporter and stack-formatted SAN/UCI chess notation.

use std::fmt::Write;

use crate::core::{Action, ActionList, Coord, EndReason, GameError, GameStatus, InlineText, Side};

use super::board::{ChessBoard, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ};
use super::piece::{ChessPiece, ChessPieceKind};

/// Standard initial chess position in FEN format.
pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Converts a board coordinate into two ASCII algebraic bytes (e.g. `e4`).
#[inline]
pub const fn coord_to_algebraic(coord: Coord) -> [u8; 2] {
    [b'a' + coord.col, b'8' - coord.row]
}

/// Parses a two-character algebraic square (`a1`..`h8`) into a `Coord`.
#[inline]
pub fn algebraic_to_coord(text: &str) -> Option<Coord> {
    let b = text.as_bytes();
    if b.len() != 2 {
        return None;
    }
    if !(b'a'..=b'h').contains(&b[0]) || !(b'1'..=b'8').contains(&b[1]) {
        return None;
    }
    Some(Coord::new(b'8' - b[1], b[0] - b'a'))
}

/// Strictly parses a 6-field FEN string into a validated `ChessBoard`.
pub fn parse_fen(fen: &str) -> Result<ChessBoard, GameError> {
    let mut parts = fen.split_whitespace();
    let placement = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let side_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let castling_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let ep_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let halfmove_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    let fullmove_str = parts.next().ok_or(GameError::InvalidStateFormat)?;
    if parts.next().is_some() {
        return Err(GameError::InvalidStateFormat);
    }

    let mut board = ChessBoard::empty();
    let mut white_kings = 0u8;
    let mut black_kings = 0u8;
    let mut rank_count = 0u8;

    for rank in placement.split('/') {
        if rank_count >= 8 {
            return Err(GameError::InvalidStateFormat);
        }
        let mut col = 0u8;
        for ch in rank.chars() {
            if let Some(digit) = ch.to_digit(10) {
                if !(1..=8).contains(&digit) {
                    return Err(GameError::InvalidStateFormat);
                }
                col = col.saturating_add(digit as u8);
            } else if let Some(piece) = ChessPiece::from_fen_char(ch) {
                if col >= 8 {
                    return Err(GameError::InvalidStateFormat);
                }
                if piece.kind == ChessPieceKind::Pawn && (rank_count == 0 || rank_count == 7) {
                    return Err(GameError::InvalidStateFormat);
                }
                if piece.kind == ChessPieceKind::King {
                    match piece.side {
                        Side::First => white_kings += 1,
                        Side::Second => black_kings += 1,
                    }
                }
                board.set_piece(Coord::new(rank_count, col), Some(piece));
                col += 1;
            } else {
                return Err(GameError::InvalidStateFormat);
            }
        }
        if col != 8 {
            return Err(GameError::InvalidStateFormat);
        }
        rank_count += 1;
    }

    if rank_count != 8 || white_kings != 1 || black_kings != 1 {
        return Err(GameError::InvalidStateFormat);
    }

    let side = match side_str {
        "w" => Side::First,
        "b" => Side::Second,
        _ => return Err(GameError::InvalidStateFormat),
    };
    board.set_side_to_move(side);

    let mut rights = 0u8;
    if castling_str != "-" {
        for ch in castling_str.chars() {
            let bit = match ch {
                'K' => CASTLE_WK,
                'Q' => CASTLE_WQ,
                'k' => CASTLE_BK,
                'q' => CASTLE_BQ,
                _ => return Err(GameError::InvalidStateFormat),
            };
            if (rights & bit) != 0 {
                return Err(GameError::InvalidStateFormat);
            }
            rights |= bit;
        }
    }
    if !castling_rights_match_pieces(&board, rights) {
        return Err(GameError::InvalidStateFormat);
    }
    board.set_castling_rights(rights);

    if ep_str != "-" {
        let ep = algebraic_to_coord(ep_str).ok_or(GameError::InvalidStateFormat)?;
        let (expected_row, victim_row, origin_row) = match side {
            Side::First => (2u8, 3u8, 1u8),
            Side::Second => (5u8, 4u8, 6u8),
        };
        let victim = board.get(Coord::new(victim_row, ep.col));
        let valid_victim =
            victim.is_some_and(|p| p.side == side.opponent() && p.kind == ChessPieceKind::Pawn);
        let empty_origin = board.get(Coord::new(origin_row, ep.col)).is_none();
        if ep.row != expected_row || board.get(ep).is_some() || !valid_victim || !empty_origin {
            return Err(GameError::InvalidStateFormat);
        }
        board.set_en_passant(Some(ep));
    }

    let halfmove: u16 = halfmove_str
        .parse()
        .map_err(|_| GameError::InvalidStateFormat)?;
    let fullmove: u16 = fullmove_str
        .parse()
        .map_err(|_| GameError::InvalidStateFormat)?;
    if fullmove == 0 {
        return Err(GameError::InvalidStateFormat);
    }
    board.set_halfmove_clock(halfmove);
    board.set_fullmove_number(fullmove);

    if board.in_check(side.opponent()) {
        return Err(GameError::InvalidStateFormat);
    }

    Ok(board)
}

/// Exports `board` as a canonical 6-field FEN string.
pub fn to_fen(board: &ChessBoard) -> String {
    let mut out = String::with_capacity(92);
    for row in 0..8u8 {
        if row > 0 {
            out.push('/');
        }
        let mut empty = 0u8;
        for col in 0..8u8 {
            if let Some(p) = board.get(Coord::new(row, col)) {
                if empty > 0 {
                    out.push((b'0' + empty) as char);
                    empty = 0;
                }
                out.push(p.to_fen_char());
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
        Side::First => 'w',
        Side::Second => 'b',
    });

    out.push(' ');
    let r = board.castling_rights();
    if r == 0 {
        out.push('-');
    } else {
        if (r & CASTLE_WK) != 0 {
            out.push('K');
        }
        if (r & CASTLE_WQ) != 0 {
            out.push('Q');
        }
        if (r & CASTLE_BK) != 0 {
            out.push('k');
        }
        if (r & CASTLE_BQ) != 0 {
            out.push('q');
        }
    }

    out.push(' ');
    if let Some(ep) = board.en_passant() {
        let alg = coord_to_algebraic(ep);
        out.push(alg[0] as char);
        out.push(alg[1] as char);
    } else {
        out.push('-');
    }

    let _ = write!(
        out,
        " {} {}",
        board.halfmove_clock(),
        board.fullmove_number()
    );
    out
}

/// Formats a chess move in UCI coordinate notation onto the stack.
pub fn format_uci(action: Action) -> InlineText<8> {
    let mut out = InlineText::<8>::new();
    if let Action::Move {
        from,
        to,
        promotion,
    } = action
    {
        let f = coord_to_algebraic(from);
        let t = coord_to_algebraic(to);
        out.push_char(f[0] as char);
        out.push_char(f[1] as char);
        out.push_char(t[0] as char);
        out.push_char(t[1] as char);
        if let Some(promo_ch) = promotion
            .and_then(ChessPieceKind::from_id)
            .and_then(ChessPieceKind::uci_promo_char)
        {
            out.push_char(promo_ch);
        }
    }
    out
}

/// Parses a UCI move string (e.g. `e2e4` or `e7e8q`) into an `Action::Move`.
pub fn parse_uci(text: &str) -> Option<Action> {
    let trimmed = text.trim();
    if !trimmed.is_ascii() || (trimmed.len() != 4 && trimmed.len() != 5) {
        return None;
    }
    let from = algebraic_to_coord(&trimmed[0..2])?;
    let to = algebraic_to_coord(&trimmed[2..4])?;
    let promotion = if trimmed.len() == 5 {
        let ch = trimmed.as_bytes()[4] as char;
        Some(ChessPieceKind::from_uci_promo(ch)? as u8)
    } else {
        None
    };
    Some(Action::Move {
        from,
        to,
        promotion,
    })
}

/// Formats a legal chess move in Standard Algebraic Notation without heap allocation.
pub fn format_san(
    board_before: &ChessBoard,
    action: Action,
    legal_before: &ActionList<256>,
    status_after: GameStatus,
) -> InlineText<16> {
    let mut out = InlineText::<16>::new();
    let Action::Move {
        from,
        to,
        promotion,
    } = action
    else {
        if action == Action::Resign {
            out.push_str("resign");
        }
        return out;
    };

    let Some(piece) = board_before.get(from) else {
        return out;
    };

    if piece.kind == ChessPieceKind::King && from.col.abs_diff(to.col) == 2 {
        if to.col == 6 {
            out.push_str("O-O");
        } else {
            out.push_str("O-O-O");
        }
    } else {
        let is_ep = piece.kind == ChessPieceKind::Pawn
            && board_before.en_passant() == Some(to)
            && board_before.get(to).is_none();
        let is_capture = board_before.get(to).is_some() || is_ep;
        let from_alg = coord_to_algebraic(from);
        let to_alg = coord_to_algebraic(to);

        if let Some(letter) = piece.kind.san_letter() {
            out.push_char(letter);
            let mut same_file = false;
            let mut same_rank = false;
            let mut ambiguous = false;
            for other in legal_before.iter() {
                if let Action::Move {
                    from: ofrom,
                    to: oto,
                    ..
                } = other
                {
                    if oto == to && ofrom != from {
                        if let Some(op) = board_before.get(ofrom) {
                            if op.kind == piece.kind && op.side == piece.side {
                                ambiguous = true;
                                if ofrom.col == from.col {
                                    same_file = true;
                                }
                                if ofrom.row == from.row {
                                    same_rank = true;
                                }
                            }
                        }
                    }
                }
            }
            if ambiguous {
                if !same_file {
                    out.push_char(from_alg[0] as char);
                } else if !same_rank {
                    out.push_char(from_alg[1] as char);
                } else {
                    out.push_char(from_alg[0] as char);
                    out.push_char(from_alg[1] as char);
                }
            }
        } else if is_capture {
            out.push_char(from_alg[0] as char);
        }

        if is_capture {
            out.push_char('x');
        }
        out.push_char(to_alg[0] as char);
        out.push_char(to_alg[1] as char);

        if let Some(promo_letter) = promotion
            .and_then(ChessPieceKind::from_id)
            .and_then(ChessPieceKind::san_letter)
        {
            out.push_char('=');
            out.push_char(promo_letter);
        }
    }

    if matches!(
        status_after,
        GameStatus::Win {
            reason: EndReason::Checkmate,
            ..
        }
    ) {
        out.push_char('#');
    } else if matches!(status_after, GameStatus::Check(_)) {
        out.push_char('+');
    } else {
        let mut after_board = *board_before;
        if after_board.make_move(action).is_some()
            && after_board.in_check(after_board.side_to_move())
        {
            out.push_char('+');
        }
    }
    out
}

fn castling_rights_match_pieces(board: &ChessBoard, rights: u8) -> bool {
    let has_piece = |row: u8, col: u8, side: Side, kind: ChessPieceKind| {
        board
            .get(Coord::new(row, col))
            .is_some_and(|p| p.side == side && p.kind == kind)
    };
    if (rights & CASTLE_WK) != 0
        && (!has_piece(7, 4, Side::First, ChessPieceKind::King)
            || !has_piece(7, 7, Side::First, ChessPieceKind::Rook))
    {
        return false;
    }
    if (rights & CASTLE_WQ) != 0
        && (!has_piece(7, 4, Side::First, ChessPieceKind::King)
            || !has_piece(7, 0, Side::First, ChessPieceKind::Rook))
    {
        return false;
    }
    if (rights & CASTLE_BK) != 0
        && (!has_piece(0, 4, Side::Second, ChessPieceKind::King)
            || !has_piece(0, 7, Side::Second, ChessPieceKind::Rook))
    {
        return false;
    }
    if (rights & CASTLE_BQ) != 0
        && (!has_piece(0, 4, Side::Second, ChessPieceKind::King)
            || !has_piece(0, 0, Side::Second, ChessPieceKind::Rook))
    {
        return false;
    }
    true
}

//! Standard Go coordinate notation (skipping `'I'`) and SGF FF[4] match export.

use std::fmt::Write as _;

use crate::core::{Action, Coord, GameStatus, InlineText, MoveRecord, Side};

use super::rules::GoScore;
use super::types::GoSize;

const GO_COLUMNS: [u8; 19] = *b"ABCDEFGHJKLMNOPQRST";

/// Formats a Go coordinate using standard column letters skipping `'I'` (e.g. `D4`, `Q16`).
pub fn format_go_coord(coord: Coord, size: GoSize) -> InlineText<8> {
    let mut out = InlineText::<8>::new();
    let dim = size.dim();
    if coord.row < dim && coord.col < dim {
        let col_ch = GO_COLUMNS[coord.col as usize] as char;
        let rank = dim - coord.row;
        let _ = write!(out, "{}{}", col_ch, rank);
    }
    out
}

/// Formats a Go action (`Place`, `Pass`, `Resign`) into a stack-allocated inline string.
pub fn format_go_action(action: Action, size: GoSize) -> InlineText<16> {
    let mut out = InlineText::<16>::new();
    match action {
        Action::Place { at } => {
            let coord_text = format_go_coord(at, size);
            out.push_str(coord_text.as_str());
        }
        Action::Pass => out.push_str("Pass"),
        Action::Resign => out.push_str("Resign"),
        Action::Move { .. } | Action::Drop { .. } => {
            let _ = out.push_char('?');
        }
    }
    out
}

/// Parses a standard Go coordinate string (skipping `'I'`, case-insensitive) fail-closed.
pub fn parse_go_coord(text: &str, size: GoSize) -> Option<Coord> {
    let trimmed = text.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 2 || bytes.len() > 3 {
        return None;
    }
    let letter = bytes[0].to_ascii_uppercase();
    if letter == b'I' {
        return None;
    }
    let col = GO_COLUMNS.iter().position(|&c| c == letter)?;
    let dim = size.dim() as usize;
    if col >= dim {
        return None;
    }
    let rank_str = std::str::from_utf8(&bytes[1..]).ok()?;
    if rank_str.starts_with('0') || !rank_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rank: usize = rank_str.parse().ok()?;
    if rank < 1 || rank > dim {
        return None;
    }
    let row = dim - rank;
    Some(Coord::new(row as u8, col as u8))
}

/// Parses a standard Go action (`D4`, `Q16`, `Pass`, `Resign`) fail-closed.
pub fn parse_go_action(text: &str, size: GoSize) -> Option<Action> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("pass") {
        return Some(Action::Pass);
    }
    if trimmed.eq_ignore_ascii_case("resign") {
        return Some(Action::Resign);
    }
    parse_go_coord(trimmed, size).map(|at| Action::Place { at })
}

/// Formats komi in half-points into canonical decimal form (e.g. `13` -> `"6.5"`, `12` -> `"6"`).
pub fn format_komi_halves(komi_halves: i32) -> InlineText<12> {
    let mut out = InlineText::<12>::new();
    if komi_halves < 0 {
        out.push_char('-');
    }
    let abs = komi_halves.unsigned_abs();
    let whole = abs / 2;
    if abs % 2 == 1 {
        let _ = write!(out, "{}.5", whole);
    } else {
        let _ = write!(out, "{}", whole);
    }
    out
}

/// Exports the full match history and metadata as a clean SGF FF[4] game record.
pub fn export_sgf(
    size: GoSize,
    komi_halves: i32,
    history: &[MoveRecord],
    status: GameStatus,
    final_score: Option<GoScore>,
) -> String {
    let mut sgf = String::with_capacity(64 + history.len() * 7);
    let komi = format_komi_halves(komi_halves);
    let _ = write!(
        sgf,
        "(;FF[4]GM[1]SZ[{}]KM[{}]RU[Tromp-Taylor]",
        size.dim(),
        komi.as_str()
    );

    match status {
        GameStatus::Win { winner, reason } => {
            let prefix = match winner {
                Side::First => 'B',
                Side::Second => 'W',
            };
            match reason {
                crate::core::EndReason::Territory => {
                    if let Some(score) = final_score {
                        let res = score.format_sgf_result();
                        let _ = write!(sgf, "RE[{}]", res.as_str());
                    } else {
                        let _ = write!(sgf, "RE[{}+]", prefix);
                    }
                }
                crate::core::EndReason::Resignation => {
                    let _ = write!(sgf, "RE[{}+R]", prefix);
                }
                crate::core::EndReason::Timeout => {
                    let _ = write!(sgf, "RE[{}+T]", prefix);
                }
                crate::core::EndReason::IllegalForfeit => {
                    let _ = write!(sgf, "RE[{}+F]", prefix);
                }
                crate::core::EndReason::Checkmate => {
                    let _ = write!(sgf, "RE[{}+]", prefix);
                }
            }
        }
        GameStatus::Draw(_) => {
            sgf.push_str("RE[0]");
        }
        GameStatus::InProgress | GameStatus::Check(_) => {}
    }

    for rec in history {
        let side_tag = match rec.side {
            Side::First => 'B',
            Side::Second => 'W',
        };
        match rec.action {
            Action::Place { at } => {
                let cx = (b'a' + at.col) as char;
                let cy = (b'a' + at.row) as char;
                let _ = write!(sgf, ";{}[{}{}]", side_tag, cx, cy);
            }
            Action::Pass => {
                let _ = write!(sgf, ";{}[]", side_tag);
            }
            Action::Resign | Action::Move { .. } | Action::Drop { .. } => {}
        }
    }

    sgf.push(')');
    sgf
}

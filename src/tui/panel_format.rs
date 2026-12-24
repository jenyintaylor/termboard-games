//! Zero-allocation inline formatting helpers for the right-side statistics panel.

use std::fmt::Write as _;

use crate::core::{Action, Game, GameStatus, InlineText, MoveRecord, SearchStats, Side};

use super::panel::PanelSection;
use super::render::GlyphMode;
use super::surface::Color;
use super::widgets::{ACCENT_FG, ALERT_FG, GOOD_FG, WARN_FG};

pub(crate) fn section_title(
    base_title: &str,
    sec: PanelSection,
    exp: bool,
    off: usize,
    total: usize,
    vis: usize,
) -> InlineText<32> {
    let mut out = InlineText::<32>::new();
    let show_range = total > vis && vis > 0 && (exp || sec == PanelSection::History);
    if show_range {
        let (s, e) = (off + 1, (off + vis).min(total));
        if exp {
            let _ = write!(out, "{} [{}-{}/{}][-]", base_title, s, e, total);
        } else {
            let _ = write!(out, "{} [{}-{}/{}]", base_title, s, e, total);
        }
    } else if exp {
        let _ = write!(out, "{} [-]", base_title);
    } else {
        out.push_str(base_title);
    }
    out
}

pub(crate) fn format_ply_prefix<const N: usize>(
    out: &mut InlineText<N>,
    ply: usize,
    side: Side,
    padded: bool,
) {
    let move_no = ply.div_ceil(2);
    match (side, padded) {
        (Side::First, true) => {
            let _ = write!(out, "{:>2}.  ", move_no);
        }
        (Side::Second, true) => {
            let _ = write!(out, "{:>2}...", move_no);
        }
        (Side::First, false) => {
            let _ = write!(out, "{}.", move_no);
        }
        (Side::Second, false) => {
            let _ = write!(out, "{}...", move_no);
        }
    }
}

pub(crate) fn format_event_detail(
    last: &MoveRecord,
    game: &dyn Game,
    glyphs: GlyphMode,
) -> (InlineText<64>, Color) {
    let mut out = InlineText::<64>::new();
    match game.status() {
        GameStatus::Win { winner, reason } => {
            if let Some(tel) = game.telemetry() {
                if !tel.extra_line.is_empty() {
                    out.push_str(tel.extra_line.as_str());
                    return (out, WARN_FG);
                }
            }
            let _ = write!(out, "{} - {} wins", reason, game.side_label(winner));
            (out, WARN_FG)
        }
        GameStatus::Draw(reason) => {
            let _ = write!(out, "Draw: {}", reason);
            (out, ACCENT_FG)
        }
        GameStatus::Check(side) => {
            if let Some(cap) = last.captured {
                let sym = kind_sym(cap.nerd, cap.unicode, cap.ascii, glyphs);
                let _ = write!(
                    out,
                    "x{} (+{}) CHECK {}",
                    sym.as_str(),
                    cap.value,
                    game.side_label(side)
                );
            } else {
                let _ = write!(out, "CHECK on {}", game.side_label(side));
            }
            (out, ALERT_FG)
        }
        GameStatus::InProgress => {
            if let Some(cap) = last.captured {
                let sym = kind_sym(cap.nerd, cap.unicode, cap.ascii, glyphs);
                let _ = write!(
                    out,
                    "Captured {} {} (+{})",
                    sym.as_str(),
                    cap.name,
                    cap.value
                );
                (out, WARN_FG)
            } else if matches!(
                last.action,
                Action::Move {
                    promotion: Some(_),
                    ..
                }
            ) {
                out.push_str("Promoted piece");
                (out, GOOD_FG)
            } else if matches!(last.action, Action::Drop { .. }) {
                out.push_str("Dropped from hand");
                (out, GOOD_FG)
            } else if matches!(last.action, Action::Pass) {
                out.push_str("Passed turn");
                (out, ACCENT_FG)
            } else {
                let _ = write!(out, "Turn: {}", game.side_label(game.side_to_move()));
                (out, GOOD_FG)
            }
        }
    }
}

pub(crate) fn status_detail(game: &dyn Game) -> InlineText<64> {
    let mut out = InlineText::<64>::new();
    match game.status() {
        GameStatus::InProgress => {
            let _ = write!(out, "{} to move", game.side_label(game.side_to_move()));
        }
        GameStatus::Check(side) => {
            let _ = write!(out, "CHECK: {} to move", game.side_label(side));
        }
        GameStatus::Win { winner, reason } => {
            let _ = write!(out, "{} wins ({})", game.side_label(winner), reason);
        }
        GameStatus::Draw(reason) => {
            let _ = write!(out, "Draw ({})", reason);
        }
    }
    out
}

pub(crate) fn format_engine_stats(stats: Option<SearchStats>, compact: bool) -> InlineText<64> {
    let mut out = InlineText::<64>::new();
    if let Some(s) = stats {
        let sign = if s.score_cp >= 0 { "+" } else { "-" };
        let abs_cp = s.score_cp.unsigned_abs();
        let prefix = if compact { "" } else { "Engine " };
        let _ = write!(
            out,
            "{}d{} {}n {}{}.{:02} {}ms",
            prefix,
            s.depth,
            s.nodes,
            sign,
            abs_cp / 100,
            abs_cp % 100,
            s.elapsed_ms
        );
    } else {
        out.push_str(if compact { "Eng:idle" } else { "Engine: idle" });
    }
    out
}

#[inline]
pub(crate) fn side_short(label: &str) -> InlineText<4> {
    let mut out = InlineText::<4>::new();
    if let Some(ch) = label.chars().next() {
        out.push_char(ch);
    }
    out
}

#[inline]
pub(crate) fn kind_sym(nerd: &str, unicode: &str, ascii: char, glyphs: GlyphMode) -> InlineText<8> {
    match glyphs {
        GlyphMode::Nerd => InlineText::from_str_trunc(nerd),
        GlyphMode::Unicode => InlineText::from_str_trunc(unicode),
        GlyphMode::Ascii => {
            let mut out = InlineText::<8>::new();
            out.push_char(ascii);
            out
        }
    }
}

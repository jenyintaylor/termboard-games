//! Expanded full-height scrollable section renderers for the right-side panel.

use std::fmt::Write as _;

use crate::core::{Action, InlineText, MoveRecord, PieceView, Side};

use super::panel::PanelSummary;
use super::panel_format::{
    format_engine_stats, format_ply_prefix, kind_sym, side_short, status_detail,
};
use super::render::RenderView;
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, GOOD_FG, WARN_FG};

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_stats_expanded(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    offset: usize,
    summary: &PanelSummary,
    view: &RenderView<'_>,
) {
    let first = view.game.side_label(Side::First);
    let second = view.game.side_label(Side::Second);
    let tel = view.game.telemetry();
    let delta = summary.material[0] as i32 - summary.material[1] as i32;
    let total = 8 + summary.kind_len;
    let mut line = InlineText::<80>::new();

    for row in 0..h {
        let idx = offset + row;
        if idx >= total {
            break;
        }
        line.clear();
        let st = match idx {
            0 => {
                if let Some(t) = tel {
                    line.push_str(t.summary_line.as_str());
                } else {
                    let _ = write!(
                        line,
                        "Material {}:{} {}:{}",
                        first, summary.material[0], second, summary.material[1]
                    );
                }
                Style::plain().bold()
            }
            1 => {
                if let Some(t) = tel {
                    line.push_str(t.detail_line.as_str());
                    Style::plain().with_fg(ACCENT_FG)
                } else if delta > 0 {
                    let _ = write!(line, "Balance  +{} {}", delta, first);
                    Style::plain().with_fg(GOOD_FG).bold()
                } else if delta < 0 {
                    let _ = write!(line, "Balance  +{} {}", -delta, second);
                    Style::plain().with_fg(WARN_FG).bold()
                } else {
                    line.push_str("Balance  even");
                    Style::plain()
                }
            }
            2 => {
                if let Some(t) = tel {
                    line.push_str(t.extra_line.as_str());
                } else {
                    let _ = write!(
                        line,
                        "Pieces   {}:{} {}:{}",
                        first, summary.total_pieces[0], second, summary.total_pieces[1]
                    );
                }
                Style::plain()
            }
            3 => {
                let mode = view.mode.label_for(first, second);
                let _ = write!(line, "Ply: {} | {}", view.game.ply_count(), mode.as_str());
                Style::plain()
            }
            4 => {
                line.push_str("Status: ");
                line.push_str(status_detail(view.game).as_str());
                Style::plain().with_fg(ACCENT_FG)
            }
            5 => {
                line.push_str(format_engine_stats(view.last_stats, false).as_str());
                Style::plain().dim()
            }
            6 => Style::plain(),
            7 => {
                let _ = write!(
                    line,
                    "{:<11} {:>3} {:>3} {:>4}",
                    "Piece",
                    side_short(first),
                    side_short(second),
                    "Val"
                );
                Style::plain().with_fg(ACCENT_FG).bold()
            }
            k => {
                let b = &summary.kinds[k - 8];
                let (nerd, unicode, ascii) = b.glyphs_for(Side::First);
                let sym = kind_sym(nerd, unicode, ascii, view.glyphs);
                let _ = write!(
                    line,
                    "{} {:<9} {:>3} {:>3} {:>4}",
                    sym.as_str(),
                    b.name,
                    b.board_counts[0],
                    b.board_counts[1],
                    b.value
                );
                Style::plain()
            }
        };
        buf.write_str(x, y + row as u16, w, line.as_str(), st);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_captured_expanded(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    offset: usize,
    summary: &PanelSummary,
    view: &RenderView<'_>,
) {
    let first = view.game.side_label(Side::First);
    let second = view.game.side_label(Side::Second);
    let hist = view.game.history();
    let total = 3 + summary.capture_events.max(1);
    let mut line = InlineText::<80>::new();
    for row in 0..h {
        let idx = offset + row;
        if idx >= total {
            break;
        }
        line.clear();
        let st = match idx {
            0 => {
                if view.game.uses_reserve_panel() {
                    format_reserve_line(
                        &mut line,
                        first,
                        view.game.board().reserve_slots(Side::First),
                        view.glyphs,
                    );
                } else {
                    let _ = write!(
                        line,
                        "{}: {} pcs (+{} pts)",
                        first, summary.captured_count[0], summary.captured_points[0]
                    );
                }
                Style::plain().bold()
            }
            1 => {
                if view.game.uses_reserve_panel() {
                    format_reserve_line(
                        &mut line,
                        second,
                        view.game.board().reserve_slots(Side::Second),
                        view.glyphs,
                    );
                } else {
                    let _ = write!(
                        line,
                        "{}: {} pcs (+{} pts)",
                        second, summary.captured_count[1], summary.captured_points[1]
                    );
                }
                Style::plain().bold()
            }
            2 => Style::plain(),
            k if summary.capture_events == 0 && k == 3 => {
                line.push_str("No pieces captured yet.");
                Style::plain().dim()
            }
            k => {
                if let Some((ply, rec, cap)) = nth_capture(hist, k - 3) {
                    format_ply_prefix(&mut line, ply, rec.side, true);
                    let sym = kind_sym(cap.nerd, cap.unicode, cap.ascii, view.glyphs);
                    let _ = write!(
                        line,
                        " {:<7} x{} {} ({})",
                        rec.notation.as_str(),
                        sym.as_str(),
                        cap.name,
                        cap.value
                    );
                }
                Style::plain()
            }
        };
        buf.write_str(x, y + row as u16, w, line.as_str(), st);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_event_expanded(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    offset: usize,
    view: &RenderView<'_>,
) {
    let hist = view.game.history();
    let total = 2 + hist.len().max(1);
    let mut line = InlineText::<80>::new();
    for row in 0..h {
        let idx = offset + row;
        if idx >= total {
            break;
        }
        line.clear();
        let st = match idx {
            0 => {
                line.push_str(status_detail(view.game).as_str());
                Style::plain().with_fg(ACCENT_FG).bold()
            }
            1 => Style::plain(),
            k if hist.is_empty() && k == 2 => {
                line.push_str("Match started - Space selects.");
                Style::plain().dim()
            }
            k => {
                let rev = k - 2;
                let ply_idx = hist.len() - 1 - rev;
                let rec = &hist[ply_idx];
                format_ply_prefix(&mut line, ply_idx + 1, rec.side, true);
                let _ = write!(line, " {:<7}", rec.notation.as_str());
                if let Some(cap) = rec.captured {
                    let sym = kind_sym(cap.nerd, cap.unicode, cap.ascii, view.glyphs);
                    let _ = write!(line, " x{} (+{})", sym.as_str(), cap.value);
                } else if matches!(
                    rec.action,
                    Action::Move {
                        promotion: Some(_),
                        ..
                    }
                ) {
                    line.push_str(" promo");
                } else if rec.action == Action::Resign {
                    line.push_str(" resign");
                }
                if rev == 0 {
                    Style::plain().with_fg(GOOD_FG).bold()
                } else {
                    Style::plain()
                }
            }
        };
        buf.write_str(x, y + row as u16, w, line.as_str(), st);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_history_expanded(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    offset: usize,
    view: &RenderView<'_>,
) {
    let hist = view.game.history();
    if hist.is_empty() {
        buf.write_str(x, y, w, "No moves played yet.", Style::plain().dim());
        return;
    }
    let mut line = InlineText::<80>::new();
    for row in 0..h {
        let idx = offset + row;
        if idx >= hist.len() {
            break;
        }
        let rec = &hist[idx];
        line.clear();
        format_ply_prefix(&mut line, idx + 1, rec.side, true);
        let _ = write!(
            line,
            " {} {:<8}",
            side_short(view.game.side_label(rec.side)),
            rec.notation.as_str()
        );
        if let Some(cap) = rec.captured {
            let sym = kind_sym(cap.nerd, cap.unicode, cap.ascii, view.glyphs);
            let _ = write!(line, " x{} (+{})", sym.as_str(), cap.value);
        } else if matches!(
            rec.action,
            Action::Move {
                promotion: Some(_),
                ..
            }
        ) {
            line.push_str(" (promo)");
        }
        let st = if idx + 1 == hist.len() {
            Style::plain().with_fg(ACCENT_FG).bold()
        } else {
            Style::plain()
        };
        buf.write_str(x, y + row as u16, w, line.as_str(), st);
    }
}

fn format_reserve_line(
    out: &mut InlineText<80>,
    label: &str,
    slots: &[crate::core::ReserveSlot],
    glyphs: super::render::GlyphMode,
) {
    let _ = write!(out, "{}:", label);
    let mut any = false;
    for slot in slots {
        if slot.count == 0 {
            continue;
        }
        any = true;
        let sym = kind_sym(
            slot.piece.nerd,
            slot.piece.unicode,
            slot.piece.ascii,
            glyphs,
        );
        let _ = write!(out, " {}x{}", sym.as_str(), slot.count);
    }
    if !any {
        out.push_str(" none");
    }
}

fn nth_capture(hist: &[MoveRecord], target: usize) -> Option<(usize, &MoveRecord, PieceView)> {
    let mut seen = 0usize;
    for (idx, rec) in hist.iter().enumerate() {
        if let Some(cap) = rec.captured {
            if seen == target {
                return Some((idx + 1, rec, cap));
            }
            seen += 1;
        }
    }
    None
}

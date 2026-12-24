//! Compact and expanded section body renderers for the right-side statistics panel.

use std::fmt::Write as _;

use crate::core::{InlineText, MoveRecord, Side, TopologyKind};

use super::panel::PanelSummary;
use super::panel_format::{
    format_engine_stats, format_event_detail, format_ply_prefix, kind_sym, side_short,
    status_detail,
};
use super::render::{GlyphMode, RenderView};
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, GOOD_FG, WARN_FG};

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_stats_compact(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    summary: &PanelSummary,
    view: &RenderView<'_>,
) {
    if let Some(tel) = view.game.telemetry() {
        let bal_style = if tel.lead_sign > 0 {
            Style::plain().with_fg(GOOD_FG).bold()
        } else if tel.lead_sign < 0 {
            Style::plain().with_fg(WARN_FG).bold()
        } else {
            Style::plain().bold()
        };
        buf.write_str(x, y, w, tel.summary_line.as_str(), bal_style);
        if h >= 2 {
            buf.write_str(
                x,
                y + 1,
                w,
                tel.detail_line.as_str(),
                Style::plain().with_fg(ACCENT_FG),
            );
        }
        if h >= 3 {
            buf.write_str(x, y + 2, w, tel.extra_line.as_str(), Style::plain());
        }
        if h >= 4 {
            let mut tail = InlineText::<64>::new();
            let _ = write!(tail, "Ply: {}  ", view.game.ply_count());
            tail.push_str(format_engine_stats(view.last_stats, w < 28).as_str());
            buf.write_str(x, y + 3, w, tail.as_str(), Style::plain().dim());
        }
        return;
    }

    let first = view.game.side_label(Side::First);
    let second = view.game.side_label(Side::Second);
    let delta = summary.material[0] as i32 - summary.material[1] as i32;
    let mut line = InlineText::<64>::new();
    if w >= 28 {
        let _ = write!(
            line,
            "{}:{}  {}:{}",
            first, summary.material[0], second, summary.material[1]
        );
    } else {
        let _ = write!(
            line,
            "{}:{} {}:{}",
            side_short(first),
            summary.material[0],
            side_short(second),
            summary.material[1]
        );
    }
    if delta > 0 {
        let _ = write!(line, "  (+{}{})", delta, side_short(first));
    } else if delta < 0 {
        let _ = write!(line, "  (+{}{})", -delta, side_short(second));
    } else {
        line.push_str("  (even)");
    }
    let bal_style = if delta > 0 {
        Style::plain().with_fg(GOOD_FG).bold()
    } else if delta < 0 {
        Style::plain().with_fg(WARN_FG).bold()
    } else {
        Style::plain().bold()
    };
    buf.write_str(x, y, w, line.as_str(), bal_style);

    if h >= 4 {
        draw_dist_row(buf, x, y + 1, w, Side::First, first, summary, view.glyphs);
        draw_dist_row(buf, x, y + 2, w, Side::Second, second, summary, view.glyphs);
        if h >= 5 {
            let mut ply_line = InlineText::<48>::new();
            let _ = write!(
                ply_line,
                "Ply: {}  Pcs: {}/{}",
                view.game.ply_count(),
                summary.total_pieces[0],
                summary.total_pieces[1]
            );
            buf.write_str(x, y + 3, w, ply_line.as_str(), Style::plain().dim());
            let eng = format_engine_stats(view.last_stats, false);
            buf.write_str(x, y + 4, w, eng.as_str(), Style::plain().with_fg(ACCENT_FG));
        } else {
            let mut tail = InlineText::<64>::new();
            let _ = write!(tail, "Ply: {}  ", view.game.ply_count());
            tail.push_str(format_engine_stats(view.last_stats, w < 28).as_str());
            buf.write_str(x, y + 3, w, tail.as_str(), Style::plain().dim());
        }
    } else if h >= 2 {
        draw_dist_row(buf, x, y + 1, w, Side::First, first, summary, view.glyphs);
        if h >= 3 {
            let mut tail = InlineText::<64>::new();
            let _ = write!(tail, "Ply: {}  ", view.game.ply_count());
            tail.push_str(format_engine_stats(view.last_stats, w < 28).as_str());
            buf.write_str(x, y + 2, w, tail.as_str(), Style::plain().dim());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dist_row(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    side: Side,
    label: &str,
    summary: &PanelSummary,
    glyphs: GlyphMode,
) {
    let si = side.index();
    let mut line = InlineText::<64>::new();
    let _ = write!(line, "{}:", side_short(label));
    for b in &summary.kinds[..summary.kind_len] {
        let count = b.board_counts[si];
        if count == 0 {
            continue;
        }
        let (nerd, unicode, ascii) = b.glyphs_for(side);
        let sym = kind_sym(nerd, unicode, ascii, glyphs);
        if w >= 28 {
            let _ = write!(line, " {} {}", sym.as_str(), count);
        } else {
            let _ = write!(line, "{}{}", ascii, count);
        }
    }
    let st = if side == Side::First {
        Style::plain()
    } else {
        Style::plain().with_fg(ACCENT_FG)
    };
    buf.write_str(x, y, w, line.as_str(), st);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_captured_compact(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    summary: &PanelSummary,
    view: &RenderView<'_>,
) {
    if view.game.uses_reserve_panel() {
        let active = view.game.side_to_move();
        for (idx, side) in [Side::First, Side::Second].iter().enumerate() {
            if idx >= h {
                break;
            }
            let label = view.game.side_label(*side);
            let slots = view.game.board().reserve_slots(*side);
            let mut line = InlineText::<64>::new();
            if w >= 28 {
                let _ = write!(line, "{}:", label);
            } else {
                let _ = write!(line, "{}:", side_short(label));
            }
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
                    view.glyphs,
                );
                let _ = write!(line, " {}x{}", sym.as_str(), slot.count);
            }
            if !any {
                line.push_str(" none");
            } else if view.game.supports_drops() && *side == active && w >= 28 {
                line.push_str(" [d]");
            }
            let st = if any && *side == active && view.game.supports_drops() {
                Style::plain().with_fg(GOOD_FG).bold()
            } else if any {
                Style::plain()
            } else {
                Style::plain().dim()
            };
            buf.write_str(x, y + idx as u16, w, line.as_str(), st);
        }
        return;
    }

    for (idx, side) in [Side::First, Side::Second].iter().enumerate() {
        if idx >= h {
            break;
        }
        let si = side.index();
        let label = view.game.side_label(*side);
        let mut line = InlineText::<64>::new();
        if w >= 28 {
            let _ = write!(line, "{}:", label);
        } else {
            let _ = write!(line, "{}:", side_short(label));
        }
        let mut any = false;
        for b in &summary.kinds[..summary.kind_len] {
            let count = b.captured_by[si];
            if count == 0 {
                continue;
            }
            any = true;
            let (nerd, unicode, ascii) = b.glyphs_for(side.opponent());
            let sym = kind_sym(nerd, unicode, ascii, view.glyphs);
            let _ = write!(line, " {}x{}", sym.as_str(), count);
        }
        if !any {
            line.push_str(" none");
        } else {
            let _ = write!(line, " (+{})", summary.captured_points[si]);
        }
        let st = if any {
            Style::plain()
        } else {
            Style::plain().dim()
        };
        buf.write_str(x, y + idx as u16, w, line.as_str(), st);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_event_compact(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    view: &RenderView<'_>,
) {
    let hist = view.game.history();
    let Some(last) = hist.last() else {
        let mut line1 = InlineText::<64>::new();
        let _ = write!(
            line1,
            "Ready ({} to move)",
            view.game.side_label(view.game.side_to_move())
        );
        buf.write_str(x, y, w, line1.as_str(), Style::plain().with_fg(GOOD_FG));
        if h >= 2 {
            let line2 = if view.game.status() == crate::core::GameStatus::InProgress {
                if view.game.board().geometry().topology == TopologyKind::Intersections {
                    InlineText::from_str_trunc("Space: place stone  x: pass")
                } else {
                    InlineText::from_str_trunc("Select a piece with Space")
                }
            } else {
                status_detail(view.game)
            };
            buf.write_str(x, y + 1, w, line2.as_str(), Style::plain().dim());
        }
        return;
    };
    let mut line1 = InlineText::<64>::new();
    format_ply_prefix(&mut line1, hist.len(), last.side, false);
    let _ = write!(
        line1,
        " {} ({})",
        last.notation.as_str(),
        view.game.side_label(last.side)
    );
    buf.write_str(x, y, w, line1.as_str(), Style::plain().bold());
    if h >= 2 {
        let (detail, fg) = format_event_detail(last, view.game, view.glyphs);
        buf.write_str(x, y + 1, w, detail.as_str(), Style::plain().with_fg(fg));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_history_compact(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: usize,
    offset: usize,
    hist: &[MoveRecord],
) {
    if hist.is_empty() {
        buf.write_str(x, y, w, "No moves yet.", Style::plain().dim());
        return;
    }
    let total_pairs = hist.len().div_ceil(2);
    let mut line = InlineText::<64>::new();
    for row in 0..h {
        let pair = offset + row;
        if pair >= total_pairs {
            break;
        }
        line.clear();
        let w_mv = hist[pair * 2].notation.as_str();
        if pair * 2 + 1 < hist.len() {
            let b_mv = hist[pair * 2 + 1].notation.as_str();
            let _ = write!(line, "{:>2}. {:<8} {}", pair + 1, w_mv, b_mv);
        } else {
            let _ = write!(line, "{:>2}. {}", pair + 1, w_mv);
        }
        let st = if pair + 1 == total_pairs {
            Style::plain().with_fg(ACCENT_FG).bold()
        } else {
            Style::plain()
        };
        buf.write_str(x, y + row as u16, w, line.as_str(), st);
    }
}

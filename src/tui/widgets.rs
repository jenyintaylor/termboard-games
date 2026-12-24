//! Minimal dark-slate bottom status lines and shared palette constants.

use std::fmt::Write as _;

use crate::core::{GameMode, InlineText, Side};

use super::render::{GlyphMode, Layout, RenderView};
use super::surface::{Color, ScreenBuffer, Style};

pub use super::modals::{
    render_drop_modal, render_help_modal, render_mode_modal, render_promotion_modal,
};

/// Theme-native highlight color for cursor and selection accents (ANSI yellow).
pub const CURSOR_FG: Color = Color::Ansi(3);
/// Theme-native accent color for labels and borders (ANSI cyan).
pub const ACCENT_FG: Color = Color::Ansi(6);
/// Theme-native positive indicator color (ANSI green).
pub const GOOD_FG: Color = Color::Ansi(2);
/// Theme-native warning / pause / win highlight color (ANSI yellow).
pub const WARN_FG: Color = Color::Ansi(3);
/// Theme-native alert color for check and captures (ANSI red).
pub const ALERT_FG: Color = Color::Ansi(1);

/// Renders the compact bottom move list, status feedback, and quiet metadata strip.
pub fn render_bottom_strip(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    layout: &Layout,
    view: &RenderView<'_>,
) {
    let hint_y = h.saturating_sub(1);
    let status_y = h.saturating_sub(2);
    let moves_y = h.saturating_sub(3);
    let total_w = if layout.has_panel() {
        layout
            .panel_x
            .saturating_add(layout.panel_w)
            .saturating_sub(layout.board_x)
    } else {
        layout.board_w
    };
    let align_x = if w >= 32 && total_w + 4 <= w {
        layout.board_x
    } else {
        1
    };
    let span_w = if layout.has_panel() && align_x == layout.board_x {
        total_w.min(w.saturating_sub(align_x.saturating_add(1)))
    } else {
        w.saturating_sub(align_x.saturating_add(1))
    };

    let content_bottom = if layout.has_panel() {
        layout.file_y.max(
            layout
                .panel_y
                .saturating_add(layout.panel_h)
                .saturating_sub(1),
        )
    } else {
        layout.file_y
    };

    if !layout.has_panel() && moves_y > content_bottom {
        render_recent_moves(buf, align_x, moves_y, span_w, view);
    }

    if status_y > content_bottom {
        render_status_line(buf, align_x, status_y, span_w, view);
    }

    render_meta_line(buf, align_x, hint_y, span_w, view);
}

fn render_recent_moves(buf: &mut ScreenBuffer, x: u16, y: u16, max_w: u16, view: &RenderView<'_>) {
    let game = view.game;
    let hist = game.history();
    let first_hand = game.board().reserve_slots(Side::First);
    let second_hand = game.board().reserve_slots(Side::Second);
    if hist.is_empty() && first_hand.is_empty() && second_hand.is_empty() {
        return;
    }

    let mut line = InlineText::<128>::new();
    for (side, slots) in [(Side::First, first_hand), (Side::Second, second_hand)] {
        if !slots.is_empty() {
            let _ = write!(line, "{}:", game.side_label(side));
            for slot in slots {
                match view.glyphs {
                    GlyphMode::Nerd => {
                        let _ = write!(line, " {}x{}", slot.piece.nerd, slot.count);
                    }
                    GlyphMode::Unicode => {
                        let _ = write!(line, " {}x{}", slot.piece.unicode, slot.count);
                    }
                    GlyphMode::Ascii => {
                        let _ = write!(line, " {}x{}", slot.piece.ascii, slot.count);
                    }
                }
            }
            line.push_str("  ");
        }
    }

    if !hist.is_empty() {
        let total_pairs = hist.len().div_ceil(2);
        let budget = (max_w as usize).saturating_sub(line.len());
        let est_pairs = (budget / 14).max(1).min(total_pairs);
        let start_pair = total_pairs.saturating_sub(est_pairs);
        if start_pair > 0 {
            line.push_str("... ");
        }
        for pair in start_pair..total_pairs {
            if pair > start_pair {
                line.push_str("  ");
            }
            let w_mv = hist[pair * 2].notation.as_str();
            if pair * 2 + 1 < hist.len() {
                let b_mv = hist[pair * 2 + 1].notation.as_str();
                let _ = write!(line, "{}. {} {}", pair + 1, w_mv, b_mv);
            } else {
                let _ = write!(line, "{}. {}", pair + 1, w_mv);
            }
        }
    }

    buf.write_str(x, y, max_w, line.as_str(), Style::plain());
}

fn render_status_line(buf: &mut ScreenBuffer, x: u16, y: u16, max_w: u16, view: &RenderView<'_>) {
    let game = view.game;
    let board = game.board();
    let cur_sq = board.format_coord(view.cursor);

    let mut line = InlineText::<128>::new();
    let style = if let Some(drop_pv) = view.drop_piece {
        if !view.status_note.is_empty() {
            line.push_str(view.status_note);
        } else {
            let _ = write!(
                line,
                "Drop {} -> {} ({} legal) — hjkl+Space, u/Esc cancel",
                drop_pv.name,
                cur_sq.as_str(),
                view.legal_targets.len()
            );
        }
        Style::plain().with_fg(GOOD_FG).bold()
    } else if let Some(sel) = view.selected {
        let sel_sq = board.format_coord(sel);
        if !view.status_note.is_empty() && !view.status_note.starts_with("hjkl:") {
            line.push_str(view.status_note);
        } else {
            let _ = write!(
                line,
                "Select: {} ({} legal)",
                sel_sq.as_str(),
                view.legal_targets.len()
            );
        }
        Style::plain().with_fg(GOOD_FG).bold()
    } else if !view.status_note.is_empty() && !view.status_note.starts_with("hjkl:") {
        if let Some(pv) = board.piece_at_view(view.cursor) {
            let _ = write!(
                line,
                "Cursor: {} ({} {}) | {}",
                cur_sq.as_str(),
                game.side_label(pv.side),
                pv.name,
                view.status_note
            );
        } else {
            let _ = write!(
                line,
                "Cursor: {} (empty) | {}",
                cur_sq.as_str(),
                view.status_note
            );
        }
        Style::plain()
    } else {
        if let Some(pv) = board.piece_at_view(view.cursor) {
            if max_w >= 26 {
                let _ = write!(
                    line,
                    "Cursor: {} ({} {})",
                    cur_sq.as_str(),
                    game.side_label(pv.side),
                    pv.name
                );
            } else {
                let _ = write!(
                    line,
                    "{}: {} {}",
                    cur_sq.as_str(),
                    game.side_label(pv.side),
                    pv.name
                );
            }
        } else if max_w >= 22 {
            let _ = write!(line, "Cursor: {} (empty)", cur_sq.as_str());
        } else {
            let _ = write!(line, "{}: empty", cur_sq.as_str());
        }
        Style::plain().with_fg(CURSOR_FG)
    };

    buf.write_str(x, y, max_w, line.as_str(), style);
}

fn render_meta_line(buf: &mut ScreenBuffer, x: u16, y: u16, max_w: u16, view: &RenderView<'_>) {
    let game = view.game;
    let mut left = InlineText::<96>::new();
    let _ = write!(left, "Ply: {}", game.ply_count());

    if let Some(tel) = game.telemetry() {
        let _ = write!(left, "  {}", tel.summary_line.as_str());
    } else {
        let delta = game.captured_material_delta();
        if delta > 0 {
            let _ = write!(left, "  +{} {}", delta, game.side_label(Side::First));
        } else if delta < 0 {
            let _ = write!(left, "  +{} {}", -delta, game.side_label(Side::Second));
        } else {
            left.push_str("  even");
        }
    }

    if let Some(stats) = view.last_stats {
        let sign = if stats.score_cp >= 0 { "+" } else { "-" };
        let abs_cp = stats.score_cp.unsigned_abs();
        let _ = write!(
            left,
            "  | Engine d{} {}n {}{}.{:02} {}ms",
            stats.depth,
            stats.nodes,
            sign,
            abs_cp / 100,
            abs_cp % 100,
            stats.elapsed_ms
        );
    }

    if view.mode == GameMode::EvE {
        let state = if view.eve_paused { "paused" } else { "run" };
        let _ = write!(left, "  | EvE {} {}ms", state, view.eve_delay_ms);
    }

    let dim = Style::plain().dim();
    buf.write_str(x, y, max_w, left.as_str(), dim);

    let full_hint = if game.supports_drops() {
        "d drop  i rules  g menu  ? help  q quit"
    } else if game.supports_pass() {
        "x pass  i rules  g menu  ? help  q quit"
    } else {
        "i rules  g menu  ? help  q quit"
    };
    let short_hint = "? help  m mode  q quit";
    let hint = if max_w > left.len() as u16 + full_hint.len() as u16 + 3 {
        full_hint
    } else {
        short_hint
    };
    let hint_len = hint.len() as u16;
    if max_w > left.len() as u16 + hint_len + 3 {
        let rx = x + max_w - hint_len;
        buf.write_str(rx, y, hint_len, hint, dim);
    }
}

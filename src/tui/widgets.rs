//! Minimal pure-ASCII bottom status lines and centered modal overlay widgets.

use std::fmt::Write as _;

use crate::core::{GameMode, InlineText, PromotionChoice, Side};

use super::render::{format_coord, GlyphMode, Layout, RenderView};
use super::surface::{Color, ScreenBuffer, Style};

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

    if moves_y > layout.file_y {
        render_recent_moves(buf, align_x, moves_y, span_w, view);
    }

    if status_y > layout.file_y {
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
    let geom = game.board().geometry();
    let cur_sq = format_coord(view.cursor, geom.rows);

    let mut line = InlineText::<128>::new();
    let style = if let Some(sel) = view.selected {
        let sel_sq = format_coord(sel, geom.rows);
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
        if let Some(pv) = game.board().piece_at_view(view.cursor) {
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
        if let Some(pv) = game.board().piece_at_view(view.cursor) {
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

    let delta = game.captured_material_delta();
    if delta > 0 {
        let _ = write!(left, "  +{} {}", delta, game.side_label(Side::First));
    } else if delta < 0 {
        let _ = write!(left, "  +{} {}", -delta, game.side_label(Side::Second));
    } else {
        left.push_str("  even");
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

    let hint = "? help  m mode  q quit";
    let hint_len = hint.len() as u16;
    if max_w > left.len() as u16 + hint_len + 3 {
        let rx = x + max_w - hint_len;
        buf.write_str(rx, y, hint_len, hint, dim);
    }
}

/// Renders the keyboard promotion choice overlay.
pub fn render_promotion_modal(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    choices: &[PromotionChoice],
    glyphs: GlyphMode,
) {
    let mw = 40u16.min(w.saturating_sub(2));
    let mh = (choices.len() as u16 + 5).min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain();
    let border = bg.with_fg(WARN_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(
        x,
        y,
        mw,
        mh,
        "PROMOTE PIECE",
        border,
        border.bold(),
        glyphs.is_ascii(),
    );

    let mut line = InlineText::<48>::new();
    for (idx, choice) in choices.iter().enumerate() {
        line.clear();
        let sym = match glyphs {
            GlyphMode::Nerd => InlineText::from_str_trunc(choice.nerd),
            GlyphMode::Unicode => InlineText::from_str_trunc(choice.unicode),
            GlyphMode::Ascii => {
                let mut s = InlineText::<4>::new();
                s.push_char(choice.ascii);
                s
            }
        };
        let _ = write!(
            line,
            "[{}/{}] {}  {}",
            idx + 1,
            choice.key,
            sym.as_str(),
            choice.label
        );
        buf.write_str(
            x + 3,
            y + 2 + idx as u16,
            mw.saturating_sub(6),
            line.as_str(),
            bg.bold(),
        );
    }
    buf.write_str(
        x + 3,
        y + mh - 2,
        mw.saturating_sub(6),
        "[u/Esc] Cancel",
        bg.dim(),
    );
}

/// Renders the three-mode selector overlay (`HvH`, `EvH`, `EvE`).
pub fn render_mode_modal(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    current: GameMode,
    first_label: &str,
    second_label: &str,
    ascii: bool,
) {
    let mw = 44u16.min(w.saturating_sub(2));
    let mh = 9u16.min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain();
    let border = bg.with_fg(ACCENT_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "SELECT MODE", border, border.bold(), ascii);

    let mut lbl2 = InlineText::<44>::new();
    let _ = write!(lbl2, "[2] EvH - Human ({}) vs Engine", first_label);
    let mut lbl3 = InlineText::<44>::new();
    let _ = write!(lbl3, "[3] EvH - Engine vs Human ({})", second_label);

    let entries = [
        (GameMode::HvH, "[1] HvH - Human vs Human"),
        (
            GameMode::EvH {
                human_side: Side::First,
            },
            lbl2.as_str(),
        ),
        (
            GameMode::EvH {
                human_side: Side::Second,
            },
            lbl3.as_str(),
        ),
        (GameMode::EvE, "[4] EvE - Engine vs Engine"),
    ];
    for (i, (mode, label)) in entries.iter().enumerate() {
        let st = if *mode == current {
            bg.with_fg(GOOD_FG).bold()
        } else {
            bg
        };
        buf.write_str(x + 3, y + 2 + i as u16, mw.saturating_sub(6), label, st);
    }
    buf.write_str(
        x + 3,
        y + mh - 2,
        mw.saturating_sub(6),
        "[u/Esc] Cancel",
        bg.dim(),
    );
}

/// Renders the full keyboard reference overlay on demand (`?`).
pub fn render_help_modal(buf: &mut ScreenBuffer, w: u16, h: u16, ascii: bool) {
    let mw = 60u16.min(w.saturating_sub(2));
    let mh = 13u16.min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain();
    let border = bg.with_fg(ACCENT_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "CONTROLS", border, border.bold(), ascii);

    let lines = [
        "hjkl / Arrows : Cursor / legal targets / scroll panel",
        "H J K L       : Focus board <-> right panel sections",
        "Space         : Select / confirm / expand section",
        "u / Esc       : Unselect / collapse / back / close",
        "m             : Switch mode (HvH/EvH/EvE)",
        "p / n         : Pause or step EvE play",
        "[ / ]         : Slower / faster EvE delay",
        "f / r         : Flip board / Restart match",
        "? / q / C-c   : Toggle help / Quit",
    ];
    for (i, text) in lines.iter().enumerate() {
        if y + 2 + (i as u16) < y + mh - 1 {
            buf.write_str(x + 2, y + 2 + i as u16, mw.saturating_sub(4), text, bg);
        }
    }
}

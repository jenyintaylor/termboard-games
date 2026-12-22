//! Side HUD card, move history, reserve display, and centered modal overlay widgets.

use std::fmt::Write as _;

use crate::core::{GameMode, InlineText, PromotionChoice, Side};

use super::render::{format_coord, Layout, RenderView};
use super::surface::{Color, ScreenBuffer, Style};

/// Highlight foreground color for the cursor and selection accents.
pub const CURSOR_FG: Color = Color::Indexed(220);
/// Accent color used for borders and telemetry headers.
pub const ACCENT_FG: Color = Color::Indexed(110);
/// Positive status indicator color.
pub const GOOD_FG: Color = Color::Indexed(114);
/// Warning / pause / win highlight color.
pub const WARN_FG: Color = Color::Indexed(214);
/// Alert color for check states.
pub const ALERT_FG: Color = Color::Indexed(203);

/// Renders the polymorphic side match HUD panel without allocating.
pub fn render_hud(buf: &mut ScreenBuffer, layout: &Layout, h: u16, view: &RenderView<'_>) {
    let x = layout.hud_x;
    let w = layout.hud_w;
    let inner_x = x + 2;
    let inner_w = w.saturating_sub(4);
    let max_y = h.saturating_sub(2);
    let hud_h = max_y.saturating_sub(layout.board_y);
    if hud_h < 10 {
        return;
    }

    let accent = Style::plain().with_fg(ACCENT_FG);
    buf.draw_box(
        x,
        layout.board_y,
        w,
        hud_h,
        "MATCH",
        accent,
        accent.bold(),
        view.ascii,
    );

    let mut y = layout.board_y + 1;
    let game = view.game;
    let active = game.side_to_move();
    let terminal = game.status().is_terminal();

    let mut line = InlineText::<64>::new();
    let w_mark = if active == Side::First && !terminal {
        ">"
    } else {
        " "
    };
    let b_mark = if active == Side::Second && !terminal {
        ">"
    } else {
        " "
    };
    let _ = write!(
        line,
        "{} {}: {}",
        w_mark,
        game.side_label(Side::First),
        view.first_name
    );
    buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain().bold());
    y += 1;

    line.clear();
    let _ = write!(
        line,
        "{} {}: {}",
        b_mark,
        game.side_label(Side::Second),
        view.second_name
    );
    buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain().bold());
    y += 1;

    line.clear();
    let delta = game.captured_material_delta();
    if delta > 0 {
        let _ = write!(
            line,
            "Mat: +{} {}  Ply: {}",
            delta,
            game.side_label(Side::First),
            game.ply_count()
        );
    } else if delta < 0 {
        let _ = write!(
            line,
            "Mat: +{} {}  Ply: {}",
            -delta,
            game.side_label(Side::Second),
            game.ply_count()
        );
    } else {
        let _ = write!(line, "Material: Even  Ply: {}", game.ply_count());
    }
    buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain().dim());
    y += 1;

    let geom = game.board().geometry();
    let cur_sq = format_coord(view.cursor, geom.rows);
    line.clear();
    if let Some(pv) = game.board().piece_at_view(view.cursor) {
        let _ = write!(
            line,
            "Cursor: {} ({} {})",
            cur_sq.as_str(),
            game.side_label(pv.side),
            pv.name
        );
    } else {
        let _ = write!(line, "Cursor: {} (empty)", cur_sq.as_str());
    }
    buf.write_str(
        inner_x,
        y,
        inner_w,
        line.as_str(),
        Style::plain().with_fg(CURSOR_FG),
    );
    y += 1;

    line.clear();
    if let Some(sel) = view.selected {
        let sel_sq = format_coord(sel, geom.rows);
        let _ = write!(
            line,
            "Select: {} ({} legal)",
            sel_sq.as_str(),
            view.legal_targets.len()
        );
        buf.write_str(
            inner_x,
            y,
            inner_w,
            line.as_str(),
            Style::plain().with_fg(GOOD_FG).bold(),
        );
    } else {
        let _ = write!(line, "Select: none (Space to pick)");
        buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain().dim());
    }
    y += 1;

    for side in [Side::First, Side::Second] {
        let slots = game.board().reserve_slots(side);
        if !slots.is_empty() && y + 3 < max_y {
            line.clear();
            let _ = write!(line, "{} hand:", game.side_label(side));
            for slot in slots {
                if view.ascii {
                    let _ = write!(line, " {}x{}", slot.piece.ascii, slot.count);
                } else {
                    let _ = write!(line, " {}x{}", slot.piece.unicode, slot.count);
                }
            }
            buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain().dim());
            y += 1;
        }
    }

    if let Some(stats) = view.last_stats {
        line.clear();
        let sign = if stats.score_cp >= 0 { "+" } else { "-" };
        let abs_cp = stats.score_cp.unsigned_abs();
        let _ = write!(
            line,
            "AI d{} {}n {}{}.{:02} {}ms",
            stats.depth,
            stats.nodes,
            sign,
            abs_cp / 100,
            abs_cp % 100,
            stats.elapsed_ms
        );
        buf.write_str(inner_x, y, inner_w, line.as_str(), accent);
        y += 1;
    }

    if view.mode == GameMode::AvA && y + 1 < max_y {
        line.clear();
        let state = if view.ava_paused { "PAUSED" } else { "RUNNING" };
        let _ = write!(line, "AvA: {}  delay {}ms", state, view.ava_delay_ms);
        buf.write_str(
            inner_x,
            y,
            inner_w,
            line.as_str(),
            Style::plain().with_fg(WARN_FG),
        );
        y += 1;
    }

    let controls_lines = if hud_h >= 20 { 5 } else { 2 };
    let hist_end = (layout.board_y + hud_h).saturating_sub(controls_lines + 2);
    if y + 2 < hist_end {
        y += 1;
        buf.write_str(inner_x, y, inner_w, "Moves:", accent.bold());
        y += 1;
        let hist = game.history();
        let total_pairs = hist.len().div_ceil(2);
        let avail = (hist_end - y) as usize;
        let start_pair = total_pairs.saturating_sub(avail);
        for pair in start_pair..total_pairs {
            line.clear();
            let w_mv = hist[pair * 2].notation.as_str();
            if pair * 2 + 1 < hist.len() {
                let b_mv = hist[pair * 2 + 1].notation.as_str();
                let _ = write!(line, "{:>2}. {:<7} {}", pair + 1, w_mv, b_mv);
            } else {
                let _ = write!(line, "{:>2}. {}", pair + 1, w_mv);
            }
            buf.write_str(inner_x, y, inner_w, line.as_str(), Style::plain());
            y += 1;
        }
    }

    let ctrl_y = (layout.board_y + hud_h).saturating_sub(controls_lines + 1);
    if ctrl_y > y {
        let dim = Style::plain().dim();
        buf.write_str(inner_x, ctrl_y, inner_w, "hjkl:move  Space:pick/act", dim);
        if controls_lines >= 2 {
            buf.write_str(
                inner_x,
                ctrl_y + 1,
                inner_w,
                "u:unselect m:mode  q:quit",
                dim,
            );
        }
        if controls_lines >= 5 {
            buf.write_str(
                inner_x,
                ctrl_y + 2,
                inner_w,
                "p:pause    n:step  []:spd",
                dim,
            );
            buf.write_str(
                inner_x,
                ctrl_y + 3,
                inner_w,
                "f:flip     r:reset ?:help",
                dim,
            );
        }
    }
}

/// Renders the keyboard promotion choice overlay.
pub fn render_promotion_modal(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    choices: &[PromotionChoice],
    ascii: bool,
) {
    let mw = 46u16.min(w.saturating_sub(2));
    let mh = (choices.len() as u16 + 5).min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain()
        .with_bg(Color::Indexed(236))
        .with_fg(Color::Indexed(255));
    let border = bg.with_fg(WARN_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "PROMOTE PIECE", border, border.bold(), ascii);

    let mut line = InlineText::<48>::new();
    for (idx, choice) in choices.iter().enumerate() {
        line.clear();
        let sym = if ascii {
            let mut s = InlineText::<4>::new();
            s.push_char(choice.ascii);
            s
        } else {
            InlineText::from_str_trunc(choice.unicode)
        };
        let _ = write!(
            line,
            "[{}/{}]  {}  {}",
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
        "[u / Esc] Cancel",
        bg.dim(),
    );
}

/// Renders the three-mode selector overlay (`HvH`, `AvH`, `AvA`).
pub fn render_mode_modal(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    current: GameMode,
    first_label: &str,
    second_label: &str,
    ascii: bool,
) {
    let mw = 46u16.min(w.saturating_sub(2));
    let mh = 9u16.min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain()
        .with_bg(Color::Indexed(236))
        .with_fg(Color::Indexed(255));
    let border = bg.with_fg(ACCENT_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "SELECT MODE", border, border.bold(), ascii);

    let mut lbl2 = InlineText::<44>::new();
    let _ = write!(lbl2, "[2] AvH  - Human ({}) vs Agent", first_label);
    let mut lbl3 = InlineText::<44>::new();
    let _ = write!(lbl3, "[3] AvH  - Agent vs Human ({})", second_label);

    let entries = [
        (GameMode::HvH, "[1] HvH  - Human vs Human"),
        (
            GameMode::AvH {
                human_side: Side::First,
            },
            lbl2.as_str(),
        ),
        (
            GameMode::AvH {
                human_side: Side::Second,
            },
            lbl3.as_str(),
        ),
        (GameMode::AvA, "[4] AvA  - Agent vs Agent"),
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
        "[u / Esc] Cancel",
        bg.dim(),
    );
}

/// Renders the full keyboard reference overlay.
pub fn render_help_modal(buf: &mut ScreenBuffer, w: u16, h: u16, ascii: bool) {
    let mw = 52u16.min(w.saturating_sub(2));
    let mh = 13u16.min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain()
        .with_bg(Color::Indexed(236))
        .with_fg(Color::Indexed(255));
    let border = bg.with_fg(ACCENT_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "CONTROLS", border, border.bold(), ascii);

    let lines = [
        "h j k l / Arrows : Move board cursor",
        "Space            : Select piece / Confirm move",
        "u / Esc          : Unselect piece / Close dialog",
        "m                : Switch mode (HvH / AvH / AvA)",
        "p                : Pause or resume AvA play",
        "n                : Step one move when AvA paused",
        "[ / ]            : Slower / faster AvA cadence",
        "f / r            : Flip board / Restart match",
        "? / q / Ctrl-C   : Toggle help / Quit cleanly",
    ];
    for (i, text) in lines.iter().enumerate() {
        if y + 2 + (i as u16) < y + mh - 1 {
            buf.write_str(x + 2, y + 2 + i as u16, mw.saturating_sub(4), text, bg);
        }
    }
}

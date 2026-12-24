//! Zero-allocation scrollable per-game Instructions viewer with tab switching and text wrapping.

use std::fmt::Write as _;

use crate::core::{GameDescriptor, GameInstructions, InlineText};

use super::menu_render::{draw_card_divider, render_too_small_box};
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, CURSOR_FG, GOOD_FG};

/// Minimum viewport width required to render the Instructions viewer cleanly.
pub const MIN_INSTR_W: u16 = 48;
/// Minimum viewport height required to render the Instructions viewer cleanly.
pub const MIN_INSTR_H: u16 = 14;

/// Computes `(total_wrapped_rows, visible_rows)` for `doc` at viewport `(w, h)` without allocating.
pub fn instructions_scroll_bounds(doc: &GameInstructions, w: u16, h: u16) -> (usize, usize) {
    if w < MIN_INSTR_W || h < MIN_INSTR_H {
        return (0, 0);
    }
    let card_w = 78u16.min(w.saturating_sub(2));
    let card_h = h.saturating_sub(2).min(30);
    let inner_w = card_w.saturating_sub(4) as usize;
    let visible = card_h.saturating_sub(6) as usize;
    let total = count_instruction_rows(doc, inner_w);
    (total, visible)
}

/// Splits `text` into `(line, rest)` fitting within `max_cols` display columns without allocating.
pub fn next_wrapped_slice(text: &str, max_cols: usize) -> (&str, &str) {
    let trimmed = text.trim_start_matches(' ');
    if trimmed.is_empty() || max_cols == 0 {
        return ("", "");
    }
    let mut last_space_byte: Option<usize> = None;
    let mut split_byte = trimmed.len();

    for (cols, (byte_idx, ch)) in trimmed.char_indices().enumerate() {
        if cols >= max_cols {
            split_byte = byte_idx;
            break;
        }
        if ch == ' ' {
            last_space_byte = Some(byte_idx);
        }
    }

    if split_byte == trimmed.len() {
        return (trimmed, "");
    }

    if let Some(sp) = last_space_byte {
        if sp > 0 {
            let line = trimmed[..sp].trim_end_matches(' ');
            let rest = trimmed[sp..].trim_start_matches(' ');
            return (line, rest);
        }
    }

    let line = &trimmed[..split_byte];
    let rest = &trimmed[split_byte..];
    (line, rest)
}

/// Counts total wrapped rows required to render `doc` inside `max_cols` columns.
pub fn count_instruction_rows(doc: &GameInstructions, max_cols: usize) -> usize {
    if max_cols < 8 {
        return 0;
    }
    let mut rows = 0usize;
    if !doc.subtitle.is_empty() {
        rows += count_wrapped_text(doc.subtitle, max_cols) + 1;
    }
    for (idx, sec) in doc.sections.iter().enumerate() {
        if idx > 0 {
            rows += 1;
        }
        rows += 1;
        for &line in sec.lines {
            let is_bullet = line.starts_with("- ");
            let body = if is_bullet { &line[2..] } else { line };
            let wrap_w = if is_bullet {
                max_cols.saturating_sub(2)
            } else {
                max_cols
            };
            rows += count_wrapped_text(body, wrap_w.max(6));
        }
    }
    rows
}

fn count_wrapped_text(text: &str, max_cols: usize) -> usize {
    let mut rest = text.trim_start_matches(' ');
    if rest.is_empty() {
        return 1;
    }
    let mut count = 0usize;
    while !rest.is_empty() {
        let (_line, next) = next_wrapped_slice(rest, max_cols);
        count += 1;
        rest = next;
    }
    count
}

/// Renders the tabbed, scrollable Instructions viewer; returns `false` when viewport is too small.
pub fn render_instructions(
    buf: &mut ScreenBuffer,
    catalog: &[GameDescriptor],
    active_doc: &GameInstructions,
    active_tab: usize,
    scroll: usize,
    ascii: bool,
) -> bool {
    buf.clear(Style::plain());
    let w = buf.width();
    let h = buf.height();
    if w < MIN_INSTR_W || h < MIN_INSTR_H {
        render_too_small_box(buf, w, h, MIN_INSTR_W, MIN_INSTR_H);
        return false;
    }

    let card_w = 78u16.min(w.saturating_sub(2));
    let card_h = h.saturating_sub(2).min(30);
    let cx = w.saturating_sub(card_w) / 2;
    let cy = h.saturating_sub(card_h.saturating_add(1)) / 2;
    let inner_x = cx + 2;
    let inner_w = card_w.saturating_sub(4);
    let visible = card_h.saturating_sub(6) as usize;
    let total = count_instruction_rows(active_doc, inner_w as usize);
    let clamped = scroll.min(total.saturating_sub(visible));

    let mut title = InlineText::<64>::new();
    if total > visible && visible > 0 {
        let s = clamped + 1;
        let e = (clamped + visible).min(total);
        let _ = write!(
            title,
            "INSTRUCTIONS: {} [{}-{}/{}]",
            active_doc.tab_label, s, e, total
        );
    } else {
        let _ = write!(title, "INSTRUCTIONS: {}", active_doc.title);
    }
    let border = Style::plain().with_fg(ACCENT_FG);
    buf.draw_box(
        cx,
        cy,
        card_w,
        card_h,
        title.as_str(),
        border,
        border.bold(),
        ascii,
    );

    draw_tab_strip(buf, inner_x, cy + 1, inner_w, catalog, active_tab);
    draw_card_divider(buf, cx, cy + 2, card_w, Style::plain().dim(), ascii);

    let body_y = cy + 3;
    stream_instruction_rows(
        buf, inner_x, body_y, inner_w, visible, clamped, active_doc, ascii,
    );

    let div_y = cy + card_h - 3;
    draw_card_divider(buf, cx, div_y, card_w, Style::plain().dim(), ascii);

    let status_y = cy + card_h - 2;
    let mut scroll_hint = InlineText::<48>::new();
    let has_up = clamped > 0;
    let has_down = clamped + visible < total;
    if has_up || has_down {
        let up_s = if ascii { "^" } else { "▲" };
        let dn_s = if ascii { "v" } else { "▼" };
        if has_up && has_down {
            let _ = write!(scroll_hint, "{} {} scroll with j/k", up_s, dn_s);
        } else if has_down {
            let _ = write!(scroll_hint, "{} more below (j/k)", dn_s);
        } else {
            let _ = write!(scroll_hint, "{} more above (j/k)", up_s);
        }
        buf.write_str(
            inner_x,
            status_y,
            inner_w,
            scroll_hint.as_str(),
            Style::plain().with_fg(CURSOR_FG),
        );
    } else {
        buf.write_str(
            inner_x,
            status_y,
            inner_w,
            active_doc.title,
            Style::plain().dim(),
        );
    }

    let back_hint = "u/Esc/i: back";
    let bh_w = back_hint.len() as u16;
    if inner_w > bh_w + 22 {
        buf.write_str(
            inner_x + inner_w - bh_w,
            status_y,
            bh_w,
            back_hint,
            Style::plain().with_fg(ACCENT_FG),
        );
    }

    let footer = if catalog.len() > 1 {
        "h/l or 1-3: switch game   j/k: scroll   u/Esc/i: back   q: quit"
    } else {
        "j/k: scroll   u/Esc/i: back   q: quit"
    };
    let fy = (cy + card_h).min(h.saturating_sub(1));
    let fx = w.saturating_sub(footer.len() as u16) / 2;
    buf.write_str(fx, fy, w.saturating_sub(2), footer, Style::plain().dim());
    true
}

fn draw_tab_strip(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    catalog: &[GameDescriptor],
    active_tab: usize,
) {
    let mut px = x;
    let max_x = x + w;
    for (idx, desc) in catalog.iter().enumerate() {
        let active = idx == active_tab;
        let mut pill = InlineText::<24>::new();
        if active {
            let _ = write!(pill, "[{}] {}", idx + 1, desc.tab_title());
        } else {
            let _ = write!(pill, " {}  {}", idx + 1, desc.tab_title());
        }
        let pw = pill.as_str().chars().count() as u16;
        let st = if active {
            Style::plain().with_fg(GOOD_FG).bold()
        } else {
            Style::plain().dim()
        };
        if px < max_x {
            buf.write_str(px, y, max_x.saturating_sub(px), pill.as_str(), st);
        }
        px = px.saturating_add(pw + 3);
    }
}

trait TabTitle {
    fn tab_title(&self) -> &'static str;
}

impl TabTitle for GameDescriptor {
    #[inline]
    fn tab_title(&self) -> &'static str {
        self.instructions.tab_label
    }
}

#[allow(clippy::too_many_arguments)]
fn stream_instruction_rows(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    visible: usize,
    scroll: usize,
    doc: &GameInstructions,
    ascii: bool,
) {
    let max_cols = w as usize;
    if max_cols < 8 || visible == 0 {
        return;
    }
    let mut row_idx = 0usize;
    let end_row = scroll + visible;
    let mut emit = |prefix: &str, text: &str, prefix_st: Style, text_st: Style| {
        if row_idx >= scroll && row_idx < end_row {
            let dy = (row_idx - scroll) as u16;
            let mut tx = x;
            if !prefix.is_empty() {
                buf.write_str(x, y + dy, w, prefix, prefix_st);
                tx = x.saturating_add(prefix.chars().count() as u16);
            }
            let rem = w.saturating_sub(tx.saturating_sub(x));
            buf.write_str(tx, y + dy, rem, text, text_st);
        }
        row_idx += 1;
    };

    if !doc.subtitle.is_empty() {
        let mut rest = doc.subtitle;
        while !rest.is_empty() {
            let (line, next) = next_wrapped_slice(rest, max_cols);
            emit("", line, Style::plain(), Style::plain().dim());
            rest = next;
        }
        emit("", "", Style::plain(), Style::plain());
    }

    let bullet_mark = if ascii { "* " } else { "• " };
    for (s_idx, sec) in doc.sections.iter().enumerate() {
        if s_idx > 0 {
            emit("", "", Style::plain(), Style::plain());
        }
        emit(
            "",
            sec.heading,
            Style::plain(),
            Style::plain().with_fg(ACCENT_FG).bold(),
        );
        for &raw in sec.lines {
            let is_bullet = raw.starts_with("- ");
            let body = if is_bullet { &raw[2..] } else { raw };
            let wrap_w = if is_bullet {
                max_cols.saturating_sub(2).max(6)
            } else {
                max_cols
            };
            let mut rest = body;
            let mut first = true;
            while !rest.is_empty() {
                let (line, next) = next_wrapped_slice(rest, wrap_w);
                if is_bullet {
                    let pfx = if first { bullet_mark } else { "  " };
                    emit(
                        pfx,
                        line,
                        Style::plain().with_fg(CURSOR_FG).bold(),
                        Style::plain(),
                    );
                } else {
                    emit("", line, Style::plain(), Style::plain());
                }
                first = false;
                rest = next;
            }
        }
    }
}

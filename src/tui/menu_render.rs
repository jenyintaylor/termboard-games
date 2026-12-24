//! Centered dark-slate Main Menu renderer and shared `Too small` viewport fallback.

use std::fmt::Write as _;

use crate::core::{GameDescriptor, InlineText};

use super::screen_state::{MenuRow, MenuState};
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, CURSOR_FG, GOOD_FG, WARN_FG};

/// Minimum viewport width required to display the Main Menu cleanly.
pub const MIN_MENU_W: u16 = 52;
/// Minimum viewport height required to display the Main Menu cleanly.
pub const MIN_MENU_H: u16 = 18;

/// Immutable snapshot of Main Menu state rendered with zero heap allocations.
pub struct MenuRenderView<'a> {
    /// Static catalog of registered games.
    pub catalog: &'a [GameDescriptor],
    /// Persistent Main Menu focus and option state.
    pub menu: MenuState,
    /// Whether a match is currently active and resumable.
    pub has_active_match: bool,
    /// Active match game title (used on the Resume badge).
    pub active_game_title: &'a str,
    /// Active match ply count (used on the Resume badge).
    pub active_ply: u32,
    /// Whether ASCII-only chrome is active.
    pub ascii: bool,
}

/// Renders a centered `Too small` viewport message reporting exact minimum bounds.
pub fn render_too_small_box(buf: &mut ScreenBuffer, w: u16, h: u16, min_w: u16, min_h: u16) {
    let mut msg = InlineText::<40>::new();
    let _ = write!(msg, "Too small: {}x{}", w, h);
    let mut hint = InlineText::<40>::new();
    let _ = write!(hint, "Min {}x{} (q:quit)", min_w, min_h);
    let y = h / 2;
    let x1 = w.saturating_sub(msg.len() as u16) / 2;
    let x2 = w.saturating_sub(hint.len() as u16) / 2;
    buf.write_str(
        x1,
        y.saturating_sub(1),
        w,
        msg.as_str(),
        Style::plain().with_fg(WARN_FG).bold(),
    );
    buf.write_str(x2, y, w, hint.as_str(), Style::plain().dim());
}

/// Draws a horizontal divider inside a bordered card (`├────┤` or `+----+`).
pub fn draw_card_divider(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    style: Style,
    ascii: bool,
) {
    if w < 2 {
        return;
    }
    let (l, m, r) = if ascii {
        ('+', '-', '+')
    } else {
        ('├', '─', '┤')
    };
    buf.put(x, y, l, style);
    for cx in (x + 1)..(x + w - 1) {
        buf.put(cx, y, m, style);
    }
    buf.put(x + w - 1, y, r, style);
}

/// Renders the centered dark-slate Main Menu card; returns `false` when viewport is too small.
pub fn render_main_menu(buf: &mut ScreenBuffer, view: &MenuRenderView<'_>) -> bool {
    buf.clear(Style::plain());
    let w = buf.width();
    let h = buf.height();
    if w < MIN_MENU_W || h < MIN_MENU_H {
        render_too_small_box(buf, w, h, MIN_MENU_W, MIN_MENU_H);
        return false;
    }

    let desc = view.catalog.get(view.menu.game_index);
    let has_sizes = desc.is_some_and(|d| !d.board_sizes.is_empty());
    let card_w = 68u16.min(w.saturating_sub(2));
    let mut needed_h = 12u16;
    if has_sizes {
        needed_h += 1;
    }
    if view.has_active_match {
        needed_h += 1;
    }
    if view.catalog.is_empty() {
        needed_h = needed_h.saturating_sub(1);
    }
    let card_h = needed_h.min(h.saturating_sub(2));
    let cx = w.saturating_sub(card_w) / 2;
    let cy = h.saturating_sub(card_h.saturating_add(1)) / 2;
    let inner_x = cx + 2;
    let inner_w = card_w.saturating_sub(4);
    let border = Style::plain().with_fg(ACCENT_FG);

    buf.draw_box(
        cx,
        cy,
        card_w,
        card_h,
        "TERMCHESS",
        border,
        border.bold(),
        view.ascii,
    );

    let title = "T E R M C H E S S";
    let tx = cx + card_w.saturating_sub(title.len() as u16) / 2;
    buf.write_str(
        tx,
        cy + 1,
        inner_w,
        title,
        Style::plain().with_fg(ACCENT_FG).bold(),
    );
    let sub = "Zero-Dependency Multi-Game Terminal Suite";
    let sx = cx + card_w.saturating_sub(sub.len() as u16) / 2;
    buf.write_str(sx, cy + 2, inner_w, sub, Style::plain().dim());

    draw_card_divider(buf, cx, cy + 3, card_w, Style::plain().dim(), view.ascii);

    let mut row_y = cy + 4;
    draw_game_selector(buf, inner_x, row_y, inner_w, view);
    row_y += 1;
    if let Some(d) = desc {
        buf.write_str(
            inner_x + 11,
            row_y,
            inner_w.saturating_sub(11),
            d.subtitle,
            Style::plain().dim(),
        );
    }
    row_y += 1;

    if has_sizes {
        draw_size_selector(buf, inner_x, row_y, inner_w, view);
        row_y += 1;
    }

    draw_mode_selector(buf, inner_x, row_y, inner_w, view);
    row_y += 1;

    draw_card_divider(buf, cx, row_y, card_w, Style::plain().dim(), view.ascii);
    row_y += 1;

    draw_action_row(
        buf,
        inner_x,
        row_y,
        inner_w,
        "Start New Match",
        "[Space/Enter]",
        view.menu.focus == MenuRow::StartMatch,
        true,
        view.ascii,
    );
    row_y += 1;

    if view.has_active_match {
        let mut lbl = InlineText::<48>::new();
        let _ = write!(
            lbl,
            "Resume Match ({} · Ply {})",
            view.active_game_title, view.active_ply
        );
        draw_action_row(
            buf,
            inner_x,
            row_y,
            inner_w,
            lbl.as_str(),
            "[u/Esc]",
            view.menu.focus == MenuRow::ResumeMatch,
            false,
            view.ascii,
        );
        row_y += 1;
    }

    if !view.catalog.is_empty() {
        let mut ilbl = InlineText::<48>::new();
        if let Some(d) = desc {
            let _ = write!(ilbl, "Instructions ({} Rules)", d.title);
        } else {
            ilbl.push_str("Instructions");
        }
        draw_action_row(
            buf,
            inner_x,
            row_y,
            inner_w,
            ilbl.as_str(),
            "[i]",
            view.menu.focus == MenuRow::Instructions,
            false,
            view.ascii,
        );
        row_y += 1;
    }

    draw_action_row(
        buf,
        inner_x,
        row_y,
        inner_w,
        "Quit",
        "[q]",
        view.menu.focus == MenuRow::Quit,
        false,
        view.ascii,
    );

    let footer = if view.has_active_match {
        "j/k: move  h/l: option  Space/Enter: select  i: rules  u/Esc: resume  q: quit"
    } else {
        "j/k: move  h/l: option  Space/Enter: select  i: rules  q: quit"
    };
    let fy = (cy + card_h).min(h.saturating_sub(1));
    let fx = w.saturating_sub(footer.len() as u16) / 2;
    buf.write_str(fx, fy, w.saturating_sub(2), footer, Style::plain().dim());
    true
}

fn draw_row_label(buf: &mut ScreenBuffer, x: u16, y: u16, label: &str, focused: bool, ascii: bool) {
    let ptr = if !focused {
        ' '
    } else if ascii {
        '>'
    } else {
        '▸'
    };
    let st = if focused {
        Style::plain().with_fg(CURSOR_FG).bold()
    } else {
        Style::plain().with_fg(ACCENT_FG)
    };
    buf.put(x, y, ptr, st);
    buf.write_str(x + 2, y, 8, label, st);
}

fn draw_pill(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    max_x: u16,
    text: &str,
    active: bool,
    row_focused: bool,
) -> u16 {
    let mut buf_txt = InlineText::<24>::new();
    if active {
        let _ = write!(buf_txt, "[ {} ]", text);
    } else {
        let _ = write!(buf_txt, "  {}  ", text);
    }
    let width = buf_txt.as_str().chars().count() as u16;
    if x >= max_x {
        return x;
    }
    let st = if active && row_focused {
        Style::plain().with_fg(CURSOR_FG).bold()
    } else if active {
        Style::plain().with_fg(GOOD_FG).bold()
    } else {
        Style::plain().dim()
    };
    buf.write_str(x, y, max_x.saturating_sub(x), buf_txt.as_str(), st);
    x.saturating_add(width + 1)
}

fn draw_game_selector(buf: &mut ScreenBuffer, x: u16, y: u16, w: u16, view: &MenuRenderView<'_>) {
    let focused = view.menu.focus == MenuRow::Game;
    draw_row_label(buf, x, y, "Game", focused, view.ascii);
    let mut px = x + 11;
    let max_x = x + w;
    for (idx, desc) in view.catalog.iter().enumerate() {
        px = draw_pill(
            buf,
            px,
            y,
            max_x,
            desc.title,
            idx == view.menu.game_index,
            focused,
        );
    }
}

fn draw_size_selector(buf: &mut ScreenBuffer, x: u16, y: u16, w: u16, view: &MenuRenderView<'_>) {
    let focused = view.menu.focus == MenuRow::BoardSize;
    draw_row_label(buf, x, y, "Board", focused, view.ascii);
    let Some(desc) = view.catalog.get(view.menu.game_index) else {
        return;
    };
    let mut px = x + 11;
    let max_x = x + w;
    for (idx, &sz) in desc.board_sizes.iter().enumerate() {
        let mut lbl = InlineText::<8>::new();
        let _ = write!(lbl, "{}x{}", sz, sz);
        px = draw_pill(
            buf,
            px,
            y,
            max_x,
            lbl.as_str(),
            idx == view.menu.size_index,
            focused,
        );
    }
}

fn draw_mode_selector(buf: &mut ScreenBuffer, x: u16, y: u16, w: u16, view: &MenuRenderView<'_>) {
    let focused = view.menu.focus == MenuRow::Mode;
    draw_row_label(buf, x, y, "Mode", focused, view.ascii);
    let (s1, s2) = view
        .catalog
        .get(view.menu.game_index)
        .map_or(("Side 1", "Side 2"), |d| (d.first_side, d.second_side));
    let compact = w < 56;
    let mut m1 = InlineText::<16>::new();
    let mut m2 = InlineText::<16>::new();
    if compact {
        let _ = write!(m1, "EvH:{}", s1.chars().next().unwrap_or('1'));
        let _ = write!(m2, "EvH:{}", s2.chars().next().unwrap_or('2'));
    } else {
        let _ = write!(m1, "EvH ({})", s1);
        let _ = write!(m2, "EvH ({})", s2);
    }
    let labels = ["HvH", m1.as_str(), m2.as_str(), "EvE"];
    let mut px = x + 11;
    let max_x = x + w;
    for (idx, lbl) in labels.iter().enumerate() {
        px = draw_pill(buf, px, y, max_x, lbl, idx == view.menu.mode_index, focused);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_action_row(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    label: &str,
    badge: &str,
    focused: bool,
    primary: bool,
    ascii: bool,
) {
    let ptr = if !focused {
        ' '
    } else if ascii {
        '>'
    } else {
        '▸'
    };
    let st = if focused {
        Style::plain().with_fg(CURSOR_FG).bold()
    } else if primary {
        Style::plain().with_fg(GOOD_FG).bold()
    } else {
        Style::plain()
    };
    buf.put(x, y, ptr, st);
    let badge_w = badge.len() as u16;
    let label_max = w.saturating_sub(badge_w + 3);
    buf.write_str(x + 2, y, label_max, label, st);
    if w > badge_w + 6 {
        let bx = x + w - badge_w;
        let bst = if focused {
            Style::plain().with_fg(ACCENT_FG).bold()
        } else {
            Style::plain().dim()
        };
        buf.write_str(bx, y, badge_w, badge, bst);
    }
}

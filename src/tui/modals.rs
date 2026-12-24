//! Centered modal overlays for promotion, reserve hand drops, mode switching, and dynamic help.

use std::fmt::Write as _;

use crate::core::{Game, GameMode, InlineText, PromotionChoice, Side, TopologyKind};

use super::render::GlyphMode;
use super::screen_state::DropList;
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, CURSOR_FG, GOOD_FG, WARN_FG};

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

/// Renders the Shogi hand reserve drop piece picker overlay.
pub fn render_drop_modal(
    buf: &mut ScreenBuffer,
    w: u16,
    h: u16,
    drops: &DropList,
    cursor: usize,
    glyphs: GlyphMode,
) {
    let mw = 46u16.min(w.saturating_sub(2));
    let mh = (drops.len() as u16 + 5).min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain();
    let border = bg.with_fg(GOOD_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(
        x,
        y,
        mw,
        mh,
        "DROP FROM HAND",
        border,
        border.bold(),
        glyphs.is_ascii(),
    );

    let mut line = InlineText::<48>::new();
    let max_rows = mh.saturating_sub(4) as usize;
    for idx in 0..drops.len().min(max_rows) {
        let Some(opt) = drops.get(idx) else {
            continue;
        };
        line.clear();
        let sym = match glyphs {
            GlyphMode::Nerd => InlineText::from_str_trunc(opt.piece.nerd),
            GlyphMode::Unicode => InlineText::from_str_trunc(opt.piece.unicode),
            GlyphMode::Ascii => {
                let mut s = InlineText::<4>::new();
                s.push_char(opt.piece.ascii);
                s
            }
        };
        let ptr = if idx == cursor {
            if glyphs.is_ascii() {
                '>'
            } else {
                '▸'
            }
        } else {
            ' '
        };
        let _ = write!(
            line,
            "{} [{}] {} {:<8} x{}  ({} sq)",
            ptr,
            idx + 1,
            sym.as_str(),
            opt.piece.name,
            opt.count,
            opt.legal_squares
        );
        let st = if idx == cursor {
            bg.with_fg(CURSOR_FG).bold()
        } else {
            bg
        };
        buf.write_str(
            x + 2,
            y + 2 + idx as u16,
            mw.saturating_sub(4),
            line.as_str(),
            st,
        );
    }
    buf.write_str(
        x + 3,
        y + mh - 2,
        mw.saturating_sub(6),
        "[1-7 / j,k+Space] Pick   [u/Esc] Cancel",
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

/// Renders the game-aware keyboard reference overlay on demand (`?`).
pub fn render_help_modal(buf: &mut ScreenBuffer, w: u16, h: u16, game: &dyn Game, ascii: bool) {
    let is_inter = game.board().geometry().topology == TopologyKind::Intersections;
    let mut lines: [&str; 12] = [""; 12];
    let mut len = 0usize;
    lines[len] = "hjkl / Arrows : Cursor / legal targets / scroll panel";
    len += 1;
    lines[len] = "H J K L       : Focus board <-> right panel sections";
    len += 1;
    lines[len] = if is_inter {
        "Space         : Place stone / expand panel section"
    } else {
        "Space         : Select / confirm / expand section"
    };
    len += 1;
    lines[len] = "u / Esc       : Unselect / collapse / back / close";
    len += 1;
    if game.supports_drops() {
        lines[len] = "d             : Drop piece from hand onto legal square";
        len += 1;
    }
    if game.supports_pass() {
        lines[len] = "x             : Pass turn (2 passes score & end)";
        len += 1;
    }
    lines[len] = "m             : Switch mode (HvH/EvH/EvE)";
    len += 1;
    lines[len] = "p / n / [ / ] : Pause, step, slower/faster EvE play";
    len += 1;
    lines[len] = "g / i         : Main Menu / Game Instructions";
    len += 1;
    lines[len] = "f / r / ? / q : Flip / Restart / Help / Quit";
    len += 1;

    let mw = 60u16.min(w.saturating_sub(2));
    let mh = (len as u16 + 4).min(h.saturating_sub(2));
    let x = w.saturating_sub(mw) / 2;
    let y = h.saturating_sub(mh) / 2;
    let bg = Style::plain();
    let border = bg.with_fg(ACCENT_FG);
    buf.fill_rect(x, y, mw, mh, ' ', bg);
    buf.draw_box(x, y, mw, mh, "CONTROLS", border, border.bold(), ascii);

    for (i, &text) in lines[..len].iter().enumerate() {
        if y + 2 + (i as u16) < y + mh - 1 {
            buf.write_str(x + 2, y + 2 + i as u16, mw.saturating_sub(4), text, bg);
        }
    }
}

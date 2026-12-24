//! Multi-tier cell-board piece renderers (directional sprites, micro-tiles, and compact tokens).

use crate::core::{PieceView, Side};

use super::render::GlyphMode;
use super::sprites::{render_sprite_ex, SpriteOptions};
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{ALERT_FG, CURSOR_FG, GOOD_FG};

const BLACK_PIECE_FG: Color = Color::Ansi(6);
const FIRST_KOMA_FG: Color = Color::Ansi(15);
const PROMOTED_FIRST_FG: Color = Color::Indexed(203);
const PROMOTED_SECOND_FG: Color = Color::Indexed(209);
const CARVED_INK_FG: Color = Color::Indexed(233);

/// Visual state flags for rendering a single occupied cell-board square.
#[derive(Copy, Clone)]
pub(crate) struct PieceDrawCtx {
    pub glyphs: GlyphMode,
    pub flipped: bool,
    pub is_cursor: bool,
    pub is_selected: bool,
    pub is_check: bool,
    pub sq_bg: Color,
}

/// Renders a piece inside a cell-board square across sprite, micro-tile, and compact tiers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_cell_piece(
    buf: &mut ScreenBuffer,
    pv: PieceView,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    ch: u16,
    center_dx: u16,
    center_dy: u16,
    ctx: PieceDrawCtx,
) {
    if pv.directional {
        render_directional_piece(buf, pv, sq_x, sq_y, cw, ch, center_dx, center_dy, ctx);
        return;
    }

    let draw_w = (ch.saturating_mul(2)).min(cw);
    let sprite = if ctx.glyphs == GlyphMode::Nerd && ch >= 3 && cw >= 5 {
        pv.sprite_for(draw_w, ch)
    } else {
        None
    };
    if let Some(mask) = sprite {
        let draw_x = sq_x + (cw - draw_w) / 2;
        let pstyle = standard_piece_style(pv, ctx, true);
        render_sprite_ex(
            buf,
            mask,
            draw_x,
            sq_y,
            draw_w,
            ch,
            pstyle,
            ctx.sq_bg,
            SpriteOptions::default(),
        );
        return;
    }

    let glyph = display_glyph(pv, ctx.glyphs);
    let mut pstyle = standard_piece_style(pv, ctx, false);
    if cw < 3 {
        if ctx.is_cursor {
            pstyle = pstyle
                .with_fg(CURSOR_FG)
                .with_bg(ctx.sq_bg)
                .bold()
                .reverse();
        } else if ctx.is_selected {
            pstyle = pstyle.with_fg(GOOD_FG).with_bg(ctx.sq_bg).bold().reverse();
        }
    }
    buf.put(sq_x + center_dx, sq_y + center_dy, glyph, pstyle);
}

#[allow(clippy::too_many_arguments)]
fn render_directional_piece(
    buf: &mut ScreenBuffer,
    pv: PieceView,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    ch: u16,
    center_dx: u16,
    center_dy: u16,
    ctx: PieceDrawCtx,
) {
    let faces_up = (pv.side == Side::First) ^ ctx.flipped;
    let solid_fg = directional_fg(pv, ctx.is_check, ctx.is_selected);
    let ascii = ctx.glyphs.is_ascii();

    if !ascii && ch >= 3 && cw >= 5 {
        let draw_w = (ch.saturating_mul(2)).min(cw);
        if let Some(mask) = pv.sprite_for(draw_w, ch) {
            let draw_x = sq_x + (cw - draw_w) / 2;
            let pstyle = Style::plain().with_fg(solid_fg).with_bg(ctx.sq_bg).bold();
            render_sprite_ex(
                buf,
                mask,
                draw_x,
                sq_y,
                draw_w,
                ch,
                pstyle,
                ctx.sq_bg,
                SpriteOptions {
                    flip_y: !faces_up,
                    transparent_empty: false,
                },
            );
            render_carved_badge(buf, pv.badge, draw_x, sq_y, draw_w, ch, faces_up, solid_fg);
            return;
        }
    }

    if ch == 2 {
        render_directional_micro_tile(buf, pv, sq_x, sq_y, cw, center_dx, faces_up, solid_fg, ctx);
        return;
    }

    render_directional_compact(buf, pv, sq_x, sq_y, cw, center_dy, faces_up, solid_fg, ctx);
}

#[allow(clippy::too_many_arguments)]
fn render_carved_badge(
    buf: &mut ScreenBuffer,
    badge: &str,
    draw_x: u16,
    sq_y: u16,
    draw_w: u16,
    ch: u16,
    faces_up: bool,
    solid_fg: Color,
) {
    if badge.is_empty() {
        return;
    }
    let badge_y = if ch == 3 {
        sq_y + 1
    } else if faces_up {
        sq_y + ch / 2
    } else {
        sq_y + (ch - 1) / 2
    };
    let blen = badge.chars().count() as u16;
    let badge_x = draw_x + draw_w.saturating_sub(blen) / 2;
    let bstyle = Style::plain()
        .with_fg(CARVED_INK_FG)
        .with_bg(solid_fg)
        .bold();
    for (i, ch_b) in badge.chars().enumerate() {
        buf.put(badge_x + i as u16, badge_y, ch_b, bstyle);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_directional_micro_tile(
    buf: &mut ScreenBuffer,
    pv: PieceView,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    center_dx: u16,
    faces_up: bool,
    solid_fg: Color,
    ctx: PieceDrawCtx,
) {
    let ascii = ctx.glyphs.is_ascii();
    let cap_y = if faces_up { sq_y } else { sq_y + 1 };
    let body_y = if faces_up { sq_y + 1 } else { sq_y };
    let cap_style = Style::plain().with_fg(solid_fg).with_bg(ctx.sq_bg).bold();
    let body_style = Style::plain()
        .with_fg(CARVED_INK_FG)
        .with_bg(solid_fg)
        .bold();

    if !ascii && cw >= 5 {
        let tx = sq_x + (cw - 3) / 2;
        let cap = if faces_up {
            ['▗', '█', '▖']
        } else {
            ['▝', '█', '▘']
        };
        for (i, c) in cap.iter().enumerate() {
            buf.put(tx + i as u16, cap_y, *c, cap_style);
        }
        for i in 0..3u16 {
            buf.put(tx + i, body_y, ' ', body_style);
        }
        let blen = pv.badge.chars().count() as u16;
        let bx = tx + 3u16.saturating_sub(blen) / 2;
        for (i, c) in pv.badge.chars().enumerate() {
            buf.put(bx + i as u16, body_y, c, body_style);
        }
        return;
    }

    if !ascii && cw >= 3 {
        let tx = sq_x + cw.saturating_sub(2) / 2;
        let cap = if faces_up {
            ['▟', '▙']
        } else {
            ['▜', '▛']
        };
        buf.put(tx, cap_y, cap[0], cap_style);
        buf.put(tx + 1, cap_y, cap[1], cap_style);
        buf.put(tx, body_y, ' ', body_style);
        buf.put(tx + 1, body_y, ' ', body_style);
        let mut bx = tx;
        if pv.badge.chars().count() == 1 {
            bx = tx;
        }
        for (i, c) in pv.badge.chars().take(2).enumerate() {
            buf.put(bx + i as u16, body_y, c, body_style);
        }
        return;
    }

    let caret = if faces_up { '^' } else { 'v' };
    buf.put(sq_x + center_dx, cap_y, caret, cap_style);
    if cw >= 4 && pv.badge.chars().count() == 2 {
        let bx = sq_x + cw.saturating_sub(2) / 2;
        for (i, c) in pv.badge.chars().enumerate() {
            buf.put(bx + i as u16, body_y, c, cap_style);
        }
    } else {
        buf.put(sq_x + center_dx, body_y, pv.ascii, cap_style);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_directional_compact(
    buf: &mut ScreenBuffer,
    pv: PieceView,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    center_dy: u16,
    faces_up: bool,
    solid_fg: Color,
    ctx: PieceDrawCtx,
) {
    let ascii = ctx.glyphs.is_ascii();
    let caret = if faces_up {
        if ascii {
            '^'
        } else {
            '▲'
        }
    } else if ascii {
        'v'
    } else {
        '▼'
    };
    let mut st = Style::plain().with_fg(solid_fg).with_bg(ctx.sq_bg).bold();
    if cw < 3 {
        if ctx.is_cursor {
            st = st.with_fg(CURSOR_FG).with_bg(ctx.sq_bg).bold().reverse();
        } else if ctx.is_selected {
            st = st.with_fg(GOOD_FG).with_bg(ctx.sq_bg).bold().reverse();
        }
    }
    let y = sq_y + center_dy;
    let blen = pv.badge.chars().count() as u16;
    let total_len = 1 + blen;

    if cw >= total_len + 2 {
        let start_x = sq_x + (cw - total_len) / 2;
        buf.put(start_x, y, caret, st);
        for (i, c) in pv.badge.chars().enumerate() {
            buf.put(start_x + 1 + i as u16, y, c, st);
        }
    } else if cw >= 4 {
        let has_edge = ctx.is_cursor || ctx.is_selected || ctx.is_check;
        if total_len == 3 && !has_edge {
            buf.put(sq_x + 1, y, caret, st);
            for (i, c) in pv.badge.chars().enumerate() {
                buf.put(sq_x + 2 + i as u16, y, c, st);
            }
        } else {
            buf.put(sq_x + 1, y, caret, st);
            buf.put(sq_x + 2, y, pv.ascii, st);
        }
    } else if cw == 3 {
        if ctx.is_cursor || ctx.is_selected || ctx.is_check {
            buf.put(sq_x + 1, y, pv.ascii, st);
        } else {
            buf.put(sq_x, y, caret, st);
            buf.put(sq_x + 1, y, pv.ascii, st);
        }
    } else {
        buf.put(sq_x, y, pv.ascii, st);
        if cw >= 2 {
            buf.put(sq_x + 1, y, caret, st);
        }
    }
}

#[inline]
const fn directional_fg(pv: PieceView, is_check: bool, is_selected: bool) -> Color {
    if is_check {
        return ALERT_FG;
    }
    if is_selected {
        return GOOD_FG;
    }
    if pv.promoted {
        return match pv.side {
            Side::First => PROMOTED_FIRST_FG,
            Side::Second => PROMOTED_SECOND_FG,
        };
    }
    match pv.side {
        Side::First => FIRST_KOMA_FG,
        Side::Second => BLACK_PIECE_FG,
    }
}

#[inline]
fn display_glyph(pv: PieceView, glyphs: GlyphMode) -> char {
    match glyphs {
        GlyphMode::Nerd => pv.nerd.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Unicode => pv.unicode.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Ascii => pv.ascii,
    }
}

fn standard_piece_style(pv: PieceView, ctx: PieceDrawCtx, is_sprite: bool) -> Style {
    if ctx.is_check {
        return Style::plain().with_fg(ALERT_FG).with_bg(ctx.sq_bg).bold();
    }
    if ctx.is_selected {
        let st = Style::plain().with_fg(GOOD_FG).with_bg(ctx.sq_bg).bold();
        return if is_sprite { st } else { st.reverse() };
    }
    match (ctx.glyphs, pv.side) {
        (_, Side::First) => Style::plain().with_bg(ctx.sq_bg).bold(),
        (GlyphMode::Nerd, Side::Second) => {
            Style::plain().with_fg(BLACK_PIECE_FG).with_bg(ctx.sq_bg)
        }
        (_, Side::Second) if pv.sprite.is_none() => {
            Style::plain().with_fg(BLACK_PIECE_FG).with_bg(ctx.sq_bg)
        }
        (_, Side::Second) => Style::plain().with_bg(ctx.sq_bg),
    }
}

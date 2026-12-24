//! Two-pass scaled intersection-grid board renderer (Go) with round sprites, quiet hoshi, and decoupled overlays.

use std::fmt::Write as _;

use crate::core::{Action, Coord, InlineText, PieceView, Side};

use super::layout::intersection_margins;
use super::render::{GlyphMode, Layout, RenderView};
use super::sprites::{render_sprite_ex, SpriteOptions};
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{ALERT_FG, CURSOR_FG, GOOD_FG};

const BLACK_STONE_FG: Color = Color::Ansi(6);
const WHITE_STONE_FG: Color = Color::Ansi(15);
const STAR_POINT_FG: Color = Color::Indexed(245);
const STONE_INK_FG: Color = Color::Indexed(233);

/// Renders an intersection-based board in two passes: unbroken goban grid then transparent stones and overlays.
pub fn render_intersection_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let cw = layout.cell_w;
    let ch = layout.cell_h;
    let (left_pad, _, top_pad, _) = intersection_margins(cw, ch);
    let origin_x = layout.board_x + 2 + left_pad;
    let origin_y = layout.board_y + top_pad;

    let check_sq = view.game.in_check_coord();
    let last_stone = last_placed_coord(view.game.last_action());
    let line_style = Style::plain().dim();
    let star_style = Style::plain().with_fg(STAR_POINT_FG);
    let ascii = view.glyphs.is_ascii();
    let horiz = if ascii { '-' } else { '─' };
    let vert = if ascii { '|' } else { '│' };

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = origin_y + disp_r * ch;
        let rlbl = board.row_label(board_r as u8);
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rlbl.as_str());
        buf.write_str(layout.board_x, ry, 2, rtxt.as_str(), line_style);

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let cx = origin_x + disp_c * cw;
            if disp_c + 1 < cols {
                for dx in 1..cw {
                    buf.put(cx + dx, ry, horiz, line_style);
                }
            }
            if disp_r + 1 < rows {
                for dy in 1..ch {
                    buf.put(cx, ry + dy, vert, line_style);
                }
            }
            if board.is_star_point(coord) {
                buf.put(cx, ry, if ascii { '*' } else { '•' }, star_style);
            } else {
                buf.put(
                    cx,
                    ry,
                    grid_junction(disp_r, disp_c, rows, cols, ascii),
                    line_style,
                );
            }
        }
    }

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = origin_y + disp_r * ch;
        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let cx = origin_x + disp_c * cw;
            let Some(pv) = board.piece_at_view(coord) else {
                continue;
            };
            let is_check = check_sq == Some(coord);
            let is_selected = view.selected == Some(coord);
            let is_last = last_stone == Some(coord);
            draw_stone(
                buf,
                pv,
                cx,
                ry,
                cw,
                ch,
                view.glyphs,
                is_check,
                is_selected,
                is_last,
            );
        }
    }

    draw_cursor_overlay(
        buf, layout, view, origin_x, origin_y, rows, cols, last_stone,
    );

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let clbl = board.col_label(board_c as u8);
        let ch_lbl = clbl.as_str().chars().next().unwrap_or('?');
        buf.put(origin_x + disp_c * cw, layout.file_y, ch_lbl, line_style);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_stone(
    buf: &mut ScreenBuffer,
    pv: PieceView,
    cx: u16,
    ry: u16,
    cw: u16,
    ch: u16,
    glyphs: GlyphMode,
    is_check: bool,
    is_selected: bool,
    is_last: bool,
) {
    let ascii = glyphs.is_ascii();
    let stone_fg = stone_color(pv, is_check, is_selected);
    let st = Style::plain().with_fg(stone_fg).bold();

    if !ascii && ch >= 3 && cw >= 6 {
        let (sw, sh, draw_x, draw_y) = stone_sprite_box(cx, ry, cw, ch);
        if let Some(mask) = pv.sprite_for(sw, sh) {
            render_sprite_ex(
                buf,
                mask,
                draw_x,
                draw_y,
                sw,
                sh,
                st,
                Color::Default,
                SpriteOptions {
                    flip_y: false,
                    transparent_empty: true,
                },
            );
            if is_last {
                let inner = Style::plain()
                    .with_fg(STONE_INK_FG)
                    .with_bg(stone_fg)
                    .bold();
                buf.put(cx, ry, '◉', inner);
            }
            return;
        }
    }

    if !ascii && ch >= 2 && cw >= 4 {
        buf.put(cx.saturating_sub(1), ry, '▐', st);
        buf.put(cx, ry, '█', st);
        buf.put(cx + 1, ry, '▌', st);
        if is_last {
            let inner = Style::plain()
                .with_fg(STONE_INK_FG)
                .with_bg(stone_fg)
                .bold();
            buf.put(cx, ry, '◉', inner);
        }
        return;
    }

    let glyph = if ascii {
        pv.ascii
    } else if is_last {
        '◉'
    } else {
        '●'
    };
    let final_st = if ascii && is_last {
        Style::plain().with_fg(GOOD_FG).bold()
    } else {
        st
    };
    buf.put(cx, ry, glyph, final_st);
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor_overlay(
    buf: &mut ScreenBuffer,
    layout: &Layout,
    view: &RenderView<'_>,
    origin_x: u16,
    origin_y: u16,
    rows: u16,
    cols: u16,
    last_stone: Option<Coord>,
) {
    let cur = view.cursor;
    if cur.row as u16 >= rows || cur.col as u16 >= cols {
        return;
    }
    let disp_r = map_axis(cur.row as u16, rows, view.flipped);
    let disp_c = map_axis(cur.col as u16, cols, view.flipped);
    let cw = layout.cell_w;
    let ch = layout.cell_h;
    let cx = origin_x + disp_c * cw;
    let ry = origin_y + disp_r * ch;
    let ascii = view.glyphs.is_ascii();
    let cs = Style::plain().with_fg(CURSOR_FG).bold();
    let piece = view.game.board().piece_at_view(cur);
    let is_last = last_stone == Some(cur);

    if !ascii && ch >= 3 && cw >= 6 {
        let (sw, sh, draw_x, draw_y) = stone_sprite_box(cx, ry, cw, ch);
        let lx = draw_x.saturating_sub(1);
        let rx = draw_x + sw;
        buf.put(lx, ry, '[', cs);
        buf.put(rx, ry, ']', cs);
        if sh >= 3 {
            buf.put(lx, draw_y, '+', cs);
            buf.put(rx, draw_y, '+', cs);
            buf.put(lx, draw_y + sh - 1, '+', cs);
            buf.put(rx, draw_y + sh - 1, '+', cs);
        }
        if piece.is_none() {
            buf.put(cx, ry, '◆', cs);
        }
        return;
    }

    if !ascii && ch >= 2 && cw >= 4 {
        buf.put(cx.saturating_sub(2), ry, '[', cs);
        buf.put(cx + 2, ry, ']', cs);
        if piece.is_none() {
            buf.put(cx, ry, '◆', cs);
        }
        return;
    }

    if cw >= 3 {
        buf.put(cx.saturating_sub(1), ry, '[', cs);
        buf.put(cx + 1, ry, ']', cs);
        if piece.is_none() {
            buf.put(cx, ry, if ascii { '+' } else { '◆' }, cs);
        }
        return;
    }

    let rev = cs.reverse();
    if let Some(pv) = piece {
        let glyph = if ascii {
            pv.ascii
        } else if is_last {
            '◉'
        } else {
            '●'
        };
        buf.put(cx, ry, glyph, rev);
    } else {
        buf.put(cx, ry, if ascii { '+' } else { '◆' }, rev);
    }
}

#[inline]
const fn stone_sprite_box(cx: u16, ry: u16, cw: u16, ch: u16) -> (u16, u16, u16, u16) {
    if cw >= 10 && ch >= 5 {
        (8, 4, cx.saturating_sub(4), ry.saturating_sub(1))
    } else if cw >= 8 && ch >= 4 {
        (6, 3, cx.saturating_sub(3), ry.saturating_sub(1))
    } else {
        (4, 2, cx.saturating_sub(2), ry)
    }
}

#[inline]
const fn grid_junction(disp_r: u16, disp_c: u16, rows: u16, cols: u16, ascii: bool) -> char {
    if ascii {
        return '+';
    }
    let top = disp_r == 0;
    let bot = disp_r + 1 == rows;
    let left = disp_c == 0;
    let right = disp_c + 1 == cols;
    match (top, bot, left, right) {
        (true, _, true, _) => '┌',
        (true, _, _, true) => '┐',
        (true, _, false, false) => '┬',
        (_, true, true, _) => '└',
        (_, true, _, true) => '┘',
        (_, true, false, false) => '┴',
        (false, false, true, _) => '├',
        (false, false, _, true) => '┤',
        _ => '┼',
    }
}

#[inline]
fn last_placed_coord(action: Option<Action>) -> Option<Coord> {
    match action {
        Some(Action::Place { at }) => Some(at),
        _ => None,
    }
}

#[inline]
const fn stone_color(pv: PieceView, is_check: bool, is_selected: bool) -> Color {
    if is_check {
        return ALERT_FG;
    }
    if is_selected {
        return GOOD_FG;
    }
    match pv.side {
        Side::First => BLACK_STONE_FG,
        Side::Second => WHITE_STONE_FG,
    }
}

#[inline]
const fn map_axis(display: u16, len: u16, flipped: bool) -> u16 {
    if flipped {
        len - 1 - display
    } else {
        display
    }
}

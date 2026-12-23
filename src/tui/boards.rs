//! Unified parametric board renderer supporting Nerd Font, Unicode, and ASCII glyphs.

use std::fmt::Write as _;

use crate::core::{Action, Coord, InlineText, PieceView, Side};

use super::render::{GlyphMode, Layout, RenderView};
use super::sprites::render_sprite;
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, ALERT_FG, CURSOR_FG, GOOD_FG};

const BLACK_PIECE_FG: Color = Color::Ansi(6);
/// Muted dark charcoal background used to shade dark board squares.
pub const DARK_SQUARE_BG: Color = Color::Indexed(236);

/// Renders any cell-based board dynamically scaled to `layout.cell_w x layout.cell_h`.
pub fn render_cell_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let cw = layout.cell_w;
    let ch = layout.cell_h;
    let stride_x = if layout.grid_lines { cw + 1 } else { cw };
    let stride_y = if layout.grid_lines { ch + 1 } else { ch };
    let origin_x = layout.board_x + if layout.framed { 4 } else { 3 };
    let origin_y = layout.board_y + if layout.framed { 1 } else { 0 };
    let border_style = Style::plain().dim();
    let ascii = view.glyphs.is_ascii();

    if layout.grid_lines {
        draw_grid_frame(
            buf,
            origin_x - 1,
            layout.board_y,
            rows,
            cols,
            cw,
            ch,
            border_style,
            ascii,
        );
    } else if layout.framed {
        let fw = cols * cw + 2;
        let fh = rows * ch + 2;
        buf.draw_box(
            origin_x - 1,
            layout.board_y,
            fw,
            fh,
            "",
            border_style,
            Style::plain(),
            ascii,
        );
    }

    let last_act = view.game.last_action();
    let check_sq = view.game.in_check_coord();
    let center_dx = glyph_offset_x(cw);
    let center_dy = ch / 2;

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let sq_y = origin_y + disp_r * stride_y;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rows - board_r);
        buf.write_str(
            layout.board_x,
            sq_y + center_dy,
            2,
            rtxt.as_str(),
            border_style,
        );

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let sq_x = origin_x + disp_c * stride_x;
            render_square(
                buf, view, coord, sq_x, sq_y, cw, ch, center_dx, center_dy, last_act, check_sq,
            );
        }
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let ch_lbl = (b'a' + (board_c as u8 % 26)) as char;
        buf.put(
            origin_x + disp_c * stride_x + center_dx,
            layout.file_y,
            ch_lbl,
            border_style,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_square(
    buf: &mut ScreenBuffer,
    view: &RenderView<'_>,
    coord: Coord,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    ch: u16,
    center_dx: u16,
    center_dy: u16,
    last_act: Option<Action>,
    check_sq: Option<Coord>,
) {
    let is_light = (coord.row + coord.col).is_multiple_of(2);
    let sq_bg = if is_light {
        Color::Default
    } else {
        DARK_SQUARE_BG
    };
    let is_cursor = coord == view.cursor;
    let is_selected = view.selected == Some(coord);
    let is_check = check_sq == Some(coord);
    let is_target = view
        .legal_targets
        .iter()
        .any(|a| a.target_coord() == Some(coord));
    let is_last = last_act
        .is_some_and(|a| a.origin_coord() == Some(coord) || a.target_coord() == Some(coord));
    let piece = view.game.board().piece_at_view(coord);
    let ascii = view.glyphs.is_ascii();
    let vis = SquareVisual {
        cursor: is_cursor,
        selected: is_selected,
        check: is_check,
        capture: is_target && piece.is_some(),
        last: is_last,
        ascii,
        bg: sq_bg,
    };

    buf.fill_rect(sq_x, sq_y, cw, ch, ' ', Style::plain().with_bg(sq_bg));

    if let Some(pv) = piece {
        let use_sprite =
            view.glyphs == GlyphMode::Nerd && ch >= 3 && cw >= 5 && pv.sprite.is_some();
        if use_sprite {
            if let Some(mask) = pv.sprite {
                let draw_w = (ch.saturating_mul(2)).min(cw);
                let draw_x = sq_x + (cw - draw_w) / 2;
                let pstyle = piece_style(pv, view.glyphs, is_check, is_selected, true, sq_bg);
                render_sprite(buf, mask, draw_x, sq_y, draw_w, ch, pstyle, sq_bg);
            }
        } else {
            let glyph = display_glyph(pv, view.glyphs);
            let mut pstyle = piece_style(pv, view.glyphs, is_check, is_selected, false, sq_bg);
            if cw < 3 {
                if is_cursor {
                    pstyle = pstyle.with_fg(CURSOR_FG).with_bg(sq_bg).bold().reverse();
                } else if is_selected {
                    pstyle = pstyle.with_fg(GOOD_FG).with_bg(sq_bg).bold().reverse();
                }
            }
            buf.put(sq_x + center_dx, sq_y + center_dy, glyph, pstyle);
        }
    } else if is_target {
        let marker = if ascii { '*' } else { '●' };
        let mut tstyle = Style::plain().with_fg(GOOD_FG).with_bg(sq_bg).bold();
        if cw < 3 && is_cursor {
            tstyle = tstyle.with_fg(CURSOR_FG).reverse();
        }
        buf.put(sq_x + center_dx, sq_y + center_dy, marker, tstyle);
    } else if cw < 3 {
        let fill = if is_light { '.' } else { ' ' };
        let st = if is_cursor {
            Style::plain()
                .with_fg(CURSOR_FG)
                .with_bg(sq_bg)
                .bold()
                .reverse()
        } else if is_selected {
            Style::plain()
                .with_fg(GOOD_FG)
                .with_bg(sq_bg)
                .bold()
                .reverse()
        } else if is_last {
            Style::plain().with_fg(ACCENT_FG).with_bg(sq_bg).bold()
        } else {
            Style::plain().with_bg(sq_bg).dim()
        };
        buf.put(sq_x + center_dx, sq_y + center_dy, fill, st);
    }

    if cw >= 3 {
        draw_square_markers(buf, sq_x, sq_y, cw, ch, center_dy, vis);
    } else if cw == 2 {
        draw_compact_marker(buf, sq_x + 1, sq_y + center_dy, vis);
    }
}

/// Renders an intersection-based board (Go) scaled cleanly to `layout.cell_w x layout.cell_h`.
pub fn render_intersection_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let cw = layout.cell_w;
    let ch = layout.cell_h;
    let check_sq = view.game.in_check_coord();
    let line_style = Style::plain().dim();
    let ascii = view.glyphs.is_ascii();
    let horiz = if ascii { '-' } else { '─' };
    let vert = if ascii { '|' } else { '│' };
    let cross = if ascii { '+' } else { '┼' };

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = layout.board_y + disp_r * ch;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rows - board_r);
        buf.write_str(layout.board_x, ry, 2, rtxt.as_str(), line_style);

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let cx = layout.board_x + 3 + disp_c * cw;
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
            let is_cursor = coord == view.cursor;
            let is_selected = view.selected == Some(coord);
            let is_check = check_sq == Some(coord);
            let piece = board.piece_at_view(coord);
            let (glyph, mut st) = if let Some(pv) = piece {
                (
                    display_glyph(pv, view.glyphs),
                    piece_style(
                        pv,
                        view.glyphs,
                        is_check,
                        is_selected,
                        false,
                        Color::Default,
                    ),
                )
            } else {
                (cross, line_style)
            };
            if is_cursor {
                st = st.with_fg(CURSOR_FG).bold().reverse();
            } else if is_selected {
                st = st.with_fg(GOOD_FG).bold().reverse();
            }
            buf.put(cx, ry, glyph, st);
        }
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let ch_lbl = (b'a' + (board_c as u8 % 26)) as char;
        buf.put(
            layout.board_x + 3 + disp_c * cw,
            layout.file_y,
            ch_lbl,
            line_style,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_grid_frame(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    rows: u16,
    cols: u16,
    cw: u16,
    ch: u16,
    style: Style,
    ascii: bool,
) {
    let (tl, tm, tr, ml, mm, mr, bl, bm, br, hz, vt) = if ascii {
        ('+', '+', '+', '+', '+', '+', '+', '+', '+', '-', '|')
    } else {
        ('┌', '┬', '┐', '├', '┼', '┤', '└', '┴', '┘', '─', '│')
    };
    let stride_x = cw + 1;
    let stride_y = ch + 1;
    let right_x = x + cols * stride_x;

    for r in 0..=rows {
        let ry = y + r * stride_y;
        let (l, m, rt) = if r == 0 {
            (tl, tm, tr)
        } else if r == rows {
            (bl, bm, br)
        } else {
            (ml, mm, mr)
        };
        for c in 0..cols {
            let cx = x + c * stride_x;
            buf.put(cx, ry, if c == 0 { l } else { m }, style);
            for dx in 1..=cw {
                buf.put(cx + dx, ry, hz, style);
            }
        }
        buf.put(right_x, ry, rt, style);
    }

    for r in 0..rows {
        for dy in 1..=ch {
            let vy = y + r * stride_y + dy;
            for c in 0..=cols {
                buf.put(x + c * stride_x, vy, vt, style);
            }
        }
    }
}

#[derive(Copy, Clone)]
struct SquareVisual {
    cursor: bool,
    selected: bool,
    check: bool,
    capture: bool,
    last: bool,
    ascii: bool,
    bg: Color,
}

fn draw_compact_marker(buf: &mut ScreenBuffer, x: u16, y: u16, vis: SquareVisual) {
    let (ch, fg) = if vis.check {
        ('!', ALERT_FG)
    } else if vis.capture {
        ('x', ALERT_FG)
    } else if vis.cursor {
        ('<', CURSOR_FG)
    } else if vis.last {
        (if vis.ascii { '.' } else { '·' }, ACCENT_FG)
    } else {
        return;
    };
    buf.put(x, y, ch, Style::plain().with_fg(fg).with_bg(vis.bg).bold());
}

fn draw_square_markers(
    buf: &mut ScreenBuffer,
    sq_x: u16,
    sq_y: u16,
    cw: u16,
    ch: u16,
    center_dy: u16,
    vis: SquareVisual,
) {
    let last_ch = if vis.ascii { '.' } else { '·' };
    if vis.check {
        let st = Style::plain().with_fg(ALERT_FG).with_bg(vis.bg).bold();
        if ch == 1 {
            buf.put(sq_x, sq_y, '!', st);
            buf.put(sq_x + cw - 1, sq_y, '!', st);
        } else {
            draw_corners(buf, sq_x, sq_y, cw, ch, '!', st);
        }
    } else if vis.selected {
        let st = Style::plain().with_fg(GOOD_FG).with_bg(vis.bg).bold();
        for dy in 0..ch {
            buf.put(sq_x, sq_y + dy, '[', st);
            buf.put(sq_x + cw - 1, sq_y + dy, ']', st);
        }
    } else if vis.capture {
        let st = Style::plain().with_fg(ALERT_FG).with_bg(vis.bg).bold();
        if ch == 1 {
            buf.put(sq_x, sq_y, '>', st);
            buf.put(sq_x + cw - 1, sq_y, '<', st);
        } else {
            draw_corners(buf, sq_x, sq_y, cw, ch, 'x', st);
        }
    } else if vis.last && !vis.cursor {
        let st = Style::plain().with_fg(ACCENT_FG).with_bg(vis.bg).bold();
        if ch == 1 {
            buf.put(sq_x, sq_y, '(', st);
            buf.put(sq_x + cw - 1, sq_y, ')', st);
        } else {
            draw_corners(buf, sq_x, sq_y, cw, ch, last_ch, st);
        }
    }

    if vis.cursor {
        let cs = Style::plain().with_fg(CURSOR_FG).with_bg(vis.bg).bold();
        if ch >= 3 && !vis.check && !vis.capture && !vis.selected {
            draw_corners(buf, sq_x, sq_y, cw, ch, '+', cs);
        }
        buf.put(sq_x, sq_y + center_dy, '[', cs);
        buf.put(sq_x + cw - 1, sq_y + center_dy, ']', cs);
    }
}

#[inline]
const fn glyph_offset_x(cw: u16) -> u16 {
    if cw >= 4 && cw.is_multiple_of(2) {
        (cw / 2).saturating_sub(1)
    } else if cw >= 3 {
        cw / 2
    } else {
        0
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

#[inline]
fn display_glyph(pv: PieceView, glyphs: GlyphMode) -> char {
    match glyphs {
        GlyphMode::Nerd => pv.nerd.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Unicode => pv.unicode.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Ascii => pv.ascii,
    }
}

fn draw_corners(buf: &mut ScreenBuffer, x: u16, y: u16, w: u16, h: u16, ch: char, style: Style) {
    buf.put(x, y, ch, style);
    buf.put(x + w - 1, y, ch, style);
    buf.put(x, y + h - 1, ch, style);
    buf.put(x + w - 1, y + h - 1, ch, style);
}

fn piece_style(
    pv: PieceView,
    glyphs: GlyphMode,
    is_check: bool,
    is_selected: bool,
    is_sprite: bool,
    sq_bg: Color,
) -> Style {
    if is_check {
        return Style::plain().with_fg(ALERT_FG).with_bg(sq_bg).bold();
    }
    if is_selected {
        let st = Style::plain().with_fg(GOOD_FG).with_bg(sq_bg).bold();
        return if is_sprite { st } else { st.reverse() };
    }
    match (glyphs, pv.side) {
        (_, Side::First) => Style::plain().with_bg(sq_bg).bold(),
        (GlyphMode::Nerd, Side::Second) => Style::plain().with_fg(BLACK_PIECE_FG).with_bg(sq_bg),
        (_, Side::Second) => Style::plain().with_bg(sq_bg),
    }
}

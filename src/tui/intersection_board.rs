//! Refined intersection-grid board renderer (Go) with box perimeters, hoshi, and stone contrast.

use std::fmt::Write as _;

use crate::core::{Action, Coord, InlineText, PieceView, Side};

use super::render::{GlyphMode, Layout, RenderView};
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, ALERT_FG, CURSOR_FG, GOOD_FG};

const BLACK_STONE_FG: Color = Color::Ansi(6);
const WHITE_STONE_FG: Color = Color::Ansi(15);

/// Renders an intersection-based board with clean perimeters, hoshi star points, and high-contrast stones.
pub fn render_intersection_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let cw = layout.cell_w;
    let ch = layout.cell_h;
    let check_sq = view.game.in_check_coord();
    let last_stone = last_placed_coord(view.game.last_action());
    let line_style = Style::plain().dim();
    let star_style = Style::plain().with_fg(ACCENT_FG).bold();
    let ascii = view.glyphs.is_ascii();
    let horiz = if ascii { '-' } else { '─' };
    let vert = if ascii { '|' } else { '│' };

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = layout.board_y + disp_r * ch;
        let rlbl = board.row_label(board_r as u8);
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rlbl.as_str());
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
            let is_last = last_stone == Some(coord);
            let piece = board.piece_at_view(coord);

            let (glyph, mut st) = if let Some(pv) = piece {
                (
                    stone_glyph(pv, view.glyphs),
                    stone_style(pv, is_check, is_selected, is_last, cw < 3),
                )
            } else if board.is_star_point(coord) {
                (if ascii { '*' } else { '╋' }, star_style)
            } else {
                (grid_junction(disp_r, disp_c, rows, cols, ascii), line_style)
            };

            if cw >= 3 {
                if is_cursor {
                    let cs = Style::plain().with_fg(CURSOR_FG).bold();
                    buf.put(cx.saturating_sub(1), ry, '[', cs);
                    buf.put(cx + 1, ry, ']', cs);
                    if piece.is_none() {
                        buf.put(cx, ry, if ascii { '+' } else { '◆' }, cs);
                    } else {
                        buf.put(cx, ry, glyph, st);
                    }
                } else if is_last && piece.is_some() {
                    let ls = Style::plain().with_fg(GOOD_FG).bold();
                    buf.put(cx.saturating_sub(1), ry, '(', ls);
                    buf.put(cx + 1, ry, ')', ls);
                    buf.put(cx, ry, glyph, st);
                } else {
                    buf.put(cx, ry, glyph, st);
                }
            } else {
                if is_cursor {
                    st = st.with_fg(CURSOR_FG).bold().reverse();
                } else if is_selected {
                    st = st.with_fg(GOOD_FG).bold().reverse();
                }
                buf.put(cx, ry, glyph, st);
            }
        }
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let clbl = board.col_label(board_c as u8);
        let ch_lbl = clbl.as_str().chars().next().unwrap_or('?');
        buf.put(
            layout.board_x + 3 + disp_c * cw,
            layout.file_y,
            ch_lbl,
            line_style,
        );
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
fn stone_glyph(pv: PieceView, glyphs: GlyphMode) -> char {
    match glyphs {
        GlyphMode::Nerd => pv.nerd.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Unicode => pv.unicode.chars().next().unwrap_or(pv.ascii),
        GlyphMode::Ascii => pv.ascii,
    }
}

#[inline]
fn stone_style(
    pv: PieceView,
    is_check: bool,
    is_selected: bool,
    is_last: bool,
    compact_last: bool,
) -> Style {
    if is_check {
        return Style::plain().with_fg(ALERT_FG).bold();
    }
    if is_selected {
        return Style::plain().with_fg(GOOD_FG).bold().reverse();
    }
    if is_last && compact_last {
        return Style::plain().with_fg(GOOD_FG).bold();
    }
    match pv.side {
        Side::First => Style::plain().with_fg(BLACK_STONE_FG).bold(),
        Side::Second => Style::plain().with_fg(WHITE_STONE_FG).bold(),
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

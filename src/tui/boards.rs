//! Responsive pure-ASCII board tier renderers (`7x3` art, `3x1` grid, and compact).

use std::fmt::Write as _;

use crate::core::{Action, Coord, InlineText, PieceView, Side, TopologyKind};

use super::render::{Layout, RenderView};
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, ALERT_FG, CURSOR_FG, GOOD_FG};

/// Renders the tall `7x3` pure-ASCII chess set with subtle dot-lattice dark squares.
pub fn render_art_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let grid_x = layout.board_x + 4;
    let grid_y = layout.board_y + 1;
    let frame_w = cols * 7 + 2;
    let frame_h = rows * 3 + 2;

    buf.draw_box(
        grid_x - 1,
        layout.board_y,
        frame_w,
        frame_h,
        "",
        Style::plain().dim(),
        Style::plain(),
        view.ascii,
    );

    let last_act = view.game.last_action();
    let check_sq = view.game.in_check_coord();

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let sq_y = grid_y + disp_r * 3;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rows - board_r);
        buf.write_str(
            layout.board_x,
            sq_y + 1,
            2,
            rtxt.as_str(),
            Style::plain().dim(),
        );

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let sq_x = grid_x + disp_c * 7;
            render_art_square(buf, view, coord, sq_x, sq_y, last_act, check_sq);
        }
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let ch = (b'a' + (board_c as u8 % 26)) as char;
        buf.put(
            grid_x + disp_c * 7 + 3,
            layout.file_y,
            ch,
            Style::plain().dim(),
        );
    }
}

fn render_art_square(
    buf: &mut ScreenBuffer,
    view: &RenderView<'_>,
    coord: Coord,
    sq_x: u16,
    sq_y: u16,
    last_act: Option<Action>,
    check_sq: Option<Coord>,
) {
    let is_light = (coord.row + coord.col).is_multiple_of(2);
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

    if !is_light && piece.is_none() {
        let dot = Style::plain().dim();
        buf.write_str(sq_x + 1, sq_y, 5, ". . .", dot);
        buf.write_str(sq_x + 1, sq_y + 1, 5, " . . ", dot);
        buf.write_str(sq_x + 1, sq_y + 2, 5, ". . .", dot);
    }

    if let Some(pv) = piece {
        let pstyle = piece_style(pv, is_check, is_selected);
        if let Some(art) = pv.ascii_art {
            let row_style = if is_selected {
                pstyle.reverse()
            } else {
                pstyle
            };
            for (dy, line) in art.iter().enumerate() {
                buf.write_str(sq_x + 1, sq_y + dy as u16, 5, line, row_style);
            }
        } else {
            let glyph = display_glyph(pv, view.ascii);
            buf.put(sq_x + 3, sq_y + 1, glyph, pstyle);
        }
    } else if is_target {
        let dot = if view.ascii { '*' } else { '●' };
        buf.put(
            sq_x + 3,
            sq_y + 1,
            dot,
            Style::plain().with_fg(GOOD_FG).bold(),
        );
    }

    if is_check {
        draw_corners(
            buf,
            sq_x,
            sq_y,
            7,
            3,
            '!',
            Style::plain().with_fg(ALERT_FG).bold(),
        );
    } else if is_selected {
        let st = Style::plain().with_fg(ACCENT_FG).bold();
        for dy in 0..3 {
            buf.put(sq_x, sq_y + dy, '[', st);
            buf.put(sq_x + 6, sq_y + dy, ']', st);
        }
    } else if is_target && piece.is_some() {
        draw_corners(
            buf,
            sq_x,
            sq_y,
            7,
            3,
            'x',
            Style::plain().with_fg(ALERT_FG).bold(),
        );
    } else if is_last && !is_cursor {
        draw_corners(
            buf,
            sq_x,
            sq_y,
            7,
            3,
            '.',
            Style::plain().with_fg(ACCENT_FG),
        );
    }

    if is_cursor {
        let cs = Style::plain().with_fg(CURSOR_FG).bold();
        draw_corners(buf, sq_x, sq_y, 7, 3, '+', cs);
        buf.put(sq_x, sq_y + 1, '[', cs);
        buf.put(sq_x + 6, sq_y + 1, ']', cs);
    }
}

/// Renders the classic `3x1` bordered `+---+---+` pure-ASCII board.
pub fn render_grid_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let grid_x = layout.board_x + 3;
    let last_act = view.game.last_action();
    let check_sq = view.game.in_check_coord();
    let border = Style::plain().dim();

    for disp_r in 0..=rows {
        let by = layout.board_y + disp_r * 2;
        for disp_c in 0..cols {
            buf.write_str(grid_x + disp_c * 4, by, 4, "+---", border);
        }
        buf.put(grid_x + cols * 4, by, '+', border);
    }

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = layout.board_y + disp_r * 2 + 1;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rows - board_r);
        buf.write_str(layout.board_x, ry, 2, rtxt.as_str(), border);

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let cx = grid_x + disp_c * 4;
            buf.put(cx, ry, '|', border);
            render_cell_3x1(buf, view, coord, cx + 1, ry, last_act, check_sq);
        }
        buf.put(grid_x + cols * 4, ry, '|', border);
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let ch = (b'a' + (board_c as u8 % 26)) as char;
        buf.put(grid_x + disp_c * 4 + 2, layout.file_y, ch, border);
    }
}

fn render_cell_3x1(
    buf: &mut ScreenBuffer,
    view: &RenderView<'_>,
    coord: Coord,
    x: u16,
    y: u16,
    last_act: Option<Action>,
    check_sq: Option<Coord>,
) {
    let is_light = (coord.row + coord.col).is_multiple_of(2);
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

    let (ch, fg_style) = if let Some(pv) = piece {
        (
            display_glyph(pv, view.ascii),
            piece_style(pv, is_check, is_selected),
        )
    } else if is_target {
        ('*', Style::plain().with_fg(GOOD_FG).bold())
    } else if !is_light {
        ('.', Style::plain().dim())
    } else {
        (' ', Style::plain())
    };

    let (l, r, edge_style) = if is_cursor {
        ('[', ']', Style::plain().with_fg(CURSOR_FG).bold())
    } else if is_selected {
        ('[', ']', Style::plain().with_fg(ACCENT_FG).bold().reverse())
    } else if is_check {
        ('!', '!', Style::plain().with_fg(ALERT_FG).bold())
    } else if is_target && piece.is_some() {
        ('>', '<', Style::plain().with_fg(ALERT_FG).bold())
    } else if is_last {
        ('(', ')', Style::plain().with_fg(ACCENT_FG).dim())
    } else {
        (' ', ' ', Style::plain())
    };

    let center_style = if is_selected {
        fg_style.reverse()
    } else {
        fg_style
    };
    buf.put(x, y, l, edge_style);
    buf.put(x + 1, y, ch, center_style);
    buf.put(x + 2, y, r, edge_style);
}

/// Renders the ultra-compact borderless classic ASCII board for small viewports.
pub fn render_compact_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let is_intersections = geom.topology == TopologyKind::Intersections;
    let check_sq = view.game.in_check_coord();
    let dim = Style::plain().dim();

    for disp_r in 0..rows {
        let board_r = map_axis(disp_r, rows, view.flipped);
        let ry = layout.board_y + disp_r;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rows - board_r);
        buf.write_str(layout.board_x, ry, 2, rtxt.as_str(), dim);

        for disp_c in 0..cols {
            let board_c = map_axis(disp_c, cols, view.flipped);
            let coord = Coord::new(board_r as u8, board_c as u8);
            let is_light = (coord.row + coord.col).is_multiple_of(2);
            let is_cursor = coord == view.cursor;
            let is_selected = view.selected == Some(coord);
            let is_check = check_sq == Some(coord);
            let is_target = view
                .legal_targets
                .iter()
                .any(|a| a.target_coord() == Some(coord));
            let piece = board.piece_at_view(coord);

            let (ch, mut st) = if let Some(pv) = piece {
                (
                    display_glyph(pv, view.ascii),
                    piece_style(pv, is_check, is_selected),
                )
            } else if is_target {
                ('*', Style::plain().with_fg(GOOD_FG).bold())
            } else if is_intersections {
                ('+', dim)
            } else if is_light {
                ('.', dim)
            } else {
                (':', dim)
            };

            if is_cursor {
                st = st.with_fg(CURSOR_FG).bold().reverse();
            } else if is_selected {
                st = st.with_fg(ACCENT_FG).bold().reverse();
            }
            buf.put(layout.board_x + 3 + disp_c * 2, ry, ch, st);
        }
    }

    for disp_c in 0..cols {
        let board_c = map_axis(disp_c, cols, view.flipped);
        let ch = (b'a' + (board_c as u8 % 26)) as char;
        buf.put(layout.board_x + 3 + disp_c * 2, layout.file_y, ch, dim);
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
fn display_glyph(pv: PieceView, ascii: bool) -> char {
    if ascii {
        pv.ascii
    } else {
        pv.unicode.chars().next().unwrap_or(pv.ascii)
    }
}

fn draw_corners(buf: &mut ScreenBuffer, x: u16, y: u16, w: u16, h: u16, ch: char, style: Style) {
    buf.put(x, y, ch, style);
    buf.put(x + w - 1, y, ch, style);
    buf.put(x, y + h - 1, ch, style);
    buf.put(x + w - 1, y + h - 1, ch, style);
}

fn piece_style(pv: PieceView, is_check: bool, is_selected: bool) -> Style {
    if is_check {
        return Style::plain().with_fg(ALERT_FG).bold();
    }
    if is_selected {
        return Style::plain().with_fg(ACCENT_FG).bold();
    }
    match pv.side {
        Side::First => Style::plain().bold(),
        Side::Second => Style::plain(),
    }
}

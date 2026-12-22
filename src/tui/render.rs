//! Polymorphic zero-allocation board, chrome, and viewport layout renderer over `core` traits.

use std::fmt::Write as _;

use crate::core::{
    Action, ActionList, Coord, Game, GameMode, GameStatus, InlineText, PromotionChoice,
    SearchStats, Side, TopologyKind, MAX_GAME_ACTIONS,
};

use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{
    render_help_modal, render_hud, render_mode_modal, render_promotion_modal, ACCENT_FG, ALERT_FG,
    CURSOR_FG, GOOD_FG, WARN_FG,
};

const LIGHT_SQ_BG: Color = Color::Indexed(108);
const DARK_SQ_BG: Color = Color::Indexed(65);
const GO_BOARD_BG: Color = Color::Indexed(180);
const GO_GRID_FG: Color = Color::Indexed(94);
const LAST_LIGHT_BG: Color = Color::Indexed(143);
const LAST_DARK_BG: Color = Color::Indexed(100);
const SELECTED_BG: Color = Color::Indexed(32);
const CAPTURE_BG: Color = Color::Indexed(131);
const CHECK_BG: Color = Color::Indexed(160);
const TARGET_DOT_FG: Color = Color::Indexed(226);
const WHITE_PIECE_FG: Color = Color::Indexed(231);
const BLACK_PIECE_FG: Color = Color::Indexed(16);

/// Active modal dialog displayed over the TUI surface.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum RenderModal<'a> {
    /// No modal overlay is active.
    None,
    /// Inline promotion choice picker.
    Promotion(&'a [PromotionChoice]),
    /// Three-mode switcher (`HvH`, `AvH`, `AvA`).
    ModeSelect,
    /// Full keybindings help overlay.
    Help,
}

/// Immutable frame snapshot supplied to the zero-allocation renderer.
pub struct RenderView<'a> {
    /// Active polymorphic game object.
    pub game: &'a dyn Game,
    /// Configured three-mode match setting.
    pub mode: GameMode,
    /// Display name of `Side::First`.
    pub first_name: &'a str,
    /// Display name of `Side::Second`.
    pub second_name: &'a str,
    /// Current keyboard cursor coordinate.
    pub cursor: Coord,
    /// Currently selected origin coordinate, if any.
    pub selected: Option<Coord>,
    /// Legal actions available from `selected`.
    pub legal_targets: &'a ActionList<MAX_GAME_ACTIONS>,
    /// Whether the board perspective is flipped (Second side at bottom).
    pub flipped: bool,
    /// Whether ASCII-only rendering is enabled.
    pub ascii: bool,
    /// Whether an agent search is actively running.
    pub agent_thinking: bool,
    /// Whether `AvA` autonomous stepping is paused.
    pub ava_paused: bool,
    /// Configured inter-move delay for `AvA` mode in milliseconds.
    pub ava_delay_ms: u64,
    /// Telemetry from the most recent completed agent move.
    pub last_stats: Option<SearchStats>,
    /// Transient single-line status message shown in the footer.
    pub status_note: &'a str,
    /// Active modal overlay, if any.
    pub modal: RenderModal<'a>,
}

/// Computed board and HUD bounding coordinates for the active terminal viewport.
#[derive(Copy, Clone)]
pub struct Layout {
    /// Width of each board cell in terminal columns.
    pub cell_w: u16,
    /// Height of each board cell in terminal rows.
    pub cell_h: u16,
    /// Left column of the board coordinate gutter.
    pub board_x: u16,
    /// Top row of the board frame.
    pub board_y: u16,
    /// Left column of the side HUD card (0 when hidden).
    pub hud_x: u16,
    /// Width of the side HUD card in columns (0 when hidden).
    pub hud_w: u16,
}

/// Returns true if `(w, h)` can display a board of `(rows, cols)` without degradation.
#[inline]
pub fn viewport_fits(w: u16, h: u16, rows: u8, cols: u8) -> bool {
    compute_layout(w, h, rows as u16, cols as u16).is_some()
}

/// Renders the entire interface into `buf` without performing heap allocations.
pub fn render_ui(buf: &mut ScreenBuffer, view: &RenderView<'_>) {
    buf.clear(Style::plain());
    let w = buf.width();
    let h = buf.height();
    let geom = view.game.board().geometry();

    let Some(layout) = compute_layout(w, h, geom.rows as u16, geom.cols as u16) else {
        render_too_small(buf, w, h, geom.rows as u16, geom.cols as u16);
        return;
    };

    render_header(buf, w, view);
    render_board(buf, &layout, view);
    if layout.hud_w >= 26 {
        render_hud(buf, &layout, h, view);
    }
    render_footer(buf, w, h, view);

    let first_lbl = view.game.side_label(Side::First);
    let second_lbl = view.game.side_label(Side::Second);
    match view.modal {
        RenderModal::None => {}
        RenderModal::Promotion(choices) => render_promotion_modal(buf, w, h, choices, view.ascii),
        RenderModal::ModeSelect => {
            render_mode_modal(buf, w, h, view.mode, first_lbl, second_lbl, view.ascii);
        }
        RenderModal::Help => render_help_modal(buf, w, h, view.ascii),
    }
}

fn min_viewport_for(rows: u16, cols: u16) -> (u16, u16) {
    let min_cell_w = if cols > 13 { 2 } else { 3 };
    let min_w = (3 + 2 + cols.saturating_mul(min_cell_w) + 2).max(40);
    let min_h = (2 + 1 + rows + 3).max(13);
    (min_w, min_h)
}

fn compute_layout(w: u16, h: u16, rows: u16, cols: u16) -> Option<Layout> {
    let (min_w, min_h) = min_viewport_for(rows, cols);
    if w < min_w || h < min_h {
        return None;
    }
    let tiers: [(u16, u16); 4] = [(6, 3), (4, 1), (3, 1), (2, 1)];
    for (cw, ch) in tiers {
        if cw == 2 && cols <= 13 {
            continue;
        }
        let board_w = 3 + 2 + cols.saturating_mul(cw);
        let board_h = 2 + 1 + rows.saturating_mul(ch);
        if board_w + 2 <= w && board_h + 3 <= h {
            let remaining = w.saturating_sub(board_w + 4);
            let hud_w = if remaining >= 26 {
                remaining.min(46)
            } else {
                0
            };
            let total_w = if hud_w > 0 {
                board_w + 2 + hud_w
            } else {
                board_w
            };
            let left_pad = w.saturating_sub(total_w) / 2;
            let board_x = left_pad + 1;
            let board_y = 2;
            let hud_x = if hud_w > 0 { board_x + board_w + 2 } else { 0 };
            return Some(Layout {
                cell_w: cw,
                cell_h: ch,
                board_x,
                board_y,
                hud_x,
                hud_w,
            });
        }
    }
    None
}

fn render_too_small(buf: &mut ScreenBuffer, w: u16, h: u16, rows: u16, cols: u16) {
    let (min_w, min_h) = min_viewport_for(rows, cols);
    let mut msg = InlineText::<40>::new();
    let _ = write!(msg, "Too small: {}x{}", w, h);
    let mut hint = InlineText::<40>::new();
    let _ = write!(hint, "Min {}x{} (q:quit)", min_w, min_h);
    let y = h / 2;
    let x1 = w.saturating_sub(msg.len() as u16) / 2;
    let x2 = w.saturating_sub(hint.len() as u16) / 2;
    let warn_style = Style::plain().with_fg(WARN_FG).bold();
    buf.write_str(x1, y.saturating_sub(1), w, msg.as_str(), warn_style);
    buf.write_str(x2, y, w, hint.as_str(), Style::plain().dim());
}

fn render_header(buf: &mut ScreenBuffer, w: u16, view: &RenderView<'_>) {
    let bar = Style::plain()
        .with_bg(Color::Indexed(235))
        .with_fg(Color::Indexed(252));
    buf.fill_rect(0, 0, w, 1, ' ', bar);

    let mode_lbl = view.mode.label_for(
        view.game.side_label(Side::First),
        view.game.side_label(Side::Second),
    );
    let mut left = InlineText::<64>::new();
    let _ = write!(
        left,
        " TERMCHESS | {} | {}",
        view.game.title(),
        mode_lbl.as_str()
    );
    buf.write_str(0, 0, w, left.as_str(), bar.bold().with_fg(WHITE_PIECE_FG));

    let (status_text, status_fg) = format_header_status(view);
    let slen = status_text.as_str().chars().count() as u16;
    if w > left.len() as u16 + slen + 2 {
        let rx = w.saturating_sub(slen + 1);
        buf.write_str(
            rx,
            0,
            slen + 1,
            status_text.as_str(),
            bar.bold().with_fg(status_fg),
        );
    }
}

fn format_header_status(view: &RenderView<'_>) -> (InlineText<48>, Color) {
    let mut out = InlineText::<48>::new();
    let game = view.game;
    match game.status() {
        GameStatus::InProgress => {
            let label = game.side_label(game.side_to_move());
            if view.mode == GameMode::AvA && view.ava_paused {
                let _ = write!(out, "AvA PAUSED ({})", label);
                (out, WARN_FG)
            } else if view.agent_thinking {
                let _ = write!(out, "{} thinking...", label);
                (out, ACCENT_FG)
            } else {
                let _ = write!(out, "{} to move", label);
                (out, GOOD_FG)
            }
        }
        GameStatus::Check(side) => {
            let _ = write!(out, "CHECK: {} to move", game.side_label(side));
            (out, ALERT_FG)
        }
        GameStatus::Win { winner, reason } => {
            let _ = write!(out, "{} wins ({})", game.side_label(winner), reason);
            (out, WARN_FG)
        }
        GameStatus::Draw(reason) => {
            let _ = write!(out, "Draw ({})", reason);
            (out, ACCENT_FG)
        }
    }
}

fn render_board(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    let board = view.game.board();
    let geom = board.geometry();
    let rows = geom.rows as u16;
    let cols = geom.cols as u16;
    let grid_x = layout.board_x + 3;
    let grid_y = layout.board_y + 1;
    let grid_w = cols * layout.cell_w;
    let grid_h = rows * layout.cell_h;
    let frame_style = Style::plain().with_fg(ACCENT_FG);

    buf.draw_box(
        grid_x - 1,
        grid_y - 1,
        grid_w + 2,
        grid_h + 2,
        "",
        frame_style,
        Style::plain(),
        view.ascii,
    );

    let last_act = view.game.last_action();
    let check_sq = view.game.in_check_coord();

    for disp_r in 0..rows {
        let board_r = if view.flipped {
            rows - 1 - disp_r
        } else {
            disp_r
        };
        let rank_num = rows - board_r;
        let label_y = grid_y + disp_r * layout.cell_h + layout.cell_h / 2;
        let mut rtxt = InlineText::<4>::new();
        let _ = write!(rtxt, "{:>2}", rank_num);
        buf.write_str(
            layout.board_x,
            label_y,
            2,
            rtxt.as_str(),
            Style::plain().dim(),
        );

        for disp_c in 0..cols {
            let board_c = if view.flipped {
                cols - 1 - disp_c
            } else {
                disp_c
            };
            let coord = Coord::new(board_r as u8, board_c as u8);
            let sq_x = grid_x + disp_c * layout.cell_w;
            let sq_y = grid_y + disp_r * layout.cell_h;
            render_square(
                buf,
                layout,
                view,
                coord,
                sq_x,
                sq_y,
                geom.topology,
                last_act,
                check_sq,
            );
        }
    }

    let file_y = grid_y + grid_h + 1;
    for disp_c in 0..cols {
        let board_c = if view.flipped {
            cols - 1 - disp_c
        } else {
            disp_c
        };
        let file_ch = (b'a' + (board_c as u8 % 26)) as char;
        let fx = grid_x + disp_c * layout.cell_w + layout.cell_w / 2;
        buf.put(fx, file_y, file_ch, Style::plain().dim());
    }
}

#[allow(clippy::too_many_arguments)]
fn render_square(
    buf: &mut ScreenBuffer,
    layout: &Layout,
    view: &RenderView<'_>,
    coord: Coord,
    sq_x: u16,
    sq_y: u16,
    topology: TopologyKind,
    last_act: Option<Action>,
    check_sq: Option<Coord>,
) {
    let is_intersections = topology == TopologyKind::Intersections;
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

    let bg = if is_check {
        CHECK_BG
    } else if is_selected {
        SELECTED_BG
    } else if is_target && piece.is_some() {
        CAPTURE_BG
    } else if is_last {
        if is_light {
            LAST_LIGHT_BG
        } else {
            LAST_DARK_BG
        }
    } else if is_intersections {
        GO_BOARD_BG
    } else if is_light {
        LIGHT_SQ_BG
    } else {
        DARK_SQ_BG
    };

    let base_style = Style::plain().with_bg(bg);
    buf.fill_rect(sq_x, sq_y, layout.cell_w, layout.cell_h, ' ', base_style);

    let mid_y = sq_y + layout.cell_h / 2;
    let mid_x = sq_x + layout.cell_w / 2;

    if let Some(pv) = piece {
        let fg = match pv.side {
            Side::First => WHITE_PIECE_FG,
            Side::Second => BLACK_PIECE_FG,
        };
        let glyph = if view.ascii {
            pv.ascii
        } else {
            pv.unicode.chars().next().unwrap_or(pv.ascii)
        };
        buf.put(mid_x, mid_y, glyph, base_style.with_fg(fg).bold());
    } else if is_target {
        let dot = if view.ascii { '*' } else { '●' };
        buf.put(mid_x, mid_y, dot, base_style.with_fg(TARGET_DOT_FG).bold());
    } else if is_intersections {
        let cross = if view.ascii { '+' } else { '┼' };
        buf.put(mid_x, mid_y, cross, base_style.with_fg(GO_GRID_FG));
    }

    if is_cursor {
        let cstyle = base_style.with_fg(CURSOR_FG).bold();
        if layout.cell_h >= 3 && layout.cell_w >= 6 {
            let (tl, tr, bl, br, l, r) = if view.ascii {
                ('+', '+', '+', '+', '>', '<')
            } else {
                ('┏', '┓', '┗', '┛', '▸', '◂')
            };
            buf.put(sq_x, sq_y, tl, cstyle);
            buf.put(sq_x + layout.cell_w - 1, sq_y, tr, cstyle);
            buf.put(sq_x, sq_y + layout.cell_h - 1, bl, cstyle);
            buf.put(
                sq_x + layout.cell_w - 1,
                sq_y + layout.cell_h - 1,
                br,
                cstyle,
            );
            buf.put(sq_x, mid_y, l, cstyle);
            buf.put(sq_x + layout.cell_w - 1, mid_y, r, cstyle);
        } else {
            let (l, r) = if view.ascii {
                ('[', ']')
            } else {
                ('▸', '◂')
            };
            buf.put(sq_x, mid_y, l, cstyle);
            if layout.cell_w >= 3 {
                buf.put(sq_x + layout.cell_w - 1, mid_y, r, cstyle);
            }
        }
    } else if is_target && piece.is_some() && layout.cell_w >= 4 {
        let mstyle = base_style.with_fg(TARGET_DOT_FG).bold();
        let (l, r) = if view.ascii {
            ('<', '>')
        } else {
            ('⌜', '⌝')
        };
        buf.put(sq_x, mid_y, l, mstyle);
        buf.put(sq_x + layout.cell_w - 1, mid_y, r, mstyle);
    }
}

fn render_footer(buf: &mut ScreenBuffer, w: u16, h: u16, view: &RenderView<'_>) {
    let y = h.saturating_sub(1);
    let style = Style::plain()
        .with_bg(Color::Indexed(235))
        .with_fg(Color::Indexed(250));
    buf.fill_rect(0, y, w, 1, ' ', style);
    buf.write_str(1, y, w.saturating_sub(2), view.status_note, style);
}

/// Formats a board coordinate into algebraic `a1`-style inline text without allocating.
pub fn format_coord(coord: Coord, total_rows: u8) -> InlineText<6> {
    let mut out = InlineText::<6>::new();
    let file = (b'a' + (coord.col % 26)) as char;
    let rank = total_rows.saturating_sub(coord.row);
    let _ = write!(out, "{}{}", file, rank);
    out
}

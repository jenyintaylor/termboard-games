//! Pure-ASCII polymorphic terminal layout and header renderer honoring the native palette.

use std::fmt::Write as _;

use crate::core::{
    ActionList, Coord, Game, GameMode, GameStatus, InlineText, PromotionChoice, SearchStats, Side,
    TopologyKind, MAX_GAME_ACTIONS,
};

use super::boards::{render_art_board, render_compact_board, render_grid_board};
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{
    render_bottom_strip, render_help_modal, render_mode_modal, render_promotion_modal, ACCENT_FG,
    ALERT_FG, GOOD_FG, WARN_FG,
};

/// Active modal dialog displayed over the terminal surface.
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
    /// Whether pure-ASCII rendering is enabled.
    pub ascii: bool,
    /// Whether an agent search is actively running.
    pub agent_thinking: bool,
    /// Whether `AvA` autonomous stepping is paused.
    pub ava_paused: bool,
    /// Configured inter-move delay for `AvA` mode in milliseconds.
    pub ava_delay_ms: u64,
    /// Telemetry from the most recent completed agent move.
    pub last_stats: Option<SearchStats>,
    /// Transient single-line status message.
    pub status_note: &'a str,
    /// Active modal overlay, if any.
    pub modal: RenderModal<'a>,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum BoardTier {
    Art,
    Grid,
    Compact,
}

/// Computed board bounding coordinates for the active terminal viewport.
#[derive(Copy, Clone)]
pub struct Layout {
    tier: BoardTier,
    /// Left column of the rank label gutter.
    pub board_x: u16,
    /// Top row of the board body or border.
    pub board_y: u16,
    /// Total rendered width of the board including rank labels.
    pub board_w: u16,
    /// Row index containing file coordinate labels.
    pub file_y: u16,
}

/// Returns true if `(w, h)` can display a board of `(rows, cols)` cleanly.
#[inline]
pub fn viewport_fits(w: u16, h: u16, rows: u8, cols: u8) -> bool {
    compute_layout(w, h, rows as u16, cols as u16, false).is_some()
}

/// Renders the entire interface into `buf` without performing heap allocations.
pub fn render_ui(buf: &mut ScreenBuffer, view: &RenderView<'_>) {
    buf.clear(Style::plain());
    let w = buf.width();
    let h = buf.height();
    let geom = view.game.board().geometry();
    let is_intersections = geom.topology == TopologyKind::Intersections;

    let Some(layout) = compute_layout(w, h, geom.rows as u16, geom.cols as u16, is_intersections)
    else {
        render_too_small(buf, w, h, geom.rows as u16, geom.cols as u16);
        return;
    };

    render_header(buf, w, view);
    match layout.tier {
        BoardTier::Art => render_art_board(buf, &layout, view),
        BoardTier::Grid => render_grid_board(buf, &layout, view),
        BoardTier::Compact => render_compact_board(buf, &layout, view),
    }
    render_bottom_strip(buf, w, h, &layout, view);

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
    let min_w = (3 + cols.saturating_mul(2) + 2).max(24);
    let min_h = (2 + rows + 3).max(12);
    (min_w, min_h)
}

fn compute_layout(w: u16, h: u16, rows: u16, cols: u16, is_intersections: bool) -> Option<Layout> {
    if !is_intersections && cols <= 10 {
        let art_w = 3 + 2 + cols * 7;
        let art_h = 2 + rows * 3 + 1;
        let top_pad = if art_h + 5 <= h { 2 } else { 1 };
        if art_w + 2 <= w && top_pad + art_h + 3 <= h {
            return Some(Layout {
                tier: BoardTier::Art,
                board_x: w.saturating_sub(art_w) / 2,
                board_y: top_pad,
                board_w: art_w,
                file_y: top_pad + 2 + rows * 3,
            });
        }
    }

    if cols <= 13 {
        let grid_w = 3 + 1 + cols * 4;
        let grid_h = 1 + rows * 2 + 1;
        let top_pad = if grid_h + 6 <= h { 2 } else { 1 };
        if grid_w + 2 <= w && top_pad + grid_h + 3 <= h {
            return Some(Layout {
                tier: BoardTier::Grid,
                board_x: w.saturating_sub(grid_w) / 2,
                board_y: top_pad,
                board_w: grid_w,
                file_y: top_pad + 1 + rows * 2,
            });
        }
    }

    let (min_w, min_h) = min_viewport_for(rows, cols);
    if w < min_w || h < min_h {
        return None;
    }
    let cmp_w = 3 + cols * 2;
    let cmp_h = rows + 1;
    let top_pad = if cmp_h + 5 <= h { 2 } else { 1 };
    Some(Layout {
        tier: BoardTier::Compact,
        board_x: w.saturating_sub(cmp_w) / 2,
        board_y: top_pad,
        board_w: cmp_w,
        file_y: top_pad + rows,
    })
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
    buf.write_str(
        x1,
        y.saturating_sub(1),
        w,
        msg.as_str(),
        Style::plain().with_fg(WARN_FG).bold(),
    );
    buf.write_str(x2, y, w, hint.as_str(), Style::plain().dim());
}

fn render_header(buf: &mut ScreenBuffer, w: u16, view: &RenderView<'_>) {
    let mode_lbl = view.mode.label_for(
        view.game.side_label(Side::First),
        view.game.side_label(Side::Second),
    );
    let mut left = InlineText::<64>::new();
    let _ = write!(
        left,
        "termchess | {} | {}",
        view.game.title(),
        mode_lbl.as_str()
    );
    buf.write_str(
        1,
        0,
        w.saturating_sub(2),
        left.as_str(),
        Style::plain().bold(),
    );

    let (status_text, status_fg) = format_header_status(view);
    let slen = status_text.as_str().chars().count() as u16;
    if w > left.len() as u16 + slen + 3 {
        let rx = w.saturating_sub(slen + 1);
        buf.write_str(
            rx,
            0,
            slen + 1,
            status_text.as_str(),
            Style::plain().with_fg(status_fg).bold(),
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

/// Formats a board coordinate into algebraic `a1`-style inline text without allocating.
pub fn format_coord(coord: Coord, total_rows: u8) -> InlineText<6> {
    let mut out = InlineText::<6>::new();
    let file = (b'a' + (coord.col % 26)) as char;
    let rank = total_rows.saturating_sub(coord.row);
    let _ = write!(out, "{}{}", file, rank);
    out
}

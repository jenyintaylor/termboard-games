//! Responsive Nerd-Font-first polymorphic terminal layout and header renderer.

use std::fmt::Write as _;

use crate::core::{
    ActionList, Coord, Game, GameMode, GameStatus, InlineText, PieceView, PromotionChoice,
    SearchStats, Side, TopologyKind, MAX_GAME_ACTIONS,
};

use super::boards::{render_cell_board, render_intersection_board};
use super::menu_render::render_too_small_box;
use super::panel::{render_panel, PanelState};
use super::screen_state::DropList;
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{
    render_bottom_strip, render_drop_modal, render_help_modal, render_mode_modal,
    render_promotion_modal, ACCENT_FG, ALERT_FG, GOOD_FG, WARN_FG,
};

/// Piece and chrome glyph palette used by the terminal renderer.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum GlyphMode {
    /// Nerd Font v3 chess glyphs (outlined Font Awesome White, solid Material Design Black).
    #[default]
    Nerd,
    /// Standard Unicode symbols and box-drawing chrome.
    Unicode,
    /// Pure 7-bit ASCII glyphs and borders.
    Ascii,
}

impl GlyphMode {
    /// Returns true when borders and markers should stay strictly 7-bit ASCII.
    #[inline]
    pub const fn is_ascii(self) -> bool {
        matches!(self, Self::Ascii)
    }
}

/// Active modal dialog displayed over the terminal surface.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum RenderModal<'a> {
    /// No modal overlay is active.
    None,
    /// Inline promotion choice picker.
    Promotion(&'a [PromotionChoice]),
    /// Reserve hand drop piece picker (Shogi).
    DropSelect {
        /// Droppable reserve options with legal target counts.
        drops: &'a DropList,
        /// Highlighted index in `drops`.
        cursor: usize,
    },
    /// Three-mode switcher (`HvH`, `EvH`, `EvE`).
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
    /// Active reserve piece being targeted for a hand drop, if any.
    pub drop_piece: Option<PieceView>,
    /// Legal actions available from `selected` or `drop_piece`.
    pub legal_targets: &'a ActionList<MAX_GAME_ACTIONS>,
    /// Whether the board perspective is flipped (Second side at bottom).
    pub flipped: bool,
    /// Active glyph rendering mode (Nerd Font, Unicode, or ASCII).
    pub glyphs: GlyphMode,
    /// Whether an engine search is actively running.
    pub agent_thinking: bool,
    /// Whether `EvE` autonomous stepping is paused.
    pub eve_paused: bool,
    /// Configured inter-move delay for `EvE` mode in milliseconds.
    pub eve_delay_ms: u64,
    /// Telemetry from the most recent completed engine move.
    pub last_stats: Option<SearchStats>,
    /// Transient single-line status message.
    pub status_note: &'a str,
    /// Right-side panel focus, expansion, and scroll state.
    pub panel: &'a PanelState,
    /// Active modal overlay, if any.
    pub modal: RenderModal<'a>,
}

/// Computed dynamic board and optional right-panel geometry for the viewport.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Layout {
    /// Left column of the rank label gutter.
    pub board_x: u16,
    /// Top row of the board body or border.
    pub board_y: u16,
    /// Total rendered width of the board including rank labels.
    pub board_w: u16,
    /// Row index containing file coordinate labels.
    pub file_y: u16,
    /// Width of each square interior in terminal columns.
    pub cell_w: u16,
    /// Height of each square interior in terminal rows.
    pub cell_h: u16,
    /// Whether an outer frame border wraps the board.
    pub framed: bool,
    /// Whether inner horizontal and vertical dividers separate every square.
    pub grid_lines: bool,
    /// Left column of the right-side panel (`0` when hidden).
    pub panel_x: u16,
    /// Top row of the right-side panel.
    pub panel_y: u16,
    /// Width of the right-side panel (`0` when hidden).
    pub panel_w: u16,
    /// Height of the right-side panel (`0` when hidden).
    pub panel_h: u16,
}

impl Layout {
    /// Returns true when the viewport fits a side-by-side right panel.
    #[inline]
    pub const fn has_panel(&self) -> bool {
        self.panel_w > 0
    }
}

/// Returns true if `(w, h)` meets or exceeds the minimum viewport for `(rows, cols)`.
#[inline]
pub fn viewport_fits(w: u16, h: u16, rows: u8, cols: u8) -> bool {
    compute_layout(w, h, rows as u16, cols as u16, false).is_some()
}

/// Returns the computed `Layout` for `(w, h)` or `None` when below minimum dimensions.
#[inline]
pub fn compute_layout_for(
    w: u16,
    h: u16,
    rows: u8,
    cols: u8,
    is_intersections: bool,
) -> Option<Layout> {
    compute_layout(w, h, rows as u16, cols as u16, is_intersections)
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
        let (min_w, min_h) = min_viewport_for(geom.rows as u16, geom.cols as u16, is_intersections);
        render_too_small_box(buf, w, h, min_w, min_h);
        return;
    };

    render_header(buf, w, view);
    if is_intersections {
        render_intersection_board(buf, &layout, view);
    } else {
        render_cell_board(buf, &layout, view);
    }
    if layout.has_panel() {
        render_panel(buf, &layout, view);
    }
    render_bottom_strip(buf, w, h, &layout, view);

    let first_lbl = view.game.side_label(Side::First);
    let second_lbl = view.game.side_label(Side::Second);
    match view.modal {
        RenderModal::None => {}
        RenderModal::Promotion(choices) => render_promotion_modal(buf, w, h, choices, view.glyphs),
        RenderModal::DropSelect { drops, cursor } => {
            render_drop_modal(buf, w, h, drops, cursor, view.glyphs);
        }
        RenderModal::ModeSelect => {
            render_mode_modal(
                buf,
                w,
                h,
                view.mode,
                first_lbl,
                second_lbl,
                view.glyphs.is_ascii(),
            );
        }
        RenderModal::Help => render_help_modal(buf, w, h, view.game, view.glyphs.is_ascii()),
    }
}

const MAX_CELL_H: u16 = 12;
const MIN_PANEL_W: u16 = 26;
const MAX_PANEL_W: u16 = 44;
const MIN_FULL_PANEL_H: u16 = 22;
const PANEL_GAP: u16 = 1;

fn min_viewport_for(rows: u16, cols: u16, is_intersections: bool) -> (u16, u16) {
    if is_intersections {
        let min_w = (3 + cols.saturating_mul(2) + 2).max(24);
        let min_h = (rows + 1 + 3).max(12);
        (min_w, min_h)
    } else {
        let min_bw = 3 + 1 + cols.saturating_mul(3);
        let min_bh = 1 + rows.saturating_mul(2) + 1;
        ((min_bw + 2).max(24), (min_bh + 3).max(12))
    }
}

fn compute_layout(w: u16, h: u16, rows: u16, cols: u16, is_intersections: bool) -> Option<Layout> {
    let (min_w, min_h) = min_viewport_for(rows, cols, is_intersections);
    if w < min_w || h < min_h || rows == 0 || cols == 0 {
        return None;
    }

    let header_h = 1u16;
    let min_full_h = if is_intersections {
        rows + 7
    } else {
        1 + 3 + 1 + rows.saturating_mul(2) + 1
    };
    let bottom_h = if h >= min_full_h { 3 } else { 2 };
    let avail_w = w.saturating_sub(2);
    let avail_h = h.saturating_sub(header_h + bottom_h);

    if is_intersections {
        let candidates = [(4u16, 2u16), (3, 1), (2, 1)];
        for &(cw, ch) in &candidates {
            let bw = 5 + cols.saturating_sub(1) * cw;
            let bh = rows * ch + 1;
            if bw <= avail_w && bh <= avail_h {
                return Some(make_layout(
                    w, header_h, avail_h, avail_w, bw, bh, cw, ch, false, false,
                ));
            }
        }
        return None;
    }

    let max_ch = (avail_h.saturating_sub(2) / rows)
        .saturating_sub(1)
        .min(MAX_CELL_H);
    for ch in (3..=max_ch).rev() {
        let sprite_w = ch.saturating_mul(2);
        let gutter_w = sprite_w + 2;
        for cw in [gutter_w, sprite_w] {
            let (bw, bh) = cell_board_dims(rows, cols, cw, ch);
            if bw <= avail_w && bh <= avail_h {
                return Some(make_layout(
                    w, header_h, avail_h, avail_w, bw, bh, cw, ch, true, true,
                ));
            }
        }
    }

    let compact_candidates = [
        (5u16, 2u16),
        (4, 2),
        (3, 2),
        (2, 2),
        (5, 1),
        (4, 1),
        (3, 1),
        (2, 1),
    ];
    for &(cw, ch) in &compact_candidates {
        let (bw, bh) = cell_board_dims(rows, cols, cw, ch);
        if bw <= avail_w && bh <= avail_h {
            return Some(make_layout(
                w, header_h, avail_h, avail_w, bw, bh, cw, ch, true, true,
            ));
        }
    }
    None
}

#[inline]
const fn cell_board_dims(rows: u16, cols: u16, cw: u16, ch: u16) -> (u16, u16) {
    (3 + 1 + cols * (cw + 1), 1 + rows * (ch + 1) + 1)
}

#[allow(clippy::too_many_arguments)]
#[inline]
const fn make_layout(
    w: u16,
    header_h: u16,
    avail_h: u16,
    avail_w: u16,
    bw: u16,
    bh: u16,
    cell_w: u16,
    cell_h: u16,
    framed: bool,
    grid_lines: bool,
) -> Layout {
    let rem_w = avail_w.saturating_sub(bw + PANEL_GAP);
    let panel_w = if rem_w >= MIN_PANEL_W && bh >= 13 {
        if rem_w > MAX_PANEL_W {
            MAX_PANEL_W
        } else {
            rem_w
        }
    } else {
        0
    };
    let total_w = if panel_w > 0 {
        bw + PANEL_GAP + panel_w
    } else {
        bw
    };
    let board_x = w.saturating_sub(total_w) / 2;
    let board_y = header_h + avail_h.saturating_sub(bh) / 2;
    let file_y = board_y + bh - 1;
    let natural_h = bh.saturating_sub(1);
    let expanded_h = if avail_h < MIN_FULL_PANEL_H {
        avail_h
    } else {
        MIN_FULL_PANEL_H
    };
    let (panel_x, panel_y, panel_h) = if panel_w > 0 {
        if natural_h < expanded_h {
            let py = header_h + avail_h.saturating_sub(expanded_h) / 2;
            (board_x + bw + PANEL_GAP, py, expanded_h)
        } else {
            (board_x + bw + PANEL_GAP, board_y, natural_h)
        }
    } else {
        (0, 0, 0)
    };
    Layout {
        board_x,
        board_y,
        board_w: bw,
        file_y,
        cell_w,
        cell_h,
        framed,
        grid_lines,
        panel_x,
        panel_y,
        panel_w,
        panel_h,
    }
}

fn render_header(buf: &mut ScreenBuffer, w: u16, view: &RenderView<'_>) {
    let mode_lbl = view.mode.label_for(
        view.game.side_label(Side::First),
        view.game.side_label(Side::Second),
    );
    let mut left = InlineText::<64>::new();
    if w >= 28 {
        let _ = write!(
            left,
            "termchess | {} | {}",
            view.game.title(),
            mode_lbl.as_str()
        );
    } else {
        let _ = write!(left, "{} | {}", view.game.title(), mode_lbl.as_str());
    }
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
            if view.mode == GameMode::EvE && view.eve_paused {
                let _ = write!(out, "EvE PAUSED ({})", label);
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

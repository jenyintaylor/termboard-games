//! Responsive Nerd-Font-first polymorphic terminal layout and header renderer.

use std::fmt::Write as _;

use crate::core::{
    ActionList, Coord, Game, GameMode, GameStatus, InlineText, PieceView, PromotionChoice,
    SearchStats, Side, TopologyKind, MAX_GAME_ACTIONS,
};

use super::boards::{render_cell_board, render_intersection_board};
use super::layout::{compute_layout, min_viewport_for};
use super::menu_render::render_too_small_box;
use super::panel::{render_panel, PanelState};
use super::screen_state::DropList;
use super::surface::{Color, ScreenBuffer, Style};
use super::widgets::{
    render_bottom_strip, render_drop_modal, render_help_modal, render_mode_modal,
    render_promotion_modal, ACCENT_FG, ALERT_FG, GOOD_FG, WARN_FG,
};

pub use super::layout::Layout;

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

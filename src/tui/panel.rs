//! Right-side panel state, zero-alloc summary aggregation, framing, and scroll bounds.

use crate::core::{Coord, Game, PieceView, Side};

use super::panel_expanded::{
    draw_captured_expanded, draw_event_expanded, draw_history_expanded, draw_stats_expanded,
};
use super::panel_format::section_title;
use super::panel_views::{
    draw_captured_compact, draw_event_compact, draw_history_compact, draw_stats_compact,
};
use super::render::{Layout, RenderView};
use super::surface::{ScreenBuffer, Style};
use super::widgets::{ACCENT_FG, CURSOR_FG};

pub(crate) const MAX_KINDS: usize = 12;

/// Active keyboard focus region within the terminal interface.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum FocusTarget {
    /// Main board cursor and legal-target navigation.
    #[default]
    Board,
    /// Right-side telemetry, captures, event, and history panel.
    Panel,
}

/// Selectable bordered section inside the right-side panel.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum PanelSection {
    /// Material totals, balance delta, piece distribution, ply, and engine telemetry.
    Stats,
    /// Captured pieces and captured material points per side.
    Captured,
    /// Latest move summary and match status outcome.
    LastEvent,
    /// Scrollable move-pair history list.
    #[default]
    History,
}

impl PanelSection {
    /// Ordered sections from top to bottom.
    pub const ALL: [Self; 4] = [Self::Stats, Self::Captured, Self::LastEvent, Self::History];

    /// Zero-based index for fixed-array state lookup.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Moves focus one section downward, clamping at `History`.
    #[inline]
    pub const fn next(self) -> Self {
        match self {
            Self::Stats => Self::Captured,
            Self::Captured => Self::LastEvent,
            Self::LastEvent | Self::History => Self::History,
        }
    }

    /// Moves focus one section upward, clamping at `Stats`.
    #[inline]
    pub const fn prev(self) -> Self {
        match self {
            Self::Stats | Self::Captured => Self::Stats,
            Self::LastEvent => Self::Captured,
            Self::History => Self::LastEvent,
        }
    }

    /// Returns the uppercase border title for this section.
    #[inline]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Stats => "STATS & SCORE",
            Self::Captured => "CAPTURED",
            Self::LastEvent => "LAST EVENT",
            Self::History => "HISTORY",
        }
    }
}

/// Persistent zero-allocation state governing panel focus, expansion, and scrolling.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PanelState {
    /// Currently focused UI region (`Board` or `Panel`).
    pub focus: FocusTarget,
    /// Currently focused (or last-focused) section in the right panel.
    pub section: PanelSection,
    /// Whether the focused section fills the full panel height.
    pub expanded: bool,
    /// Per-section vertical scroll offset indexed by `PanelSection::index`.
    pub scroll: [usize; 4],
    /// Whether `History` automatically tracks the newest move pair.
    pub history_auto_follow: bool,
    /// Whether the right panel is visible at the active viewport dimensions.
    pub visible: bool,
}

impl Default for PanelState {
    fn default() -> Self {
        Self::new(false)
    }
}

impl PanelState {
    /// Constructs default panel state starting on the board with `History` selected.
    #[inline]
    pub const fn new(visible: bool) -> Self {
        Self {
            focus: FocusTarget::Board,
            section: PanelSection::History,
            expanded: false,
            scroll: [0; 4],
            history_auto_follow: true,
            visible,
        }
    }

    /// Updates panel visibility, collapsing expansion and restoring board focus when hidden.
    #[inline]
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if !visible {
            self.focus = FocusTarget::Board;
            self.expanded = false;
        }
    }

    /// Resets transient scroll and expansion state on restart or mode change.
    #[inline]
    pub fn reset_match_state(&mut self) {
        self.expanded = false;
        self.scroll = [0; 4];
        self.history_auto_follow = true;
    }

    /// Returns the section currently targeted by vertical scrolling.
    #[inline]
    pub const fn scroll_target(self) -> PanelSection {
        if self.expanded {
            self.section
        } else {
            PanelSection::History
        }
    }

    /// Resolves the clamped scroll offset for `section` given content and visible heights.
    #[inline]
    pub fn effective_scroll(self, section: PanelSection, total: usize, visible: usize) -> usize {
        let max_scroll = total.saturating_sub(visible);
        if section == PanelSection::History && self.history_auto_follow {
            max_scroll
        } else {
            self.scroll[section.index()].min(max_scroll)
        }
    }

    /// Applies a relative scroll delta clamped strictly to `[0, max_scroll]`.
    pub fn scroll_by(&mut self, delta: isize, total: usize, visible: usize) {
        let target = self.scroll_target();
        let max_scroll = total.saturating_sub(visible);
        let cur = self.effective_scroll(target, total, visible);
        let next = if delta < 0 {
            cur.saturating_sub(delta.unsigned_abs())
        } else {
            cur.saturating_add(delta as usize).min(max_scroll)
        };
        self.scroll[target.index()] = next;
        if target == PanelSection::History {
            self.history_auto_follow = next >= max_scroll;
        }
    }
}

#[derive(Copy, Clone)]
pub(crate) struct PieceBucket {
    pub(crate) kind_id: u8,
    pub(crate) name: &'static str,
    pub(crate) nerd: [&'static str; 2],
    pub(crate) unicode: [&'static str; 2],
    pub(crate) ascii: [char; 2],
    pub(crate) value: u16,
    pub(crate) board_counts: [u16; 2],
    pub(crate) captured_by: [u16; 2],
}

impl PieceBucket {
    const EMPTY: Self = Self {
        kind_id: 0,
        name: "",
        nerd: ["", ""],
        unicode: ["", ""],
        ascii: [' ', ' '],
        value: 0,
        board_counts: [0; 2],
        captured_by: [0; 2],
    };

    #[inline]
    pub(crate) fn glyphs_for(&self, side: Side) -> (&'static str, &'static str, char) {
        let i = side.index();
        let j = side.opponent().index();
        if !self.nerd[i].is_empty() || !self.unicode[i].is_empty() || self.ascii[i] != ' ' {
            (self.nerd[i], self.unicode[i], self.ascii[i])
        } else {
            (self.nerd[j], self.unicode[j], self.ascii[j])
        }
    }
}

pub(crate) struct PanelSummary {
    pub(crate) material: [u16; 2],
    pub(crate) total_pieces: [u16; 2],
    pub(crate) kinds: [PieceBucket; MAX_KINDS],
    pub(crate) kind_len: usize,
    pub(crate) captured_points: [u16; 2],
    pub(crate) captured_count: [u16; 2],
    pub(crate) capture_events: usize,
}

impl PanelSummary {
    pub(crate) fn from_game(game: &dyn Game) -> Self {
        let mut s = Self {
            material: [0; 2],
            total_pieces: [0; 2],
            kinds: [PieceBucket::EMPTY; MAX_KINDS],
            kind_len: 0,
            captured_points: [0; 2],
            captured_count: [0; 2],
            capture_events: 0,
        };
        let board = game.board();
        let geom = board.geometry();
        for r in 0..geom.rows {
            for c in 0..geom.cols {
                if let Some(pv) = board.piece_at_view(Coord::new(r, c)) {
                    let si = pv.side.index();
                    s.material[si] = s.material[si].saturating_add(pv.value);
                    s.total_pieces[si] = s.total_pieces[si].saturating_add(1);
                    if let Some(b) = s.bucket_mut(pv) {
                        b.board_counts[si] = b.board_counts[si].saturating_add(1);
                    }
                }
            }
        }
        if game.supports_drops() {
            for side in [Side::First, Side::Second] {
                let si = side.index();
                for slot in board.reserve_slots(side) {
                    let add = slot.piece.value.saturating_mul(slot.count as u16);
                    s.material[si] = s.material[si].saturating_add(add);
                    s.total_pieces[si] = s.total_pieces[si].saturating_add(slot.count as u16);
                }
            }
        }
        for rec in game.history() {
            if let Some(cap) = rec.captured {
                let si = rec.side.index();
                s.capture_events += 1;
                s.captured_count[si] = s.captured_count[si].saturating_add(1);
                s.captured_points[si] = s.captured_points[si].saturating_add(cap.value);
                if let Some(b) = s.bucket_mut(cap) {
                    b.captured_by[si] = b.captured_by[si].saturating_add(1);
                }
            }
        }
        s.kinds[..s.kind_len]
            .sort_unstable_by(|a, b| b.value.cmp(&a.value).then(a.kind_id.cmp(&b.kind_id)));
        s
    }

    fn bucket_mut(&mut self, pv: PieceView) -> Option<&mut PieceBucket> {
        let si = pv.side.index();
        for idx in 0..self.kind_len {
            if self.kinds[idx].kind_id == pv.kind_id {
                let b = &mut self.kinds[idx];
                b.nerd[si] = pv.nerd;
                b.unicode[si] = pv.unicode;
                b.ascii[si] = pv.ascii;
                return Some(b);
            }
        }
        if self.kind_len >= MAX_KINDS {
            return None;
        }
        let idx = self.kind_len;
        let mut b = PieceBucket {
            kind_id: pv.kind_id,
            name: pv.name,
            value: pv.value,
            ..PieceBucket::EMPTY
        };
        b.nerd[si] = pv.nerd;
        b.unicode[si] = pv.unicode;
        b.ascii[si] = pv.ascii;
        self.kinds[idx] = b;
        self.kind_len += 1;
        Some(&mut self.kinds[idx])
    }
}

/// Computes `(total_rows, visible_rows)` for the active scrollable panel view.
pub fn panel_scroll_bounds(game: &dyn Game, panel: &PanelState, panel_h: u16) -> (usize, usize) {
    if panel_h < 3 {
        return (0, 0);
    }
    if panel.expanded {
        let visible = panel_h.saturating_sub(2) as usize;
        let total = match panel.section {
            PanelSection::Stats => 8 + PanelSummary::from_game(game).kind_len,
            PanelSection::Captured => {
                let caps = game
                    .history()
                    .iter()
                    .filter(|r| r.captured.is_some())
                    .count();
                3 + caps.max(1)
            }
            PanelSection::LastEvent => 2 + game.history().len().max(1),
            PanelSection::History => game.history().len().max(1),
        };
        (total, visible)
    } else {
        let heights = allocate_section_heights(panel_h);
        let visible = heights[PanelSection::History.index()].saturating_sub(2) as usize;
        (game.history().len().div_ceil(2), visible)
    }
}

/// Renders the right-side four-section panel (or single expanded section) without allocating.
pub fn render_panel(buf: &mut ScreenBuffer, layout: &Layout, view: &RenderView<'_>) {
    if !layout.has_panel() || layout.panel_h < 3 {
        return;
    }
    let summary = PanelSummary::from_game(view.game);
    let (x, w, h) = (layout.panel_x, layout.panel_w, layout.panel_h);
    if view.panel.expanded {
        render_section(
            buf,
            x,
            layout.panel_y,
            w,
            h,
            view.panel.section,
            true,
            &summary,
            view,
        );
        return;
    }
    let heights = allocate_section_heights(h);
    let mut y = layout.panel_y;
    for sec in PanelSection::ALL {
        let sh = heights[sec.index()];
        if sh >= 3 {
            render_section(buf, x, y, w, sh, sec, false, &summary, view);
        }
        y = y.saturating_add(sh);
    }
}

fn allocate_section_heights(panel_h: u16) -> [u16; 4] {
    if panel_h < 12 {
        return [panel_h, 0, 0, 0];
    }
    let (stats, captured, event) = if panel_h >= 29 {
        (7u16, 4u16, 4u16)
    } else if panel_h >= 22 {
        (6u16, 4u16, 4u16)
    } else {
        (5u16, 4u16, 3u16)
    };
    [stats, captured, event, panel_h - stats - captured - event]
}

#[allow(clippy::too_many_arguments)]
fn render_section(
    buf: &mut ScreenBuffer,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    sec: PanelSection,
    expanded: bool,
    summary: &PanelSummary,
    view: &RenderView<'_>,
) {
    let inner_x = x + 2;
    let inner_w = w.saturating_sub(4);
    let inner_h = h.saturating_sub(2) as usize;
    let total = if expanded {
        panel_scroll_bounds(view.game, view.panel, h).0
    } else if sec == PanelSection::History {
        view.game.history().len().div_ceil(2)
    } else {
        0
    };
    let offset = if expanded || sec == PanelSection::History {
        view.panel.effective_scroll(sec, total, inner_h)
    } else {
        0
    };
    let base_title = if sec == PanelSection::Captured {
        view.game.reserve_section_title()
    } else {
        sec.title()
    };
    let title = section_title(base_title, sec, expanded, offset, total, inner_h);
    let focused = view.panel.focus == FocusTarget::Panel && view.panel.section == sec;
    let border_style = if focused {
        Style::plain().with_fg(CURSOR_FG).bold()
    } else {
        Style::plain().dim()
    };
    let title_style = if focused {
        Style::plain().with_fg(CURSOR_FG).bold()
    } else {
        Style::plain().with_fg(ACCENT_FG)
    };
    buf.fill_rect(x, y, w, h, ' ', Style::plain());
    buf.draw_box(
        x,
        y,
        w,
        h,
        title.as_str(),
        border_style,
        title_style,
        view.glyphs.is_ascii(),
    );

    let iy = y + 1;
    match (sec, expanded) {
        (PanelSection::Stats, false) => {
            draw_stats_compact(buf, inner_x, iy, inner_w, inner_h, summary, view)
        }
        (PanelSection::Captured, false) => {
            draw_captured_compact(buf, inner_x, iy, inner_w, inner_h, summary, view)
        }
        (PanelSection::LastEvent, false) => {
            draw_event_compact(buf, inner_x, iy, inner_w, inner_h, view)
        }
        (PanelSection::History, false) => draw_history_compact(
            buf,
            inner_x,
            iy,
            inner_w,
            inner_h,
            offset,
            view.game.history(),
        ),
        (PanelSection::Stats, true) => {
            draw_stats_expanded(buf, inner_x, iy, inner_w, inner_h, offset, summary, view)
        }
        (PanelSection::Captured, true) => {
            draw_captured_expanded(buf, inner_x, iy, inner_w, inner_h, offset, summary, view)
        }
        (PanelSection::LastEvent, true) => {
            draw_event_expanded(buf, inner_x, iy, inner_w, inner_h, offset, view)
        }
        (PanelSection::History, true) => {
            draw_history_expanded(buf, inner_x, iy, inner_w, inner_h, offset, view)
        }
    }
}

//! Polymorphic interactive TUI lifecycle, async agent polling, and frame rendering.

use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

use crate::core::{
    ActionList, Coord, GameMode, InlineText, MatchSession, SearchStats, Side, TopologyKind,
    MAX_GAME_ACTIONS,
};

use super::controller::default_cursor;
use super::input::{decode_bytes, KeyEvent};
use super::panel::PanelState;
use super::render::{compute_layout_for, render_ui, GlyphMode, RenderModal, RenderView};
use super::surface::ScreenBuffer;
use super::terminal::{
    interrupt_requested, poll_read_bytes, take_resize_flag, terminal_size, PollRead, TerminalGuard,
};
use super::worker::{AgentWorker, WorkerOutcome};

pub(crate) const MIN_EVE_DELAY_MS: u64 = 0;
pub(crate) const MAX_EVE_DELAY_MS: u64 = 2000;
pub(crate) const EVE_DELAY_STEP_MS: u64 = 100;

/// Polymorphic factory building concrete `MatchSession` objects for `TuiApp`.
pub trait SessionFactory {
    /// Builds a fresh `MatchSession` for `mode`.
    fn create_session(&self, mode: GameMode) -> MatchSession;
}

/// Runtime UI configuration options independent of any specific board game.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TuiConfig {
    /// Initial match mode (`HvH`, `EvH`, or `EvE`).
    pub mode: GameMode,
    /// Glyph mode used for pieces and board borders.
    pub glyphs: GlyphMode,
    /// Flip board perspective so `Side::Second` sits at the bottom.
    pub flipped: bool,
    /// Inter-move delay in milliseconds for `EvE` observation mode.
    pub eve_delay_ms: u64,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum ActiveModal {
    None,
    Promotion { from: Coord, to: Coord },
    ModeSelect,
    Help,
}

/// Interactive terminal application coordinator built purely over `core` traits.
pub struct TuiApp<F: SessionFactory> {
    pub(crate) factory: F,
    pub(crate) session: MatchSession,
    pub(crate) worker: AgentWorker,
    pub(crate) screen: ScreenBuffer,
    pub(crate) cursor: Coord,
    pub(crate) selected: Option<Coord>,
    pub(crate) legal_targets: ActionList<MAX_GAME_ACTIONS>,
    pub(crate) flipped: bool,
    pub(crate) glyphs: GlyphMode,
    pub(crate) eve_paused: bool,
    pub(crate) eve_step_pending: bool,
    pub(crate) eve_delay_ms: u64,
    pub(crate) agent_halted: bool,
    pub(crate) viewport_too_small: bool,
    pub(crate) next_agent_at: Instant,
    pub(crate) last_stats: Option<SearchStats>,
    pub(crate) status_note: InlineText<96>,
    pub(crate) panel: PanelState,
    pub(crate) modal: ActiveModal,
    pub(crate) dirty: bool,
}

impl<F: SessionFactory> TuiApp<F> {
    /// Constructs a new interactive TUI coordinator for the configured mode.
    pub fn new(factory: F, config: TuiConfig, width: u16, height: u16) -> Self {
        let session = factory.create_session(config.mode);
        let worker = AgentWorker::new();
        let flipped = config.flipped
            || matches!(
                config.mode,
                GameMode::EvH {
                    human_side: Side::Second
                }
            );
        let cursor = default_cursor(session.game(), flipped);
        let geom = session.game().board().geometry();
        let screen = ScreenBuffer::new(width, height);
        let is_inter = geom.topology == TopologyKind::Intersections;
        let layout = compute_layout_for(
            screen.width(),
            screen.height(),
            geom.rows,
            geom.cols,
            is_inter,
        );
        let too_small = layout.is_none();
        let panel_vis = layout.is_some_and(|l| l.has_panel());
        let mut app = Self {
            factory,
            session,
            worker,
            screen,
            cursor,
            selected: None,
            legal_targets: ActionList::new(),
            flipped,
            glyphs: config.glyphs,
            eve_paused: false,
            eve_step_pending: false,
            eve_delay_ms: config
                .eve_delay_ms
                .clamp(MIN_EVE_DELAY_MS, MAX_EVE_DELAY_MS),
            agent_halted: false,
            viewport_too_small: too_small,
            next_agent_at: Instant::now(),
            last_stats: None,
            status_note: InlineText::new(),
            panel: PanelState::new(panel_vis),
            modal: ActiveModal::None,
            dirty: true,
        };
        app.set_note("");
        app
    }

    /// Returns a reference to the active `MatchSession`.
    #[inline]
    pub fn session(&self) -> &MatchSession {
        &self.session
    }

    /// Returns the current keyboard cursor coordinate.
    #[inline]
    pub const fn cursor(&self) -> Coord {
        self.cursor
    }

    /// Returns the currently selected origin coordinate, if any.
    #[inline]
    pub const fn selected(&self) -> Option<Coord> {
        self.selected
    }

    /// Returns the current footer status message.
    #[inline]
    pub fn status_note(&self) -> &str {
        self.status_note.as_str()
    }

    /// Returns the right-side panel focus, expansion, and scroll state.
    #[inline]
    pub const fn panel(&self) -> &PanelState {
        &self.panel
    }

    /// Returns true if an engine search is currently active on the worker thread.
    #[inline]
    pub const fn is_agent_thinking(&self) -> bool {
        self.worker.is_thinking()
    }

    /// Returns true if `EvE` autonomous stepping is paused.
    #[inline]
    pub const fn is_eve_paused(&self) -> bool {
        self.eve_paused
    }

    /// Runs the full interactive TTY event loop until the user quits, EOF, or signal exit.
    pub fn run_interactive(&mut self) -> io::Result<()> {
        let mut guard = TerminalGuard::enter()?;
        let (mut w, mut h) = terminal_size();
        self.screen.resize(w, h);
        self.dirty = true;

        let mut raw_buf = [0u8; 64];
        let mut keys = [KeyEvent::Escape; 64];

        loop {
            if interrupt_requested() {
                break;
            }
            if take_resize_flag() {
                let (nw, nh) = terminal_size();
                if nw != w || nh != h {
                    w = nw;
                    h = nh;
                    self.screen.resize(w, h);
                    self.dirty = true;
                }
            }

            self.tick_agent();

            if self.dirty {
                let frame = self.render_diff_frame(w, h);
                guard.write_frame(frame)?;
                self.dirty = false;
            }

            match poll_read_bytes(&mut raw_buf, 25)? {
                PollRead::Timeout => {}
                PollRead::Eof => break,
                PollRead::Bytes(read_n) => {
                    let count = decode_bytes(&raw_buf[..read_n], &mut keys);
                    let mut should_quit = false;
                    for &key in &keys[..count] {
                        if !self.handle_key(key) {
                            should_quit = true;
                            break;
                        }
                    }
                    if should_quit {
                        break;
                    }
                }
            }
        }

        self.worker.cancel_session();
        Ok(())
    }

    /// Renders the current state into the internal double buffer and returns minimal ANSI diff.
    pub fn render_diff_frame(&mut self, width: u16, height: u16) -> &[u8] {
        self.screen.resize(width, height);
        self.draw_into_buffer();
        self.screen.diff_into_output()
    }

    /// Renders a complete line-delimited ANSI frame for `--once` inspection and screenshots.
    pub fn render_snapshot(&mut self, width: u16, height: u16) -> &[u8] {
        self.screen.resize(width, height);
        self.draw_into_buffer();
        self.screen.render_snapshot_lines()
    }

    fn draw_into_buffer(&mut self) {
        let geom = self.session.game().board().geometry();
        let is_inter = geom.topology == TopologyKind::Intersections;
        let layout = compute_layout_for(
            self.screen.width(),
            self.screen.height(),
            geom.rows,
            geom.cols,
            is_inter,
        );
        self.viewport_too_small = layout.is_none();
        self.panel
            .set_visible(layout.is_some_and(|l| l.has_panel()));
        let modal = match self.modal {
            ActiveModal::None => RenderModal::None,
            ActiveModal::Promotion { from, to } => {
                RenderModal::Promotion(self.session.game().promotion_choices(from, to))
            }
            ActiveModal::ModeSelect => RenderModal::ModeSelect,
            ActiveModal::Help => RenderModal::Help,
        };
        let view = RenderView {
            game: self.session.game(),
            mode: self.session.mode(),
            first_name: self.session.player_name(Side::First),
            second_name: self.session.player_name(Side::Second),
            cursor: self.cursor,
            selected: self.selected,
            legal_targets: &self.legal_targets,
            flipped: self.flipped,
            glyphs: self.glyphs,
            agent_thinking: self.worker.is_thinking(),
            eve_paused: self.eve_paused,
            eve_delay_ms: self.eve_delay_ms,
            last_stats: self.last_stats,
            status_note: self.status_note.as_str(),
            panel: &self.panel,
            modal,
        };
        render_ui(&mut self.screen, &view);
    }

    pub(crate) fn current_panel_height(&self) -> u16 {
        let geom = self.session.game().board().geometry();
        let is_inter = geom.topology == TopologyKind::Intersections;
        compute_layout_for(
            self.screen.width(),
            self.screen.height(),
            geom.rows,
            geom.cols,
            is_inter,
        )
        .map_or(0, |l| l.panel_h)
    }

    /// Advances asynchronous engine polling and scheduling without blocking.
    pub fn tick_agent(&mut self) {
        if let Some(outcome) = self.worker.poll_reply() {
            match outcome {
                WorkerOutcome::ReturnedPlayer { side, player } => {
                    self.eve_step_pending = false;
                    self.session.checkin_player(side, player);
                }
                WorkerOutcome::Completed {
                    side,
                    player,
                    decision,
                } => {
                    self.session.checkin_player(side, player);
                    let blocked = self.modal != ActiveModal::None
                        || (self.session.mode() == GameMode::EvE
                            && self.eve_paused
                            && !self.eve_step_pending);
                    if !blocked && side == self.session.game().side_to_move() {
                        self.eve_step_pending = false;
                        self.apply_agent_decision(decision);
                    }
                }
            }
            self.dirty = true;
        }

        if self.agent_halted || self.modal != ActiveModal::None || self.worker.is_busy() {
            return;
        }
        if !self.session.is_agent_turn() {
            return;
        }
        if self.session.mode() == GameMode::EvE && self.eve_paused && !self.eve_step_pending {
            return;
        }
        if Instant::now() < self.next_agent_at && !self.eve_step_pending {
            return;
        }

        let side = self.session.game().side_to_move();
        let Some(player) = self.session.checkout_player(side) else {
            return;
        };
        let snapshot = self.session.game().clone_game();
        if let Err(returned) = self.worker.start_think(side, player, snapshot) {
            self.session.checkin_player(side, returned);
            return;
        }
        self.dirty = true;
    }

    fn apply_agent_decision(&mut self, decision: Option<crate::core::AgentDecision>) {
        let Some(decision) = decision else {
            self.agent_halted = true;
            self.set_note("Engine halted: no legal action");
            return;
        };
        match self.session.apply_action(decision.action) {
            Ok(rec) => {
                self.last_stats = Some(decision.stats);
                self.selected = None;
                self.legal_targets.clear();
                let mut note = InlineText::<96>::new();
                let _ = write!(
                    note,
                    "{} played {}",
                    self.session.game().side_label(rec.side),
                    rec.notation.as_str()
                );
                self.status_note = note;
                let delay = if self.session.mode() == GameMode::EvE {
                    self.eve_delay_ms
                } else {
                    0
                };
                self.next_agent_at = Instant::now() + Duration::from_millis(delay);
            }
            Err(err) => {
                self.agent_halted = true;
                let mut note = InlineText::<96>::new();
                let _ = write!(note, "Engine halted: {} (press r to restart)", err);
                self.status_note = note;
            }
        }
    }

    pub(crate) fn reset_match(&mut self, mode: GameMode, auto_flip: bool) {
        self.worker.cancel_session();
        self.session = self.factory.create_session(mode);
        self.selected = None;
        self.legal_targets.clear();
        self.last_stats = None;
        self.panel.reset_match_state();
        self.eve_paused = false;
        self.eve_step_pending = false;
        self.agent_halted = false;
        self.next_agent_at = Instant::now();
        if auto_flip {
            self.flipped = matches!(
                mode,
                GameMode::EvH {
                    human_side: Side::Second
                }
            );
        }
        self.cursor = default_cursor(self.session.game(), self.flipped);
    }

    pub(crate) fn set_note(&mut self, text: &str) {
        self.status_note = InlineText::from_str_trunc(text);
    }
}

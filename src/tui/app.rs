//! Polymorphic interactive TUI lifecycle, async agent polling, and frame rendering.

use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

use crate::core::{
    ActionList, Coord, GameMode, InlineText, MatchSession, Player, SearchStats, Side,
};

use super::controller::default_cursor;
use super::input::{decode_bytes, KeyEvent};
use super::render::{render_ui, RenderModal, RenderView};
use super::surface::ScreenBuffer;
use super::terminal::{
    interrupt_requested, poll_read_bytes, take_resize_flag, terminal_size, TerminalGuard,
};
use super::worker::AgentWorker;

pub(crate) const MIN_AVA_DELAY_MS: u64 = 0;
pub(crate) const MAX_AVA_DELAY_MS: u64 = 2000;
pub(crate) const AVA_DELAY_STEP_MS: u64 = 100;

/// Polymorphic factory building concrete games and player pairs for `TuiApp`.
pub trait SessionFactory {
    /// Builds a fresh `MatchSession` for `mode`.
    fn create_session(&self, mode: GameMode) -> MatchSession;

    /// Builds a reusable pair of autonomous agent players `[First, Second]` for background search.
    fn create_agents(&self) -> [Box<dyn Player>; 2];
}

/// Runtime UI configuration options independent of any specific board game.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TuiConfig {
    /// Initial match mode (`HvH`, `AvH`, or `AvA`).
    pub mode: GameMode,
    /// Render strictly with ASCII characters when true.
    pub ascii: bool,
    /// Flip board perspective so `Side::Second` sits at the bottom.
    pub flipped: bool,
    /// Inter-move delay in milliseconds for `AvA` observation mode.
    pub ava_delay_ms: u64,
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
    pub(crate) legal_targets: ActionList<256>,
    pub(crate) flipped: bool,
    pub(crate) ascii: bool,
    pub(crate) ava_paused: bool,
    pub(crate) ava_step_pending: bool,
    pub(crate) ava_delay_ms: u64,
    pub(crate) next_agent_at: Instant,
    pub(crate) last_stats: Option<SearchStats>,
    pub(crate) status_note: InlineText<96>,
    pub(crate) modal: ActiveModal,
    pub(crate) dirty: bool,
}

impl<F: SessionFactory> TuiApp<F> {
    /// Constructs a new interactive TUI coordinator for the configured mode.
    pub fn new(factory: F, config: TuiConfig, width: u16, height: u16) -> Self {
        let session = factory.create_session(config.mode);
        let worker = AgentWorker::spawn(factory.create_agents());
        let flipped = config.flipped
            || matches!(
                config.mode,
                GameMode::AvH {
                    human_side: Side::Second
                }
            );
        let cursor = default_cursor(session.game(), flipped);
        let mut app = Self {
            factory,
            session,
            worker,
            screen: ScreenBuffer::new(width, height),
            cursor,
            selected: None,
            legal_targets: ActionList::new(),
            flipped,
            ascii: config.ascii,
            ava_paused: false,
            ava_step_pending: false,
            ava_delay_ms: config
                .ava_delay_ms
                .clamp(MIN_AVA_DELAY_MS, MAX_AVA_DELAY_MS),
            next_agent_at: Instant::now(),
            last_stats: None,
            status_note: InlineText::new(),
            modal: ActiveModal::None,
            dirty: true,
        };
        app.set_note("hjkl move | Space select/confirm | u unselect | m mode | ? help | q quit");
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

    /// Returns true if an agent search is currently active on the worker thread.
    #[inline]
    pub const fn is_agent_thinking(&self) -> bool {
        self.worker.is_thinking()
    }

    /// Returns true if `AvA` autonomous stepping is paused.
    #[inline]
    pub const fn is_ava_paused(&self) -> bool {
        self.ava_paused
    }

    /// Runs the full interactive TTY event loop until the user quits or signals termination.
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

            let read_n = poll_read_bytes(&mut raw_buf, 25)?;
            if read_n > 0 {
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

        self.worker.cancel_active();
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
            first_name: self.session.player_for(Side::First).name(),
            second_name: self.session.player_for(Side::Second).name(),
            cursor: self.cursor,
            selected: self.selected,
            legal_targets: &self.legal_targets,
            flipped: self.flipped,
            ascii: self.ascii,
            agent_thinking: self.worker.is_thinking(),
            ava_paused: self.ava_paused,
            ava_delay_ms: self.ava_delay_ms,
            last_stats: self.last_stats,
            status_note: self.status_note.as_str(),
            modal,
        };
        render_ui(&mut self.screen, &view);
    }

    /// Advances asynchronous agent polling and scheduling without blocking.
    pub fn tick_agent(&mut self) {
        if let Some(reply) = self.worker.poll_reply() {
            if reply.side == self.session.game().side_to_move() {
                if let Some(decision) = reply.decision {
                    if let Ok(rec) = self.session.apply_action(decision.action) {
                        self.last_stats = Some(decision.stats);
                        self.selected = None;
                        self.legal_targets.clear();
                        let mut note = InlineText::<96>::new();
                        let _ = write!(
                            note,
                            "{} played {} (d{} {}n {}ms)",
                            self.session.game().side_label(rec.side),
                            rec.notation.as_str(),
                            decision.stats.depth,
                            decision.stats.nodes,
                            decision.stats.elapsed_ms
                        );
                        self.status_note = note;
                        let delay = if self.session.mode() == GameMode::AvA {
                            self.ava_delay_ms
                        } else {
                            0
                        };
                        self.next_agent_at = Instant::now() + Duration::from_millis(delay);
                    }
                } else {
                    self.set_note("Agent had no legal action");
                }
            }
            self.dirty = true;
        }

        if self.modal != ActiveModal::None || self.worker.is_thinking() {
            return;
        }
        if !self.session.is_agent_turn() {
            return;
        }
        if self.session.mode() == GameMode::AvA && self.ava_paused && !self.ava_step_pending {
            return;
        }
        if Instant::now() < self.next_agent_at && !self.ava_step_pending {
            return;
        }

        self.ava_step_pending = false;
        let side = self.session.game().side_to_move();
        let snapshot = self.session.game().clone_game();
        self.worker.start_think(side, snapshot);
        self.dirty = true;
    }

    pub(crate) fn reset_match(&mut self, mode: GameMode, auto_flip: bool) {
        self.worker.reset();
        self.session = self.factory.create_session(mode);
        self.selected = None;
        self.legal_targets.clear();
        self.last_stats = None;
        self.ava_paused = false;
        self.ava_step_pending = false;
        self.next_agent_at = Instant::now();
        if auto_flip {
            self.flipped = matches!(
                mode,
                GameMode::AvH {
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

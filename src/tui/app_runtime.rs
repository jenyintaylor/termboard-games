//! Interactive event loop, screen rendering dispatch, and async worker orchestration for `TuiApp`.

use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

use crate::core::{AgentDecision, GameInstructions, GameMode, InlineText, Side, TopologyKind};

use super::app::{ActiveModal, SessionFactory, TuiApp};
use super::input::{decode_bytes, KeyEvent};
use super::instructions_render::{instructions_scroll_bounds, render_instructions};
use super::menu_render::{render_main_menu, MenuRenderView};
use super::render::{compute_layout_for, render_ui, RenderModal, RenderView};
use super::screen_state::{ActiveScreen, InstructionsReturn};
use super::terminal::{
    interrupt_requested, poll_read_bytes, take_resize_flag, terminal_size, PollRead, TerminalGuard,
};
use super::worker::WorkerOutcome;

impl<F: SessionFactory> TuiApp<F> {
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

    pub(crate) fn active_instructions_doc(&self, tab: usize) -> Option<&'static GameInstructions> {
        let catalog = self.factory.catalog();
        if let Some(desc) = catalog.get(tab) {
            return Some(desc.instructions);
        }
        if let Some(desc) = catalog.first() {
            return Some(desc.instructions);
        }
        self.session.game().instructions()
    }

    fn draw_into_buffer(&mut self) {
        match self.active_screen {
            ActiveScreen::MainMenu => {
                let catalog = self.factory.catalog();
                self.menu.clamp_focus(catalog, self.has_active_match);
                let view = MenuRenderView {
                    catalog,
                    menu: self.menu,
                    has_active_match: self.has_active_match,
                    active_game_title: self.session.game().title(),
                    active_ply: self.session.game().ply_count(),
                    ascii: self.glyphs.is_ascii(),
                };
                self.viewport_too_small = !render_main_menu(&mut self.screen, &view);
                return;
            }
            ActiveScreen::Instructions {
                tab,
                scroll,
                return_to,
            } => {
                let catalog = self.factory.catalog();
                let Some(doc) = self.active_instructions_doc(tab) else {
                    self.active_screen = match return_to {
                        InstructionsReturn::MainMenu => ActiveScreen::MainMenu,
                        InstructionsReturn::Match => ActiveScreen::Match,
                    };
                    return;
                };
                let (total, visible) =
                    instructions_scroll_bounds(doc, self.screen.width(), self.screen.height());
                let clamped = scroll.min(total.saturating_sub(visible));
                self.active_screen = ActiveScreen::Instructions {
                    tab,
                    scroll: clamped,
                    return_to,
                };
                let ok = render_instructions(
                    &mut self.screen,
                    catalog,
                    doc,
                    tab,
                    clamped,
                    self.glyphs.is_ascii(),
                );
                self.viewport_too_small = !ok;
                return;
            }
            ActiveScreen::Match => {}
        }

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
            ActiveModal::DropSelect => RenderModal::DropSelect {
                drops: &self.drop_options,
                cursor: self.drop_cursor,
            },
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
            drop_piece: self.drop_piece,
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
                    let blocked = self.active_screen != ActiveScreen::Match
                        || self.modal != ActiveModal::None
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

        if self.active_screen != ActiveScreen::Match
            || self.agent_halted
            || self.modal != ActiveModal::None
            || self.worker.is_busy()
        {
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

    fn apply_agent_decision(&mut self, decision: Option<AgentDecision>) {
        let Some(decision) = decision else {
            self.agent_halted = true;
            self.set_note("Engine halted: no legal action");
            return;
        };
        match self.session.apply_action(decision.action) {
            Ok(rec) => {
                self.last_stats = Some(decision.stats);
                self.selected = None;
                self.drop_piece = None;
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
}

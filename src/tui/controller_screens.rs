//! Input handlers for Main Menu, scrollable Instructions viewer, Shogi hand drops, and Go pass.

use std::fmt::Write as _;
use std::time::Instant;

use crate::core::{Action, Coord, InlineText, MAX_GAME_ACTIONS};

use super::app::{ActiveModal, SessionFactory, TuiApp};
use super::controller_nav::collect_unique_targets;
use super::input::KeyEvent;
use super::instructions_render::instructions_scroll_bounds;
use super::screen_state::{ActiveScreen, InstructionsReturn, MenuRow};

impl<F: SessionFactory> TuiApp<F> {
    pub(crate) fn open_main_menu(&mut self) {
        self.worker.cancel_turn();
        self.modal = ActiveModal::None;
        let catalog = self.factory.catalog();
        self.menu.clamp_focus(catalog, self.has_active_match);
        self.active_screen = ActiveScreen::MainMenu;
        self.sync_viewport_fit();
    }

    pub(crate) fn open_instructions(&mut self, return_to: InstructionsReturn) {
        let catalog = self.factory.catalog();
        if catalog.is_empty() && self.session.game().instructions().is_none() {
            self.set_note("No instructions available for this game");
            return;
        }
        self.worker.cancel_turn();
        self.modal = ActiveModal::None;
        let tab = match return_to {
            InstructionsReturn::MainMenu => self.menu.game_index,
            InstructionsReturn::Match => self.active_spec.game_index,
        };
        let clamped_tab = if catalog.is_empty() {
            0
        } else {
            tab.min(catalog.len() - 1)
        };
        self.active_screen = ActiveScreen::Instructions {
            tab: clamped_tab,
            scroll: 0,
            return_to,
        };
        self.sync_viewport_fit();
    }

    pub(crate) fn handle_menu_key(&mut self, key: KeyEvent) -> bool {
        let catalog = self.factory.catalog();
        self.menu.clamp_focus(catalog, self.has_active_match);
        match key {
            KeyEvent::Quit => return false,
            KeyEvent::Unselect | KeyEvent::Escape | KeyEvent::MainMenu => {
                if self.has_active_match {
                    self.active_screen = ActiveScreen::Match;
                    self.sync_viewport_fit();
                }
            }
            KeyEvent::Instructions => {
                self.open_instructions(InstructionsReturn::MainMenu);
            }
            KeyEvent::Down | KeyEvent::FocusDown => {
                self.menu.move_focus(1, catalog, self.has_active_match);
            }
            KeyEvent::Up | KeyEvent::FocusUp => {
                self.menu.move_focus(-1, catalog, self.has_active_match);
            }
            KeyEvent::Left | KeyEvent::FocusLeft => {
                self.menu.cycle_option(-1, catalog, self.has_active_match);
            }
            KeyEvent::Right | KeyEvent::FocusRight => {
                self.menu.cycle_option(1, catalog, self.has_active_match);
            }
            KeyEvent::Digit(d) if d >= 1 && (d as usize) <= catalog.len() => {
                self.menu.game_index = (d - 1) as usize;
                self.menu.clamp_focus(catalog, self.has_active_match);
            }
            KeyEvent::SelectConfirm | KeyEvent::Enter => match self.menu.focus {
                MenuRow::Game | MenuRow::BoardSize | MenuRow::Mode => {
                    self.menu.cycle_option(1, catalog, self.has_active_match);
                }
                MenuRow::StartMatch => {
                    let spec = self.menu.match_spec(catalog);
                    self.launch_match(spec, true);
                }
                MenuRow::ResumeMatch => {
                    if self.has_active_match {
                        self.active_screen = ActiveScreen::Match;
                        self.sync_viewport_fit();
                    }
                }
                MenuRow::Instructions => {
                    self.open_instructions(InstructionsReturn::MainMenu);
                }
                MenuRow::Quit => return false,
            },
            _ => {}
        }
        true
    }

    pub(crate) fn handle_instructions_key(
        &mut self,
        tab: usize,
        scroll: usize,
        return_to: InstructionsReturn,
        key: KeyEvent,
    ) -> bool {
        let catalog = self.factory.catalog();
        let tab_count = catalog.len();
        match key {
            KeyEvent::Quit => return false,
            KeyEvent::Unselect | KeyEvent::Escape | KeyEvent::Instructions => {
                self.active_screen = match return_to {
                    InstructionsReturn::MainMenu => ActiveScreen::MainMenu,
                    InstructionsReturn::Match => ActiveScreen::Match,
                };
                self.sync_viewport_fit();
            }
            KeyEvent::MainMenu => {
                self.open_main_menu();
            }
            KeyEvent::Left | KeyEvent::FocusLeft if tab_count > 1 => {
                let next_tab = if tab == 0 { tab_count - 1 } else { tab - 1 };
                self.active_screen = ActiveScreen::Instructions {
                    tab: next_tab,
                    scroll: 0,
                    return_to,
                };
            }
            KeyEvent::Right | KeyEvent::FocusRight if tab_count > 1 => {
                let next_tab = (tab + 1) % tab_count;
                self.active_screen = ActiveScreen::Instructions {
                    tab: next_tab,
                    scroll: 0,
                    return_to,
                };
            }
            KeyEvent::Digit(d) if d >= 1 && (d as usize) <= tab_count => {
                let next_tab = (d - 1) as usize;
                self.active_screen = ActiveScreen::Instructions {
                    tab: next_tab,
                    scroll: 0,
                    return_to,
                };
            }
            KeyEvent::Down | KeyEvent::FocusDown | KeyEvent::SelectConfirm => {
                self.scroll_instructions(tab, scroll, return_to, 1);
            }
            KeyEvent::Up | KeyEvent::FocusUp => {
                self.scroll_instructions(tab, scroll, return_to, -1);
            }
            _ => {}
        }
        true
    }

    fn scroll_instructions(
        &mut self,
        tab: usize,
        scroll: usize,
        return_to: InstructionsReturn,
        delta: isize,
    ) {
        let Some(doc) = self.active_instructions_doc(tab) else {
            return;
        };
        let (total, visible) =
            instructions_scroll_bounds(doc, self.screen.width(), self.screen.height());
        let max_scroll = total.saturating_sub(visible);
        let cur = scroll.min(max_scroll);
        let next = if delta < 0 {
            cur.saturating_sub(delta.unsigned_abs())
        } else {
            cur.saturating_add(delta as usize).min(max_scroll)
        };
        self.active_screen = ActiveScreen::Instructions {
            tab,
            scroll: next,
            return_to,
        };
    }

    pub(crate) fn open_drop_picker(&mut self) {
        if !self.session.game().supports_drops() {
            return;
        }
        if self.session.game().status().is_terminal() {
            self.set_note("Match ended — press r to restart or g for Main Menu");
            return;
        }
        if !self.session.is_human_turn() {
            self.set_note("Engine turn in progress");
            return;
        }
        self.drop_options.populate(self.session.game());
        if self.drop_options.is_empty() {
            self.set_note("No legal hand drops available");
            return;
        }
        self.selected = None;
        self.drop_piece = None;
        self.legal_targets.clear();
        self.drop_cursor = 0;
        self.modal = ActiveModal::DropSelect;
        self.set_note("Pick a hand piece to drop (1-7 or j/k + Space)");
    }

    pub(crate) fn handle_drop_modal_key(&mut self, key: KeyEvent) {
        let len = self.drop_options.len();
        match key {
            KeyEvent::Unselect | KeyEvent::Escape | KeyEvent::DropPiece => {
                self.modal = ActiveModal::None;
                self.set_note("Drop cancelled");
            }
            KeyEvent::Down | KeyEvent::FocusDown if len > 0 => {
                self.drop_cursor = (self.drop_cursor + 1).min(len - 1);
            }
            KeyEvent::Up | KeyEvent::FocusUp if len > 0 => {
                self.drop_cursor = self.drop_cursor.saturating_sub(1);
            }
            KeyEvent::Digit(d) if d >= 1 && (d as usize) <= len => {
                self.begin_drop_targeting((d - 1) as usize);
            }
            KeyEvent::SelectConfirm | KeyEvent::Enter if self.drop_cursor < len => {
                self.begin_drop_targeting(self.drop_cursor);
            }
            _ => {}
        }
    }

    fn begin_drop_targeting(&mut self, idx: usize) {
        let Some(opt) = self.drop_options.get(idx) else {
            self.modal = ActiveModal::None;
            return;
        };
        self.modal = ActiveModal::None;
        self.legal_targets.clear();
        self.session
            .game()
            .legal_drops_for(opt.piece.kind_id, &mut self.legal_targets);
        let mut unique = [Coord::new(0, 0); MAX_GAME_ACTIONS];
        let count = collect_unique_targets(&self.legal_targets, &mut unique);
        if count == 0 {
            self.set_note("No legal drop squares for selected piece");
            return;
        }
        self.drop_return_cursor = self.cursor;
        self.drop_piece = Some(opt.piece);
        self.cursor = unique[0];
        let mut note = InlineText::<96>::new();
        let _ = write!(
            note,
            "Drop {} ({} legal) — hjkl + Space to drop, u/Esc cancel",
            opt.piece.name, count
        );
        self.status_note = note;
    }

    pub(crate) fn confirm_drop_target(&mut self) {
        let Some(pv) = self.drop_piece else {
            return;
        };
        let to = self.cursor;
        let legal = self
            .legal_targets
            .iter()
            .any(|a| a.target_coord() == Some(to));
        if !legal {
            self.set_note("Illegal drop square — move to a highlighted target or press u");
            return;
        }
        self.execute_human_action(Action::Drop {
            piece_kind: pv.kind_id,
            to,
        });
    }

    pub(crate) fn handle_pass_key(&mut self) {
        if !self.session.game().supports_pass() {
            return;
        }
        if self.session.game().status().is_terminal() {
            self.set_note("Match ended — press r to restart or g for Main Menu");
            return;
        }
        if !self.session.is_human_turn() {
            self.set_note("Engine turn in progress");
            return;
        }
        match self.session.apply_action(Action::Pass) {
            Ok(rec) => {
                self.selected = None;
                self.drop_piece = None;
                self.legal_targets.clear();
                self.next_agent_at = Instant::now();
                let mut note = InlineText::<96>::new();
                if self.session.game().status().is_terminal() {
                    if let Some(tel) = self.session.game().telemetry() {
                        let _ = write!(
                            note,
                            "{} passed — {}",
                            self.session.game().side_label(rec.side),
                            tel.extra_line.as_str()
                        );
                    } else {
                        let _ = write!(
                            note,
                            "{} passed — Match scored",
                            self.session.game().side_label(rec.side)
                        );
                    }
                } else {
                    let _ = write!(
                        note,
                        "{} passed ({} to move — x again scores & ends)",
                        self.session.game().side_label(rec.side),
                        self.session
                            .game()
                            .side_label(self.session.game().side_to_move())
                    );
                }
                self.status_note = note;
            }
            Err(_) => {
                self.set_note("Pass rejected");
            }
        }
    }
}

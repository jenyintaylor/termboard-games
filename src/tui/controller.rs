//! Keyboard command controller for Vim navigation, legal-target hopping, panel focus, and modals.

use std::fmt::Write as _;
use std::time::Instant;

use crate::core::{Action, Coord, GameMode, InlineText, Side, TopologyKind, MAX_GAME_ACTIONS};

use super::app::{ActiveModal, SessionFactory, TuiApp, EVE_DELAY_STEP_MS, MAX_EVE_DELAY_MS};
use super::controller_nav::{collect_unique_targets, pick_promotion, pick_target_in_direction};
use super::input::KeyEvent;
use super::panel::{panel_scroll_bounds, FocusTarget};
use super::screen_state::{ActiveScreen, InstructionsReturn};

impl<F: SessionFactory> TuiApp<F> {
    /// Processes a single keyboard event; returns `false` when the application should exit.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key == KeyEvent::CtrlC {
            return false;
        }
        if self.viewport_too_small {
            return key != KeyEvent::Quit;
        }

        self.dirty = true;
        match self.active_screen {
            ActiveScreen::MainMenu => return self.handle_menu_key(key),
            ActiveScreen::Instructions {
                tab,
                scroll,
                return_to,
            } => return self.handle_instructions_key(tab, scroll, return_to, key),
            ActiveScreen::Match => {}
        }

        match self.modal {
            ActiveModal::Promotion { from, to } => {
                self.handle_promotion_key(from, to, key);
                return true;
            }
            ActiveModal::DropSelect => {
                if key == KeyEvent::Quit {
                    return false;
                }
                self.handle_drop_modal_key(key);
                return true;
            }
            ActiveModal::ModeSelect => {
                if key == KeyEvent::Quit {
                    return false;
                }
                self.handle_mode_key(key);
                return true;
            }
            ActiveModal::Help => {
                if matches!(
                    key,
                    KeyEvent::ToggleHelp
                        | KeyEvent::Escape
                        | KeyEvent::Unselect
                        | KeyEvent::SelectConfirm
                        | KeyEvent::Enter
                ) {
                    self.modal = ActiveModal::None;
                } else if key == KeyEvent::Quit {
                    return false;
                }
                return true;
            }
            ActiveModal::None => {}
        }

        let panel_h = self.current_panel_height();
        self.panel.set_visible(panel_h > 0);
        if self.panel.focus == FocusTarget::Panel {
            return self.handle_panel_key(key, panel_h);
        }

        match key {
            KeyEvent::Quit => return false,
            KeyEvent::FocusRight => {
                if self.panel.visible {
                    self.panel.focus = FocusTarget::Panel;
                }
            }
            KeyEvent::Left => self.move_cursor(0, -1),
            KeyEvent::Right => self.move_cursor(0, 1),
            KeyEvent::Up => self.move_cursor(-1, 0),
            KeyEvent::Down => self.move_cursor(1, 0),
            KeyEvent::SelectConfirm => self.handle_space(),
            KeyEvent::Unselect | KeyEvent::Escape => self.clear_selection(),
            KeyEvent::DropPiece => self.open_drop_picker(),
            KeyEvent::PassTurn => self.handle_pass_key(),
            other => return self.handle_global_key(other),
        }
        true
    }

    fn handle_panel_key(&mut self, key: KeyEvent, panel_h: u16) -> bool {
        match key {
            KeyEvent::Quit => return false,
            KeyEvent::FocusLeft => self.panel.focus = FocusTarget::Board,
            KeyEvent::FocusDown => self.panel.section = self.panel.section.next(),
            KeyEvent::FocusUp => self.panel.section = self.panel.section.prev(),
            KeyEvent::SelectConfirm => self.panel.expanded = !self.panel.expanded,
            KeyEvent::Down => {
                let (total, visible) =
                    panel_scroll_bounds(self.session.game(), &self.panel, panel_h);
                self.panel.scroll_by(1, total, visible);
            }
            KeyEvent::Up => {
                let (total, visible) =
                    panel_scroll_bounds(self.session.game(), &self.panel, panel_h);
                self.panel.scroll_by(-1, total, visible);
            }
            KeyEvent::Unselect | KeyEvent::Escape => {
                if self.panel.expanded {
                    self.panel.expanded = false;
                } else {
                    self.panel.focus = FocusTarget::Board;
                }
            }
            KeyEvent::Left | KeyEvent::Right | KeyEvent::FocusRight => {}
            other => return self.handle_global_key(other),
        }
        true
    }

    fn handle_global_key(&mut self, key: KeyEvent) -> bool {
        match key {
            KeyEvent::MainMenu => {
                if !self.factory.catalog().is_empty() {
                    self.open_main_menu();
                }
            }
            KeyEvent::Instructions => {
                self.open_instructions(InstructionsReturn::Match);
            }
            KeyEvent::ModeMenu => {
                self.worker.cancel_turn();
                self.modal = ActiveModal::ModeSelect;
            }
            KeyEvent::ToggleHelp => {
                self.worker.cancel_turn();
                self.modal = ActiveModal::Help;
            }
            KeyEvent::FlipBoard => {
                self.flipped = !self.flipped;
                self.set_note("Board orientation flipped");
            }
            KeyEvent::Restart => {
                self.reset_match(self.session.mode(), false);
                self.set_note("Match restarted");
            }
            KeyEvent::TogglePause => self.toggle_eve_pause(),
            KeyEvent::StepAgent => self.step_eve_once(),
            KeyEvent::Slower => {
                self.eve_delay_ms = (self.eve_delay_ms + EVE_DELAY_STEP_MS).min(MAX_EVE_DELAY_MS);
                let mut note = InlineText::<96>::new();
                let _ = write!(note, "EvE delay: {}ms", self.eve_delay_ms);
                self.status_note = note;
            }
            KeyEvent::Faster => {
                self.eve_delay_ms = self.eve_delay_ms.saturating_sub(EVE_DELAY_STEP_MS);
                let mut note = InlineText::<96>::new();
                let _ = write!(note, "EvE delay: {}ms", self.eve_delay_ms);
                self.status_note = note;
            }
            _ => {}
        }
        true
    }

    fn toggle_eve_pause(&mut self) {
        if self.session.mode() == GameMode::EvE {
            self.eve_paused = !self.eve_paused;
            if self.eve_paused {
                self.eve_step_pending = false;
                self.worker.cancel_turn();
                self.set_note("EvE paused — press p to resume or n to step");
            } else {
                self.next_agent_at = Instant::now();
                self.set_note("EvE resumed");
            }
        } else {
            self.set_note("Pause applies to EvE mode (press m to switch mode)");
        }
    }

    fn step_eve_once(&mut self) {
        if self.session.mode() == GameMode::EvE {
            self.eve_paused = true;
            self.eve_step_pending = true;
            self.next_agent_at = Instant::now();
            self.set_note("Stepping one EvE ply...");
        }
    }

    fn clear_selection(&mut self) {
        if self.drop_piece.take().is_some() {
            self.legal_targets.clear();
            self.cursor = self.drop_return_cursor;
            self.set_note("Drop cancelled");
            return;
        }
        if let Some(origin) = self.selected.take() {
            self.legal_targets.clear();
            self.cursor = origin;
            self.set_note("Selection cleared");
        }
    }

    fn move_cursor(&mut self, dr_screen: i16, dc_screen: i16) {
        let geom = self.session.game().board().geometry();
        let (dr, dc) = if self.flipped {
            (-dr_screen, -dc_screen)
        } else {
            (dr_screen, dc_screen)
        };
        if self.selected.is_some() || self.drop_piece.is_some() {
            let mut targets = [Coord::new(0, 0); MAX_GAME_ACTIONS];
            let count = collect_unique_targets(&self.legal_targets, &mut targets);
            if let Some(next) = pick_target_in_direction(&targets[..count], self.cursor, dr, dc) {
                self.cursor = next;
            }
            return;
        }
        let nr = (self.cursor.row as i16 + dr).clamp(0, geom.rows as i16 - 1) as u8;
        let nc = (self.cursor.col as i16 + dc).clamp(0, geom.cols as i16 - 1) as u8;
        self.cursor = Coord::new(nr, nc);
        self.status_note.clear();
    }

    fn handle_space(&mut self) {
        if self.session.game().status().is_terminal() {
            self.set_note("Match ended — press r to restart or m to switch mode");
            return;
        }
        if !self.session.is_human_turn() {
            self.set_note("Engine turn in progress — press m to switch mode or p to pause EvE");
            return;
        }

        if self.drop_piece.is_some() {
            self.confirm_drop_target();
            return;
        }

        let geom = self.session.game().board().geometry();
        if geom.topology == TopologyKind::Intersections {
            let place = Action::Place { at: self.cursor };
            if let Ok(rec) = self.session.apply_action(place) {
                self.next_agent_at = Instant::now();
                let mut note = InlineText::<96>::new();
                let _ = write!(
                    note,
                    "{} placed {}",
                    self.session.game().side_label(rec.side),
                    rec.notation.as_str()
                );
                self.status_note = note;
            } else {
                self.set_note("Illegal placement (occupied, suicide, or superko)");
            }
            return;
        }

        match self.selected {
            None => self.select_at_cursor(),
            Some(from) => self.confirm_target(from),
        }
    }

    fn select_at_cursor(&mut self) {
        self.legal_targets.clear();
        self.session
            .game()
            .legal_targets_from(self.cursor, &mut self.legal_targets);
        let mut unique = [Coord::new(0, 0); MAX_GAME_ACTIONS];
        let unique_count = collect_unique_targets(&self.legal_targets, &mut unique);
        let sq = self.session.game().board().format_coord(self.cursor);
        let mut note = InlineText::<96>::new();
        if unique_count == 0 {
            let side_label = self
                .session
                .game()
                .side_label(self.session.game().side_to_move());
            let _ = write!(
                note,
                "No legal moves from {} ({} to move)",
                sq.as_str(),
                side_label
            );
        } else {
            self.selected = Some(self.cursor);
            self.cursor = unique[0];
            let _ = write!(
                note,
                "Selected {} ({} legal) — hjkl + Space to act, u to unselect",
                sq.as_str(),
                unique_count
            );
        }
        self.status_note = note;
    }

    fn confirm_target(&mut self, from: Coord) {
        let to = self.cursor;
        if to == from {
            self.set_note("Move cursor to a highlighted target + Space, or u to unselect");
            return;
        }
        let is_target = self
            .legal_targets
            .iter()
            .any(|a| a.target_coord() == Some(to));
        if !is_target {
            let fsq = self.session.game().board().format_coord(from);
            let tsq = self.session.game().board().format_coord(to);
            let mut note = InlineText::<96>::new();
            let _ = write!(
                note,
                "Illegal target {} for {} — press u to unselect",
                tsq.as_str(),
                fsq.as_str()
            );
            self.status_note = note;
            return;
        }

        let promos = self.session.game().promotion_choices(from, to);
        if !promos.is_empty() {
            self.modal = ActiveModal::Promotion { from, to };
            let mut note = InlineText::<96>::new();
            note.push_str("Promote:");
            for (idx, choice) in promos.iter().enumerate() {
                let _ = write!(note, " {}/{} {}", idx + 1, choice.key, choice.label);
            }
            self.status_note = note;
            return;
        }

        self.execute_human_action(Action::Move {
            from,
            to,
            promotion: None,
        });
    }

    pub(crate) fn execute_human_action(&mut self, action: Action) {
        match self.session.apply_action(action) {
            Ok(rec) => {
                self.selected = None;
                self.drop_piece = None;
                self.legal_targets.clear();
                self.next_agent_at = Instant::now();
                let mut note = InlineText::<96>::new();
                let _ = write!(
                    note,
                    "{} played {}",
                    self.session.game().side_label(rec.side),
                    rec.notation.as_str()
                );
                self.status_note = note;
            }
            Err(_) => {
                self.set_note("Action rejected as illegal");
            }
        }
    }

    fn handle_promotion_key(&mut self, from: Coord, to: Coord, key: KeyEvent) {
        if matches!(key, KeyEvent::Unselect | KeyEvent::Escape) {
            self.modal = ActiveModal::None;
            self.set_note("Promotion cancelled");
            return;
        }
        let choices = self.session.game().promotion_choices(from, to);
        if let Some(choice) = pick_promotion(choices, key) {
            self.modal = ActiveModal::None;
            self.execute_human_action(Action::Move {
                from,
                to,
                promotion: Some(choice.kind_id),
            });
        }
    }

    fn handle_mode_key(&mut self, key: KeyEvent) {
        let chosen = match key {
            KeyEvent::Digit(1) => Some(GameMode::HvH),
            KeyEvent::Digit(2) => Some(GameMode::EvH {
                human_side: Side::First,
            }),
            KeyEvent::Digit(3) => Some(GameMode::EvH {
                human_side: Side::Second,
            }),
            KeyEvent::Digit(4) => Some(GameMode::EvE),
            KeyEvent::Unselect | KeyEvent::Escape | KeyEvent::ModeMenu => {
                self.modal = ActiveModal::None;
                return;
            }
            _ => None,
        };
        if let Some(mode) = chosen {
            self.modal = ActiveModal::None;
            self.reset_match(mode, true);
            let mode_lbl = mode.label_for(
                self.session.game().side_label(Side::First),
                self.session.game().side_label(Side::Second),
            );
            let mut note = InlineText::<96>::new();
            let _ = write!(note, "Switched to {}", mode_lbl.as_str());
            self.status_note = note;
        }
    }
}

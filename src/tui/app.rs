//! Polymorphic interactive TUI state definition, constructors, accessors, and match reset.

use std::time::Instant;

use crate::core::{
    ActionList, Coord, GameDescriptor, GameMode, InlineText, MatchSession, PieceView, SearchStats,
    Side, TopologyKind, MAX_GAME_ACTIONS,
};

use super::controller_nav::default_cursor;
use super::instructions_render::{MIN_INSTR_H, MIN_INSTR_W};
use super::menu_render::{MIN_MENU_H, MIN_MENU_W};
use super::panel::PanelState;
use super::render::{compute_layout_for, GlyphMode};
use super::screen_state::{
    ActiveScreen, DropList, InstructionsReturn, MatchSpec, MenuState, StartConfig, StartScreen,
};
use super::surface::ScreenBuffer;
use super::worker::AgentWorker;

pub(crate) const MIN_EVE_DELAY_MS: u64 = 0;
pub(crate) const MAX_EVE_DELAY_MS: u64 = 2000;
pub(crate) const EVE_DELAY_STEP_MS: u64 = 100;

/// Polymorphic factory building concrete `MatchSession` objects for `TuiApp`.
pub trait SessionFactory {
    /// Builds a fresh `MatchSession` for `mode` (single-game default).
    fn create_session(&self, mode: GameMode) -> MatchSession;

    /// Returns the static catalog of games shown in the Main Menu and Instructions viewer.
    #[inline]
    fn catalog(&self) -> &'static [GameDescriptor] {
        &[]
    }

    /// Builds a fresh `MatchSession` matching `spec` (catalog game, board size, and mode).
    fn create_match(&self, spec: MatchSpec) -> MatchSession {
        let _ = (spec.game_index, spec.board_size);
        self.create_session(spec.mode)
    }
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
    DropSelect,
    ModeSelect,
    Help,
}

/// Interactive terminal application coordinator built purely over `core` traits.
pub struct TuiApp<F: SessionFactory> {
    pub(crate) factory: F,
    pub(crate) session: MatchSession,
    pub(crate) active_spec: MatchSpec,
    pub(crate) active_screen: ActiveScreen,
    pub(crate) has_active_match: bool,
    pub(crate) menu: MenuState,
    pub(crate) worker: AgentWorker,
    pub(crate) screen: ScreenBuffer,
    pub(crate) cursor: Coord,
    pub(crate) selected: Option<Coord>,
    pub(crate) drop_piece: Option<PieceView>,
    pub(crate) drop_return_cursor: Coord,
    pub(crate) drop_options: DropList,
    pub(crate) drop_cursor: usize,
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
    /// Constructs a new interactive TUI coordinator launching directly into the match.
    pub fn new(factory: F, config: TuiConfig, width: u16, height: u16) -> Self {
        Self::new_with_start(factory, config, StartConfig::default(), width, height)
    }

    /// Constructs a new interactive TUI coordinator with explicit initial screen and game selection.
    pub fn new_with_start(
        factory: F,
        config: TuiConfig,
        start: StartConfig,
        width: u16,
        height: u16,
    ) -> Self {
        let catalog = factory.catalog();
        let menu = MenuState::new(catalog, start.game_index, start.board_size, config.mode);
        let spec = MatchSpec {
            game_index: menu.game_index,
            board_size: menu.selected_board_size(catalog),
            mode: config.mode,
        };
        let session = factory.create_match(spec);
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
        let too_small = match start.screen {
            StartScreen::MainMenu => screen.width() < MIN_MENU_W || screen.height() < MIN_MENU_H,
            StartScreen::Instructions { .. } => {
                screen.width() < MIN_INSTR_W || screen.height() < MIN_INSTR_H
            }
            StartScreen::Match => layout.is_none(),
        };
        let panel_vis = layout.is_some_and(|l| l.has_panel());
        let (active_screen, has_active_match) = match start.screen {
            StartScreen::Match => (ActiveScreen::Match, true),
            StartScreen::MainMenu => (ActiveScreen::MainMenu, false),
            StartScreen::Instructions { tab } => {
                let max_tab = catalog.len().saturating_sub(1);
                (
                    ActiveScreen::Instructions {
                        tab: tab.min(max_tab),
                        scroll: 0,
                        return_to: InstructionsReturn::MainMenu,
                    },
                    false,
                )
            }
        };
        let mut app = Self {
            factory,
            session,
            active_spec: spec,
            active_screen,
            has_active_match,
            menu,
            worker,
            screen,
            cursor,
            selected: None,
            drop_piece: None,
            drop_return_cursor: cursor,
            drop_options: DropList::new(),
            drop_cursor: 0,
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

    /// Returns the currently displayed top-level screen.
    #[inline]
    pub const fn active_screen(&self) -> ActiveScreen {
        self.active_screen
    }

    /// Returns the Main Menu selection state.
    #[inline]
    pub const fn menu(&self) -> &MenuState {
        &self.menu
    }

    /// Returns true if a match is currently active and resumable from the Main Menu.
    #[inline]
    pub const fn has_active_match(&self) -> bool {
        self.has_active_match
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

    /// Returns the reserve piece currently being targeted for drop, if any.
    #[inline]
    pub const fn drop_piece(&self) -> Option<PieceView> {
        self.drop_piece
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

    pub(crate) fn sync_viewport_fit(&mut self) {
        let w = self.screen.width();
        let h = self.screen.height();
        self.viewport_too_small = match self.active_screen {
            ActiveScreen::MainMenu => w < MIN_MENU_W || h < MIN_MENU_H,
            ActiveScreen::Instructions { .. } => w < MIN_INSTR_W || h < MIN_INSTR_H,
            ActiveScreen::Match => {
                let geom = self.session.game().board().geometry();
                let is_inter = geom.topology == TopologyKind::Intersections;
                compute_layout_for(w, h, geom.rows, geom.cols, is_inter).is_none()
            }
        };
    }

    pub(crate) fn launch_match(&mut self, spec: MatchSpec, auto_flip: bool) {
        self.worker.cancel_session();
        self.active_spec = spec;
        self.session = self.factory.create_match(spec);
        self.has_active_match = true;
        self.active_screen = ActiveScreen::Match;
        self.modal = ActiveModal::None;
        self.selected = None;
        self.drop_piece = None;
        self.legal_targets.clear();
        self.last_stats = None;
        self.panel.reset_match_state();
        self.eve_paused = false;
        self.eve_step_pending = false;
        self.agent_halted = false;
        self.next_agent_at = Instant::now();
        if auto_flip {
            self.flipped = matches!(
                spec.mode,
                GameMode::EvH {
                    human_side: Side::Second
                }
            );
        }
        self.cursor = default_cursor(self.session.game(), self.flipped);
        self.sync_viewport_fit();
        self.set_note("");
    }

    pub(crate) fn reset_match(&mut self, mode: GameMode, auto_flip: bool) {
        let mut spec = self.active_spec;
        spec.mode = mode;
        self.launch_match(spec, auto_flip);
    }

    pub(crate) fn set_note(&mut self, text: &str) {
        self.status_note = InlineText::from_str_trunc(text);
    }
}

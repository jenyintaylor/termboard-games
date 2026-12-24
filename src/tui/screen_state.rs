//! Zero-allocation state machines for multi-screen routing, Main Menu, and reserve drop picker.

use crate::core::{ActionList, Game, GameDescriptor, GameMode, PieceView, Side, MAX_GAME_ACTIONS};

/// Maximum distinct droppable piece kinds displayed in the reserve drop picker.
pub const MAX_DROP_OPTIONS: usize = 12;

/// Initial screen displayed when constructing `TuiApp`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum StartScreen {
    /// Launch directly into the configured match.
    #[default]
    Match,
    /// Launch into the centered Main Menu.
    MainMenu,
    /// Launch directly into the tabbed Instructions viewer on `tab`.
    Instructions {
        /// Initial zero-based game tab index.
        tab: usize,
    },
}

/// Startup selection controlling initial screen, catalog game, and board dimension.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct StartConfig {
    /// Initial screen to show on startup.
    pub screen: StartScreen,
    /// Initial game catalog index (`0` = first registered game).
    pub game_index: usize,
    /// Initial board dimension (`0` = use selected game's default size).
    pub board_size: u8,
}

/// Specification passed to `SessionFactory::create_match` when starting a game.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct MatchSpec {
    /// Zero-based index into `SessionFactory::catalog()`.
    pub game_index: usize,
    /// Requested board dimension (`0` uses the game's default size).
    pub board_size: u8,
    /// Requested three-mode player configuration.
    pub mode: GameMode,
}

/// Screen to return to when closing the Instructions viewer.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum InstructionsReturn {
    /// Return to the Main Menu.
    MainMenu,
    /// Return to the active Match screen.
    Match,
}

/// Top-level active screen inside `TuiApp`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ActiveScreen {
    /// Centered multi-game Main Menu.
    MainMenu,
    /// Active interactive board match.
    Match,
    /// Scrollable per-game Instructions viewer.
    Instructions {
        /// Active zero-based game tab index.
        tab: usize,
        /// Current vertical scroll offset in wrapped rows.
        scroll: usize,
        /// Screen restored when closing Instructions.
        return_to: InstructionsReturn,
    },
}

/// Focusable row inside the Main Menu card.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum MenuRow {
    /// Horizontal Game selector (`Chess`, `Shogi`, `Go`).
    Game,
    /// Contextual horizontal Board Size selector (`9x9`, `13x13`, `19x19`).
    BoardSize,
    /// Horizontal Mode selector (`HvH`, `EvH Side 1`, `EvH Side 2`, `EvE`).
    Mode,
    /// Launch a fresh match with the chosen configuration.
    StartMatch,
    /// Return to the currently suspended match (shown only when a match is active).
    ResumeMatch,
    /// Open the per-game Instructions viewer on the highlighted game tab.
    Instructions,
    /// Exit the application cleanly.
    Quit,
}

/// Persistent zero-allocation navigation state for the Main Menu.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct MenuState {
    /// Currently highlighted menu row.
    pub focus: MenuRow,
    /// Currently selected game index in the catalog.
    pub game_index: usize,
    /// Selected index into the current game's `board_sizes` slice.
    pub size_index: usize,
    /// Selected mode slot (`0` = HvH, `1` = EvH First, `2` = EvH Second, `3` = EvE).
    pub mode_index: usize,
}

impl MenuState {
    /// Builds initial menu state synchronized with startup game, size, and mode.
    pub fn new(
        catalog: &[GameDescriptor],
        game_index: usize,
        board_size: u8,
        mode: GameMode,
    ) -> Self {
        let clamped_game = if catalog.is_empty() {
            0
        } else {
            game_index.min(catalog.len() - 1)
        };
        let size_index = resolve_size_index(catalog.get(clamped_game), board_size);
        Self {
            focus: MenuRow::Game,
            game_index: clamped_game,
            size_index,
            mode_index: mode_to_index(mode),
        }
    }

    /// Returns the currently selected `GameMode`.
    #[inline]
    pub const fn selected_mode(self) -> GameMode {
        match self.mode_index {
            0 => GameMode::HvH,
            1 => GameMode::EvH {
                human_side: Side::First,
            },
            2 => GameMode::EvH {
                human_side: Side::Second,
            },
            _ => GameMode::EvE,
        }
    }

    /// Returns the currently selected board size for the chosen game.
    pub fn selected_board_size(self, catalog: &[GameDescriptor]) -> u8 {
        let Some(desc) = catalog.get(self.game_index) else {
            return 0;
        };
        if let Some(&sz) = desc.board_sizes.get(self.size_index) {
            sz
        } else {
            desc.default_board_size
        }
    }

    /// Builds a `MatchSpec` representing the current menu selections.
    pub fn match_spec(self, catalog: &[GameDescriptor]) -> MatchSpec {
        MatchSpec {
            game_index: self.game_index,
            board_size: self.selected_board_size(catalog),
            mode: self.selected_mode(),
        }
    }

    /// Collects the currently visible menu rows in top-to-bottom order without allocating.
    pub fn visible_rows(
        self,
        catalog: &[GameDescriptor],
        has_active_match: bool,
        out: &mut [MenuRow; 7],
    ) -> usize {
        let has_sizes = catalog
            .get(self.game_index)
            .is_some_and(|d| !d.board_sizes.is_empty());
        let mut len = 0usize;
        if !catalog.is_empty() {
            out[len] = MenuRow::Game;
            len += 1;
        }
        if has_sizes {
            out[len] = MenuRow::BoardSize;
            len += 1;
        }
        out[len] = MenuRow::Mode;
        len += 1;
        out[len] = MenuRow::StartMatch;
        len += 1;
        if has_active_match {
            out[len] = MenuRow::ResumeMatch;
            len += 1;
        }
        if !catalog.is_empty() {
            out[len] = MenuRow::Instructions;
            len += 1;
        }
        out[len] = MenuRow::Quit;
        len += 1;
        len
    }

    /// Ensures `self.focus` always points to a currently visible row.
    pub fn clamp_focus(&mut self, catalog: &[GameDescriptor], has_active_match: bool) {
        let mut rows = [MenuRow::StartMatch; 7];
        let len = self.visible_rows(catalog, has_active_match, &mut rows);
        if !rows[..len].contains(&self.focus) && len > 0 {
            self.focus = rows[0];
        }
    }

    /// Moves menu focus up (`delta < 0`) or down (`delta > 0`) clamped to visible rows.
    pub fn move_focus(&mut self, delta: isize, catalog: &[GameDescriptor], has_active_match: bool) {
        let mut rows = [MenuRow::StartMatch; 7];
        let len = self.visible_rows(catalog, has_active_match, &mut rows);
        if len == 0 {
            return;
        }
        let pos = rows[..len]
            .iter()
            .position(|&r| r == self.focus)
            .unwrap_or(0);
        let next = if delta < 0 {
            pos.saturating_sub(delta.unsigned_abs())
        } else {
            pos.saturating_add(delta as usize).min(len - 1)
        };
        self.focus = rows[next];
    }

    /// Cycles the active inline option left (`delta < 0`) or right (`delta > 0`).
    pub fn cycle_option(
        &mut self,
        delta: isize,
        catalog: &[GameDescriptor],
        has_active_match: bool,
    ) {
        match self.focus {
            MenuRow::Game if !catalog.is_empty() => {
                let len = catalog.len();
                self.game_index = wrap_step(self.game_index, delta, len);
                self.size_index = resolve_size_index(catalog.get(self.game_index), 0);
                self.clamp_focus(catalog, has_active_match);
            }
            MenuRow::BoardSize => {
                if let Some(desc) = catalog.get(self.game_index) {
                    if !desc.board_sizes.is_empty() {
                        self.size_index = wrap_step(self.size_index, delta, desc.board_sizes.len());
                    }
                }
            }
            MenuRow::Mode => {
                self.mode_index = wrap_step(self.mode_index, delta, 4);
            }
            _ => {}
        }
    }
}

/// One selectable piece kind inside the Shogi hand drop picker modal.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct DropOption {
    /// Descriptor of the reserve piece to drop.
    pub piece: PieceView,
    /// Number of pieces of this kind currently held in hand.
    pub count: u8,
    /// Number of strictly legal board squares accepting this drop.
    pub legal_squares: u16,
}

/// Fixed-capacity stack list of droppable reserve options for the active player.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct DropList {
    items: [Option<DropOption>; MAX_DROP_OPTIONS],
    len: usize,
}

impl Default for DropList {
    fn default() -> Self {
        Self::new()
    }
}

impl DropList {
    /// Creates an empty stack-backed drop list.
    #[inline]
    pub const fn new() -> Self {
        Self {
            items: [None; MAX_DROP_OPTIONS],
            len: 0,
        }
    }

    /// Populates `self` with every active-side reserve slot having at least one legal drop square.
    pub fn populate(&mut self, game: &dyn Game) {
        self.len = 0;
        if !game.supports_drops() || game.status().is_terminal() {
            return;
        }
        let side = game.side_to_move();
        let mut scratch = ActionList::<MAX_GAME_ACTIONS>::new();
        for slot in game.board().reserve_slots(side) {
            if slot.count == 0 || self.len >= MAX_DROP_OPTIONS {
                continue;
            }
            game.legal_drops_for(slot.piece.kind_id, &mut scratch);
            if !scratch.is_empty() {
                self.items[self.len] = Some(DropOption {
                    piece: slot.piece,
                    count: slot.count,
                    legal_squares: scratch.len() as u16,
                });
                self.len += 1;
            }
        }
    }

    /// Returns the number of droppable piece kinds.
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns true when no reserve piece has a legal drop square.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the option at `index`, if present.
    #[inline]
    pub fn get(&self, index: usize) -> Option<DropOption> {
        if index < self.len {
            self.items[index]
        } else {
            None
        }
    }
}

#[inline]
const fn mode_to_index(mode: GameMode) -> usize {
    match mode {
        GameMode::HvH => 0,
        GameMode::EvH {
            human_side: Side::First,
        } => 1,
        GameMode::EvH {
            human_side: Side::Second,
        } => 2,
        GameMode::EvE => 3,
    }
}

fn resolve_size_index(desc: Option<&GameDescriptor>, requested: u8) -> usize {
    let Some(desc) = desc else {
        return 0;
    };
    let target = if requested > 0 {
        requested
    } else {
        desc.default_board_size
    };
    desc.board_sizes
        .iter()
        .position(|&s| s == target)
        .unwrap_or(0)
}

#[inline]
const fn wrap_step(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        0
    } else if delta < 0 {
        if cur == 0 {
            len - 1
        } else {
            cur - 1
        }
    } else {
        (cur + 1) % len
    }
}

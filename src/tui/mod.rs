//! Zero-allocation terminal user interface built strictly over `core` domain traits.

pub mod app;
mod app_runtime;
pub mod boards;
mod cell_pieces;
pub mod controller;
mod controller_nav;
mod controller_screens;
pub mod input;
pub mod instructions_render;
mod intersection_board;
mod layout;
pub mod menu_render;
mod modals;
pub mod panel;
mod panel_expanded;
mod panel_format;
mod panel_views;
pub mod render;
pub mod screen_state;
pub mod sprites;
pub mod surface;
pub mod terminal;
pub mod widgets;
pub mod worker;

pub use app::{SessionFactory, TuiApp, TuiConfig};
pub use input::{decode_bytes, KeyEvent};
pub use panel::{FocusTarget, PanelSection, PanelState};
pub use render::GlyphMode;
pub use screen_state::{
    ActiveScreen, DropList, DropOption, InstructionsReturn, MatchSpec, MenuRow, MenuState,
    StartConfig, StartScreen,
};
pub use surface::{Cell, Color, ScreenBuffer, Style, MAX_SURFACE_COLS, MAX_SURFACE_ROWS};
pub use terminal::{is_interactive_tty, terminal_size, PollRead, TerminalGuard};
pub use worker::AgentWorker;

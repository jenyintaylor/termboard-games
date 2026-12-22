//! Zero-allocation terminal user interface built strictly over `core` domain traits.

pub mod app;
pub mod boards;
pub mod controller;
pub mod input;
pub mod render;
pub mod sprites;
pub mod surface;
pub mod terminal;
pub mod widgets;
pub mod worker;

pub use app::{SessionFactory, TuiApp, TuiConfig};
pub use input::{decode_bytes, KeyEvent};
pub use render::GlyphMode;
pub use surface::{Cell, Color, ScreenBuffer, Style, MAX_SURFACE_COLS, MAX_SURFACE_ROWS};
pub use terminal::{is_interactive_tty, terminal_size, PollRead, TerminalGuard};
pub use worker::AgentWorker;

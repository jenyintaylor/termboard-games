//! Unit and state-machine tests for TUI input decoding, Vim controls, modes, and viewports.

use std::thread;
use std::time::{Duration, Instant};

use termchess::chess::ChessGame;
use termchess::core::{Coord, GameMode, HumanPlayer, MatchSession, Player, SearchLimits, Side};
use termchess::engine::ChessAgent;
use termchess::tui::render::compute_layout_for;
use termchess::tui::{
    decode_bytes, GlyphMode, KeyEvent, ScreenBuffer, SessionFactory, TuiApp, TuiConfig,
    MAX_SURFACE_COLS, MAX_SURFACE_ROWS,
};

struct ChessFactory {
    fen: Option<String>,
}

impl SessionFactory for ChessFactory {
    fn create_session(&self, mode: GameMode) -> MatchSession {
        let game = match &self.fen {
            Some(f) => ChessGame::from_fen(f).expect("valid FEN"),
            None => ChessGame::new(),
        };
        let limits = SearchLimits {
            max_depth: 3,
            max_time_ms: 80,
            max_nodes: 4_000,
        };
        let (p1, p2): (Box<dyn Player>, Box<dyn Player>) = match mode {
            GameMode::HvH => (
                Box::new(HumanPlayer::new("White", Side::First)),
                Box::new(HumanPlayer::new("Black", Side::Second)),
            ),
            GameMode::EvH {
                human_side: Side::First,
            } => (
                Box::new(HumanPlayer::new("You", Side::First)),
                Box::new(ChessAgent::new("Engine", Side::Second, limits, 1)),
            ),
            GameMode::EvH {
                human_side: Side::Second,
            } => (
                Box::new(ChessAgent::new("Engine", Side::First, limits, 1)),
                Box::new(HumanPlayer::new("You", Side::Second)),
            ),
            GameMode::EvE => (
                Box::new(ChessAgent::new("Engine-W", Side::First, limits, 1)),
                Box::new(ChessAgent::new("Engine-B", Side::Second, limits, 1)),
            ),
        };
        MatchSession::new(Box::new(game), p1, p2, mode)
    }
}

#[test]
fn decode_bytes_maps_vim_arrows_focus_space_unselect_and_modifiers() {
    let input = b"hjklHJKL u\x1b[A\x1b[B\x1b[C\x1b[Dmpn[]fr?q\x03\x1b";
    let mut out = [KeyEvent::Escape; 32];
    let n = decode_bytes(input, &mut out);
    assert_eq!(
        &out[..n],
        &[
            KeyEvent::Left,
            KeyEvent::Down,
            KeyEvent::Up,
            KeyEvent::Right,
            KeyEvent::FocusLeft,
            KeyEvent::FocusDown,
            KeyEvent::FocusUp,
            KeyEvent::FocusRight,
            KeyEvent::SelectConfirm,
            KeyEvent::Unselect,
            KeyEvent::Up,
            KeyEvent::Down,
            KeyEvent::Right,
            KeyEvent::Left,
            KeyEvent::ModeMenu,
            KeyEvent::TogglePause,
            KeyEvent::StepAgent,
            KeyEvent::Slower,
            KeyEvent::Faster,
            KeyEvent::FlipBoard,
            KeyEvent::Restart,
            KeyEvent::ToggleHelp,
            KeyEvent::Quit,
            KeyEvent::CtrlC,
            KeyEvent::Escape,
        ]
    );
}

#[test]
fn vim_hjkl_space_select_u_unselect_and_space_confirm_flow() {
    let mut app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );

    assert_eq!(app.cursor(), Coord::new(6, 4));
    assert_eq!(app.selected(), None);

    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.selected(), Some(Coord::new(6, 4)));
    assert_eq!(app.cursor(), Coord::new(5, 4));

    app.handle_key(KeyEvent::Unselect);
    assert_eq!(app.selected(), None);
    assert_eq!(app.cursor(), Coord::new(6, 4));

    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.cursor(), Coord::new(5, 4));
    app.handle_key(KeyEvent::Up);
    assert_eq!(app.cursor(), Coord::new(4, 4));
    app.handle_key(KeyEvent::Up);
    assert_eq!(app.cursor(), Coord::new(4, 4));
    app.handle_key(KeyEvent::Left);
    assert_eq!(app.cursor(), Coord::new(4, 4));
    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.session().game().ply_count(), 1);
    assert_eq!(app.selected(), None);
    assert_eq!(app.session().game().history()[0].notation.as_str(), "e4");
}

#[test]
fn promotion_picker_supports_keyboard_underpromotion_and_cancel() {
    let mut app = TuiApp::new(
        ChessFactory {
            fen: Some("4k3/P7/8/8/8/8/8/4K3 w - - 0 1".to_string()),
        },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );

    while app.cursor().col > 0 {
        app.handle_key(KeyEvent::Left);
    }
    while app.cursor().row > 1 {
        app.handle_key(KeyEvent::Up);
    }
    assert_eq!(app.cursor(), Coord::new(1, 0));

    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.cursor(), Coord::new(0, 0));
    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.session().game().ply_count(), 0);

    app.handle_key(KeyEvent::Unselect);
    assert_eq!(app.cursor(), Coord::new(0, 0));
    app.handle_key(KeyEvent::Unselect);
    assert_eq!(app.selected(), None);
    assert_eq!(app.cursor(), Coord::new(1, 0));
    app.handle_key(KeyEvent::SelectConfirm);
    app.handle_key(KeyEvent::SelectConfirm);
    app.handle_key(KeyEvent::Digit(4));
    assert_eq!(app.session().game().ply_count(), 1);
    assert_eq!(app.session().game().history()[0].notation.as_str(), "a8=N");
}

#[test]
fn mode_switching_and_async_agent_execution_work_across_all_three_modes() {
    let mut app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );

    app.handle_key(KeyEvent::ModeMenu);
    app.handle_key(KeyEvent::Digit(4));
    assert_eq!(app.session().mode(), GameMode::EvE);

    let deadline = Instant::now() + Duration::from_secs(3);
    while app.session().game().ply_count() < 2 && Instant::now() < deadline {
        app.tick_agent();
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        app.session().game().ply_count() >= 2,
        "expected EvE to advance at least 2 plies"
    );

    app.handle_key(KeyEvent::TogglePause);
    assert!(app.is_eve_paused());

    app.handle_key(KeyEvent::ModeMenu);
    app.handle_key(KeyEvent::Digit(2));
    assert_eq!(
        app.session().mode(),
        GameMode::EvH {
            human_side: Side::First
        }
    );
    assert_eq!(app.session().game().ply_count(), 0);
}

#[test]
fn renderer_handles_large_medium_tiny_and_too_small_viewports_cleanly() {
    let mut app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 0,
        },
        110,
        34,
    );

    for &(w, h) in &[
        (160, 50),
        (130, 42),
        (100, 32),
        (80, 24),
        (30, 21),
        (44, 14),
        (24, 12),
        (20, 8),
    ] {
        let out = app.render_snapshot(w, h);
        let text = String::from_utf8_lossy(out);
        assert!(!text.is_empty());
        if w < 30 || h < 21 {
            assert!(text.contains("Too small"), "expected Too small at {w}x{h}");
            assert!(text.contains("Min 30x21"), "expected Min 30x21 at {w}x{h}");
        } else {
            assert!(text.contains("termchess"), "expected header at {w}x{h}");
        }
    }

    let xxl = compute_layout_for(160, 50, 8, 8, false).expect("160x50 fits");
    let xl = compute_layout_for(130, 42, 8, 8, false).expect("130x42 fits");
    let lg = compute_layout_for(100, 32, 8, 8, false).expect("100x32 fits");
    let md = compute_layout_for(80, 24, 8, 8, false).expect("80x24 fits");
    let min = compute_layout_for(30, 21, 8, 8, false).expect("30x21 fits");
    assert!(compute_layout_for(29, 21, 8, 8, false).is_none());
    assert!(compute_layout_for(30, 20, 8, 8, false).is_none());
    assert!(compute_layout_for(44, 14, 8, 8, false).is_none());
    assert!(compute_layout_for(24, 12, 8, 8, false).is_none());
    assert!(xxl.grid_lines && xxl.cell_h == 4 && xxl.cell_w == 10 && xxl.has_panel());
    assert!(xl.grid_lines && xl.cell_h == 3 && xl.cell_w == 8 && xl.has_panel());
    assert!(lg.grid_lines && lg.cell_h == 2 && lg.cell_w == 5 && lg.has_panel());
    assert!(md.grid_lines && md.cell_h == 1 && md.cell_w == 5 && !md.has_panel());
    assert!(min.grid_lines && min.cell_h == 1 && min.cell_w == 2 && !min.has_panel());
    assert!(xxl.board_w > xl.board_w && xl.board_w > lg.board_w && lg.board_w > min.board_w);
    assert!(md.board_w > min.board_w);
}

#[test]
fn decode_bytes_skips_unknown_csi_and_ss3_without_swallowing_next_keys() {
    let input = b"\x1b[Hq\x1b[Fj\x1b[Zk\x1bOPh\x1b[1;5Al\x1b[200~u";
    let mut out = [KeyEvent::Escape; 16];
    let n = decode_bytes(input, &mut out);
    assert_eq!(
        &out[..n],
        &[
            KeyEvent::Quit,
            KeyEvent::Down,
            KeyEvent::Up,
            KeyEvent::Left,
            KeyEvent::Right,
            KeyEvent::Unselect,
        ]
    );
}

#[test]
fn quit_works_on_too_small_viewport_even_when_modal_is_open() {
    let mut app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    app.handle_key(KeyEvent::ModeMenu);
    let _ = app.render_snapshot(20, 6);
    assert!(
        !app.handle_key(KeyEvent::Quit),
        "q must exit immediately when viewport is too small even with ModeSelect open"
    );
}

#[test]
fn quit_exits_from_mode_and_help_modals_while_q_promotes_to_queen() {
    let mut mode_app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    assert!(mode_app.handle_key(KeyEvent::ModeMenu));
    assert!(
        !mode_app.handle_key(KeyEvent::Quit),
        "q must exit cleanly from ModeSelect modal"
    );

    let mut help_app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    assert!(help_app.handle_key(KeyEvent::ToggleHelp));
    assert!(
        !help_app.handle_key(KeyEvent::Quit),
        "q must exit cleanly from Help modal"
    );

    let mut promo_app = TuiApp::new(
        ChessFactory {
            fen: Some("4k3/P7/8/8/8/8/8/4K3 w - - 0 1".to_string()),
        },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    while promo_app.cursor().col > 0 {
        assert!(promo_app.handle_key(KeyEvent::Left));
    }
    while promo_app.cursor().row > 1 {
        assert!(promo_app.handle_key(KeyEvent::Up));
    }
    assert!(promo_app.handle_key(KeyEvent::SelectConfirm));
    assert!(promo_app.handle_key(KeyEvent::SelectConfirm));
    assert!(
        promo_app.handle_key(KeyEvent::Quit),
        "q must remain bound to Queen promotion inside Promotion modal"
    );
    assert_eq!(promo_app.session().game().ply_count(), 1);
    assert_eq!(
        promo_app.session().game().history()[0].notation.as_str(),
        "a8=Q+"
    );
}

#[test]
fn screen_buffer_clamps_extreme_dimensions_without_oom() {
    let mut buf = ScreenBuffer::new(u16::MAX, u16::MAX);
    assert_eq!(buf.width(), MAX_SURFACE_COLS);
    assert_eq!(buf.height(), MAX_SURFACE_ROWS);

    buf.resize(0, 0);
    assert_eq!(buf.width(), 1);
    assert_eq!(buf.height(), 1);
}

#[test]
fn rapid_eve_restart_and_pause_churn_preserves_players_without_panic() {
    let mut app = TuiApp::new(
        ChessFactory { fen: None },
        TuiConfig {
            mode: GameMode::EvE,
            glyphs: GlyphMode::Ascii,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );

    for i in 0..8 {
        app.tick_agent();
        if i % 2 == 0 {
            app.handle_key(KeyEvent::TogglePause);
            app.tick_agent();
            app.handle_key(KeyEvent::TogglePause);
        } else {
            app.handle_key(KeyEvent::Restart);
        }
        thread::sleep(Duration::from_millis(5));
    }

    app.handle_key(KeyEvent::TogglePause);
    let deadline = Instant::now() + Duration::from_secs(2);
    while app.session().active_player().is_none() && Instant::now() < deadline {
        app.tick_agent();
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        app.session().active_player().is_some(),
        "active player must return cleanly to MatchSession after pause/restart churn"
    );
}

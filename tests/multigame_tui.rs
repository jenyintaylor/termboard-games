//! Multi-game TUI integration tests: Main Menu, Instructions viewer, and fail-closed CLI flags.

use termchess::cli::parse_args;
use termchess::core::{GameMode, SearchLimits, Side};
use termchess::factory::{GameKind, MultiGameFactory};
use termchess::tui::instructions_render::{instructions_scroll_bounds, next_wrapped_slice};
use termchess::tui::menu_render::{MIN_MENU_H, MIN_MENU_W};
use termchess::tui::{
    ActiveScreen, GlyphMode, InstructionsReturn, KeyEvent, MenuRow, StartConfig, StartScreen,
    TuiApp, TuiConfig,
};

fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn snap_text(app: &mut TuiApp<MultiGameFactory>, w: u16, h: u16) -> String {
    let bytes = app.render_snapshot(w, h).to_vec();
    let utf8 = String::from_utf8(bytes).expect("valid UTF-8 snapshot");
    strip_ansi(&utf8)
}

fn new_multi_app(start: StartConfig, mode: GameMode, w: u16, h: u16) -> TuiApp<MultiGameFactory> {
    let limits = SearchLimits {
        max_depth: 2,
        max_time_ms: 80,
        max_nodes: 2_000,
    };
    let factory = MultiGameFactory::new(limits, 1);
    TuiApp::new_with_start(
        factory,
        TuiConfig {
            mode,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 100,
        },
        start,
        w,
        h,
    )
}

#[test]
fn main_menu_navigates_games_contextual_sizes_launches_and_resumes() {
    let mut app = new_multi_app(
        StartConfig {
            screen: StartScreen::MainMenu,
            game_index: 0,
            board_size: 0,
        },
        GameMode::HvH,
        100,
        32,
    );
    assert_eq!(app.active_screen(), ActiveScreen::MainMenu);
    assert!(!app.has_active_match());

    let menu_chess = snap_text(&mut app, 100, 32);
    assert!(menu_chess.contains("TERMCHESS"));
    assert!(menu_chess.contains("Chess"));
    assert!(menu_chess.contains("Shogi"));
    assert!(menu_chess.contains("Go"));
    assert!(!menu_chess.contains("13x13"));
    assert!(!menu_chess.contains("Resume Match"));

    assert!(app.handle_key(KeyEvent::Right));
    assert_eq!(app.menu().game_index, 1);
    assert!(app.handle_key(KeyEvent::Right));
    assert_eq!(app.menu().game_index, 2);

    let menu_go = snap_text(&mut app, 100, 32);
    assert!(menu_go.contains("9x9"));
    assert!(menu_go.contains("13x13"));
    assert!(menu_go.contains("19x19"));

    assert!(app.handle_key(KeyEvent::Down));
    assert_eq!(app.menu().focus, MenuRow::BoardSize);
    assert!(app.handle_key(KeyEvent::Right));
    assert!(app.handle_key(KeyEvent::Down));
    assert_eq!(app.menu().focus, MenuRow::Mode);
    assert!(app.handle_key(KeyEvent::Down));
    assert_eq!(app.menu().focus, MenuRow::StartMatch);
    assert!(app.handle_key(KeyEvent::SelectConfirm));

    assert_eq!(app.active_screen(), ActiveScreen::Match);
    assert!(app.has_active_match());
    assert_eq!(app.session().game().title(), "Go");
    assert_eq!(app.session().game().board().geometry().rows, 13);

    assert!(app.handle_key(KeyEvent::SelectConfirm));
    assert_eq!(app.session().game().ply_count(), 1);

    assert!(app.handle_key(KeyEvent::MainMenu));
    assert_eq!(app.active_screen(), ActiveScreen::MainMenu);
    let resumed_menu = snap_text(&mut app, 100, 32);
    assert!(resumed_menu.contains("Resume Match (Go"));

    assert!(app.handle_key(KeyEvent::Escape));
    assert_eq!(app.active_screen(), ActiveScreen::Match);
    assert_eq!(app.session().game().ply_count(), 1);

    assert!(app.handle_key(KeyEvent::MainMenu));
    assert!(app.handle_key(KeyEvent::Up));
    assert!(app.handle_key(KeyEvent::Up));
    assert!(app.handle_key(KeyEvent::Up));
    assert_eq!(app.menu().focus, MenuRow::Game);
    assert!(app.handle_key(KeyEvent::Left));
    assert_eq!(app.menu().game_index, 1);
    assert!(app.handle_key(KeyEvent::Down));
    assert_eq!(app.menu().focus, MenuRow::Mode);
    assert!(app.handle_key(KeyEvent::Down));
    assert_eq!(app.menu().focus, MenuRow::StartMatch);
    assert!(app.handle_key(KeyEvent::Enter));
    assert_eq!(app.session().game().title(), "Shogi");
    assert_eq!(app.session().game().board().geometry().rows, 9);

    assert!(app.handle_key(KeyEvent::MainMenu));
    let small_menu = snap_text(&mut app, MIN_MENU_W - 1, MIN_MENU_H);
    assert!(small_menu.contains("Too small"));
    assert!(!app.handle_key(KeyEvent::Quit));
}

#[test]
fn instructions_viewer_switches_tabs_scrolls_and_preserves_return_target() {
    let mut app = new_multi_app(
        StartConfig {
            screen: StartScreen::MainMenu,
            game_index: 0,
            board_size: 0,
        },
        GameMode::HvH,
        80,
        20,
    );
    assert!(app.handle_key(KeyEvent::Instructions));
    assert_eq!(
        app.active_screen(),
        ActiveScreen::Instructions {
            tab: 0,
            scroll: 0,
            return_to: InstructionsReturn::MainMenu,
        }
    );

    let chess_page = snap_text(&mut app, 80, 20);
    assert!(chess_page.contains("Chess"));
    assert!(chess_page.contains("OBJECTIVE"));
    assert!(chess_page.contains("Checkmate"));

    let (total, visible) =
        instructions_scroll_bounds(termchess::chess::CHESS_DESCRIPTOR.instructions, 80, 20);
    assert!(total > visible);
    for _ in 0..total + 5 {
        assert!(app.handle_key(KeyEvent::Down));
    }
    if let ActiveScreen::Instructions { scroll, .. } = app.active_screen() {
        assert_eq!(scroll, total.saturating_sub(visible));
    } else {
        panic!("expected Instructions screen");
    }

    assert!(app.handle_key(KeyEvent::Digit(2)));
    assert_eq!(
        app.active_screen(),
        ActiveScreen::Instructions {
            tab: 1,
            scroll: 0,
            return_to: InstructionsReturn::MainMenu,
        }
    );
    let shogi_top = snap_text(&mut app, 80, 24);
    assert!(shogi_top.contains("Shogi"));
    assert!(shogi_top.contains("Sennichite"));

    for _ in 0..30 {
        assert!(app.handle_key(KeyEvent::Down));
    }
    let shogi_bottom = snap_text(&mut app, 80, 24);
    assert!(shogi_bottom.contains("Nifu"));
    assert!(shogi_bottom.contains("Uchifuzume"));

    assert!(app.handle_key(KeyEvent::Right));
    assert_eq!(
        app.active_screen(),
        ActiveScreen::Instructions {
            tab: 2,
            scroll: 0,
            return_to: InstructionsReturn::MainMenu,
        }
    );
    let go_top = snap_text(&mut app, 80, 28);
    assert!(go_top.contains("Go"));
    assert!(go_top.contains("6.5 komi"));
    assert!(go_top.contains("LIBERTIES"));
    for _ in 0..20 {
        assert!(app.handle_key(KeyEvent::Down));
    }
    let go_bottom = snap_text(&mut app, 80, 28);
    assert!(go_bottom.contains("Superko"));
    assert!(go_bottom.contains("Tromp-Taylor"));

    assert!(app.handle_key(KeyEvent::Escape));
    assert_eq!(app.active_screen(), ActiveScreen::MainMenu);

    assert!(app.handle_key(KeyEvent::Down));
    assert!(app.handle_key(KeyEvent::Down));
    assert!(app.handle_key(KeyEvent::Enter));
    assert_eq!(app.active_screen(), ActiveScreen::Match);
    assert!(app.handle_key(KeyEvent::Instructions));
    assert_eq!(
        app.active_screen(),
        ActiveScreen::Instructions {
            tab: 0,
            scroll: 0,
            return_to: InstructionsReturn::Match,
        }
    );
    assert!(app.handle_key(KeyEvent::Instructions));
    assert_eq!(app.active_screen(), ActiveScreen::Match);

    let (line, rest) = next_wrapped_slice("one two three four", 10);
    assert_eq!(line, "one two");
    assert_eq!(rest, "three four");
}

#[test]
fn cli_flag_parsing_is_fail_closed_and_preserves_bare_vs_direct_launch() {
    let bare = parse_args(Vec::<String>::new()).expect("bare invocation valid");
    assert_eq!(bare.start_config().screen, StartScreen::MainMenu);

    let direct_mode = parse_args(["--mode", "hvh"].into_iter().map(String::from)).unwrap();
    assert_eq!(direct_mode.start_config().screen, StartScreen::Match);
    assert_eq!(direct_mode.game, GameKind::Chess);

    let explicit_menu = parse_args(["--menu", "--once"].into_iter().map(String::from)).unwrap();
    assert_eq!(explicit_menu.start_config().screen, StartScreen::MainMenu);

    let shogi_instr = parse_args(
        ["--instructions", "--game", "shogi", "--once"]
            .into_iter()
            .map(String::from),
    )
    .unwrap();
    assert_eq!(
        shogi_instr.start_config().screen,
        StartScreen::Instructions { tab: 1 }
    );

    let go13 = parse_args(
        ["--game", "go", "--board-size", "13", "--side", "black"]
            .into_iter()
            .map(String::from),
    )
    .unwrap();
    assert_eq!(go13.game, GameKind::Go);
    assert_eq!(go13.board_size, Some(13));
    assert_eq!(
        go13.mode,
        GameMode::EvH {
            human_side: Side::First
        }
    );

    for bad in [
        &["--game", "checkers"][..],
        &["--game", "go", "--board-size", "11"][..],
        &["--game", "chess", "--board-size", "9"][..],
        &["--game", "shogi", "--board-size", "9"][..],
        &["--board-size", "13"][..],
        &["--game", "go", "--fen", "invalid"][..],
        &["--game", "go", "--moves", ""][..],
        &["--game", "go", "--moves", "Z99"][..],
        &["--game", "go", "--moves", "C3,C3"][..],
        &["--game", "shogi", "--moves", "invalid"][..],
        &["--menu", "--instructions"][..],
    ] {
        assert!(
            parse_args(bad.iter().copied().map(String::from)).is_err(),
            "expected fail-closed CLI rejection for {:?}",
            bad
        );
    }

    let go_mv = parse_args(
        ["--game", "go", "--board-size", "9", "--moves", "C3,G7,E5"]
            .into_iter()
            .map(String::from),
    )
    .unwrap();
    assert_eq!(go_mv.moves, vec!["C3", "G7", "E5"]);
    assert_eq!(go_mv.start_config().screen, StartScreen::Match);
}

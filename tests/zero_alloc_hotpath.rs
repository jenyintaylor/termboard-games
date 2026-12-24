//! Counting global allocator verification proving zero heap allocations in hot paths.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use termchess::chess::{
    format_san, generate_legal_captures, generate_legal_moves, parse_fen, perft, ChessGame,
    START_FEN,
};
use termchess::core::{
    Action, ActionList, Board, Coord, Game, GameMode, GameStatus, HumanPlayer, MatchSession,
    Player, SearchLimits, Side, MAX_GAME_ACTIONS,
};
use termchess::engine::SearchEngine;
use termchess::factory::{GameKind, MultiGameFactory};
use termchess::go::{
    generate_legal_actions, score_board, GoAgent, GoBoard, GoGame, GoSize, DEFAULT_KOMI_HALVES,
    MAX_BOARD_CELLS,
};
use termchess::shogi::{
    format_shogi_action, generate_legal_actions as generate_shogi_actions, in_check,
    is_square_attacked, ShogiAgent, ShogiBoard, ShogiGame,
};
use termchess::tui::{
    Color, GlyphMode, KeyEvent, ScreenBuffer, SessionFactory, StartConfig, StartScreen, Style,
    TuiApp, TuiConfig,
};

struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

struct TestFactory;

impl SessionFactory for TestFactory {
    fn create_session(&self, mode: GameMode) -> MatchSession {
        MatchSession::new(
            Box::new(ChessGame::new()),
            Box::new(HumanPlayer::new("White", Side::First)),
            Box::new(HumanPlayer::new("Black", Side::Second)),
            mode,
        )
    }
}

#[test]
fn chess_engine_and_tui_steady_state_perform_zero_heap_allocations() {
    let mut board = parse_fen(START_FEN).expect("valid start FEN");
    let mut moves = ActionList::<256>::new();
    let mut captures = ActionList::<256>::new();
    let mut engine = SearchEngine::new(2);
    let cancel = AtomicBool::new(false);
    let limits = SearchLimits {
        max_depth: 4,
        max_time_ms: 500,
        max_nodes: 25_000,
    };

    let mut app = TuiApp::new(
        TestFactory,
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    let initial = app.render_diff_frame(100, 32).len();
    assert!(initial > 0);

    let before = ALLOC_COUNT.load(Ordering::SeqCst);
    generate_legal_moves(&mut board, &mut moves);
    generate_legal_captures(&mut board, &mut captures);
    let nodes = perft(&mut board, 3);
    let first = moves.get(0).expect("move present");
    let san = format_san(&board, first, &moves, GameStatus::InProgress);
    let decision = engine
        .search(&board, &[board.zobrist_hash()], limits, &cancel)
        .expect("engine decision");

    assert!(app.handle_key(KeyEvent::SelectConfirm));
    let after_select = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::Up));
    let after_move_cursor = app.render_diff_frame(100, 32).len();
    let steady_unchanged = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::FocusRight));
    assert!(app.handle_key(KeyEvent::FocusUp));
    assert!(app.handle_key(KeyEvent::FocusUp));
    assert!(app.handle_key(KeyEvent::FocusUp));
    let after_focus = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::SelectConfirm));
    let after_expand_stats = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::FocusDown));
    let after_expand_captured = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::FocusDown));
    let after_expand_event = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::FocusDown));
    let after_expand_history = app.render_diff_frame(100, 32).len();
    assert!(app.handle_key(KeyEvent::Unselect));
    assert!(app.handle_key(KeyEvent::FocusLeft));
    let after_collapse = app.render_diff_frame(100, 32).len();
    let after = ALLOC_COUNT.load(Ordering::SeqCst);

    assert_eq!(nodes, 8_902);
    assert!(!san.is_empty());
    assert!(decision.stats.nodes > 0);
    assert!(after_select > 0);
    assert!(after_move_cursor > 0);
    assert_eq!(steady_unchanged, 0);
    assert!(after_focus > 0);
    assert!(after_expand_stats > 0);
    assert!(after_expand_captured > 0);
    assert!(after_expand_event > 0);
    assert!(after_expand_history > 0);
    assert!(after_collapse > 0);
    assert_eq!(
        after - before,
        0,
        "expected zero heap allocations in movegen/perft/san/search/tui/panel steady-state hot paths"
    );

    let mut screen = ScreenBuffer::new(40, 14);
    let _ = screen.diff_into_output();
    screen.resize(110, 34);
    let _ = screen.diff_into_output();

    let resize_before = ALLOC_COUNT.load(Ordering::SeqCst);
    for frame in 0..4u16 {
        for r in 0..screen.height() {
            for c in 0..screen.width() {
                let even = ((r + c + frame) & 1) == 0;
                let style = if even {
                    Style::plain()
                        .with_fg(Color::Indexed(226))
                        .with_bg(Color::Indexed(21))
                        .bold()
                } else {
                    Style::plain()
                        .with_fg(Color::Indexed(231))
                        .with_bg(Color::Indexed(90))
                        .dim()
                };
                screen.put(c, r, if even { 'X' } else { 'O' }, style);
            }
        }
        let emitted = screen.diff_into_output();
        assert!(!emitted.is_empty());
    }
    let resize_after = ALLOC_COUNT.load(Ordering::SeqCst);
    assert_eq!(
        resize_after - resize_before,
        0,
        "expected zero heap allocations on worst-case full-screen style-transition repaints after resize"
    );

    assert_go_hotpaths_perform_zero_heap_allocations();
    assert_shogi_hotpaths_perform_zero_heap_allocations();
    assert_multigame_tui_hotpaths_perform_zero_heap_allocations();
}

fn assert_go_hotpaths_perform_zero_heap_allocations() {
    let mut game = GoGame::with_size(GoSize::Nine);
    for (r, c) in [(2, 2), (6, 6), (2, 6), (6, 2), (4, 4), (4, 5)] {
        game.apply_action(Action::Place {
            at: Coord::new(r, c),
        })
        .expect("opening move legal");
    }

    let mut go_moves = ActionList::<MAX_GAME_ACTIONS>::new();
    let mut cap_buf = [0u16; MAX_BOARD_CELLS];
    let mut scratch_board: GoBoard = *game.board_ref();
    let mut go_agent = GoAgent::new(
        "ZeroAllocGo",
        Side::First,
        SearchLimits {
            max_depth: 2,
            max_time_ms: 250,
            max_nodes: 2_000,
        },
        1,
    );
    let cancel = AtomicBool::new(false);

    let go_before = ALLOC_COUNT.load(Ordering::SeqCst);
    game.legal_actions_into(&mut go_moves);
    generate_legal_actions(game.board_ref(), game.position_hashes(), &mut go_moves);
    let undo = scratch_board
        .play_place(Coord::new(3, 5), &mut cap_buf)
        .expect("scratch placement legal");
    let score = score_board(&scratch_board, DEFAULT_KOMI_HALVES);
    scratch_board.unmake_move(undo, &cap_buf);
    let decision = go_agent
        .choose_action(&game, &cancel)
        .expect("GoAgent decision");
    let go_after = ALLOC_COUNT.load(Ordering::SeqCst);

    assert!(go_moves.len() > 10);
    assert_eq!(score.komi_halves, DEFAULT_KOMI_HALVES);
    assert!(decision.stats.nodes > 0);
    assert_eq!(
        go_after - go_before,
        0,
        "expected zero heap allocations in Go legal movegen, placement/capture, scoring, and GoAgent search"
    );
}

fn assert_shogi_hotpaths_perform_zero_heap_allocations() {
    let sfen = "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15";
    let game = ShogiGame::from_sfen(sfen).expect("valid shogi SFEN");
    let mut shogi_moves = ActionList::<MAX_GAME_ACTIONS>::new();
    let mut scratch: ShogiBoard = *game.board_ref();
    let mut shogi_agent = ShogiAgent::new(
        "ZeroAllocShogi",
        Side::First,
        SearchLimits {
            max_depth: 3,
            max_time_ms: 250,
            max_nodes: 3_000,
        },
        2,
    );
    let cancel = AtomicBool::new(false);

    let shogi_before = ALLOC_COUNT.load(Ordering::SeqCst);
    game.legal_actions_into(&mut shogi_moves);
    generate_shogi_actions(&mut scratch, &mut shogi_moves);
    let checked = in_check(&scratch, Side::First);
    let attacked = is_square_attacked(&scratch, Coord::new(4, 4), Side::Second);
    let first = shogi_moves.get(0).expect("shogi move present");
    let notation = format_shogi_action(&scratch, first, &shogi_moves);
    let undo = scratch.make_move(first).expect("shogi make_move");
    scratch.unmake_move(undo);
    let decision = shogi_agent
        .choose_action(&game, &cancel)
        .expect("ShogiAgent decision");
    let shogi_after = ALLOC_COUNT.load(Ordering::SeqCst);

    assert!(!checked);
    let _ = attacked;
    assert!(shogi_moves.len() > 80);
    assert!(!notation.is_empty());
    assert!(decision.stats.nodes > 0);
    assert_eq!(
        shogi_after - shogi_before,
        0,
        "expected zero heap allocations in Shogi legal movegen/dropgen, make/unmake, attack/check, notation, and ShogiAgent search"
    );
}

fn assert_multigame_tui_hotpaths_perform_zero_heap_allocations() {
    let base_cfg = TuiConfig {
        mode: GameMode::HvH,
        glyphs: GlyphMode::Nerd,
        flipped: false,
        eve_delay_ms: 0,
    };

    let mut menu_app = TuiApp::new_with_start(
        MultiGameFactory::new(SearchLimits::default(), 1),
        base_cfg,
        StartConfig {
            screen: StartScreen::MainMenu,
            game_index: 0,
            board_size: 0,
        },
        100,
        32,
    );
    let _ = menu_app.render_diff_frame(100, 32);
    let menu_before = ALLOC_COUNT.load(Ordering::SeqCst);
    for key in [
        KeyEvent::Right,
        KeyEvent::Right,
        KeyEvent::Down,
        KeyEvent::Right,
        KeyEvent::Down,
        KeyEvent::Right,
        KeyEvent::Instructions,
        KeyEvent::Down,
        KeyEvent::Down,
        KeyEvent::Digit(2),
        KeyEvent::Down,
        KeyEvent::Digit(3),
        KeyEvent::Down,
        KeyEvent::Escape,
    ] {
        assert!(menu_app.handle_key(key));
        let _ = menu_app.render_diff_frame(100, 32);
    }
    let menu_after = ALLOC_COUNT.load(Ordering::SeqCst);
    assert_eq!(
        menu_after - menu_before,
        0,
        "expected zero steady-state allocations across Main Menu and Instructions screens"
    );

    let mut shogi_factory = MultiGameFactory::new(SearchLimits::default(), 1);
    shogi_factory.shogi_sfen =
        Some("lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15".into());
    let mut shogi_app = TuiApp::new_with_start(
        shogi_factory,
        base_cfg,
        StartConfig {
            screen: StartScreen::Match,
            game_index: GameKind::Shogi.index(),
            board_size: 0,
        },
        100,
        32,
    );
    let _ = shogi_app.render_diff_frame(100, 32);
    let shogi_tui_before = ALLOC_COUNT.load(Ordering::SeqCst);
    for key in [
        KeyEvent::Up,
        KeyEvent::Left,
        KeyEvent::DropPiece,
        KeyEvent::Down,
        KeyEvent::SelectConfirm,
        KeyEvent::Right,
        KeyEvent::Down,
        KeyEvent::Escape,
        KeyEvent::ToggleHelp,
        KeyEvent::Escape,
    ] {
        assert!(shogi_app.handle_key(key));
        let _ = shogi_app.render_diff_frame(100, 32);
    }
    let shogi_tui_after = ALLOC_COUNT.load(Ordering::SeqCst);
    assert_eq!(
        shogi_tui_after - shogi_tui_before,
        0,
        "expected zero steady-state allocations in Shogi TUI board, hand drop picker, and targeting"
    );

    let mut go_app = TuiApp::new_with_start(
        MultiGameFactory::new(SearchLimits::default(), 1),
        base_cfg,
        StartConfig {
            screen: StartScreen::Match,
            game_index: GameKind::Go.index(),
            board_size: 13,
        },
        100,
        32,
    );
    let _ = go_app.render_diff_frame(100, 32);
    let go_tui_before = ALLOC_COUNT.load(Ordering::SeqCst);
    for key in [
        KeyEvent::Left,
        KeyEvent::Up,
        KeyEvent::SelectConfirm,
        KeyEvent::Right,
        KeyEvent::PassTurn,
        KeyEvent::FocusRight,
        KeyEvent::FocusUp,
        KeyEvent::FocusLeft,
    ] {
        assert!(go_app.handle_key(key));
        let _ = go_app.render_diff_frame(100, 32);
    }
    let go_tui_after = ALLOC_COUNT.load(Ordering::SeqCst);
    assert_eq!(
        go_tui_after - go_tui_before,
        0,
        "expected zero steady-state allocations in Go 13x13 TUI placement, pass, and telemetry"
    );

    let mut shogi_xl = TuiApp::new_with_start(
        {
            let mut f = MultiGameFactory::new(SearchLimits::default(), 1);
            f.shogi_sfen = Some(
                "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15"
                    .into(),
            );
            f
        },
        base_cfg,
        StartConfig {
            screen: StartScreen::Match,
            game_index: GameKind::Shogi.index(),
            board_size: 0,
        },
        160,
        50,
    );
    let _ = shogi_xl.render_diff_frame(160, 50);
    let mut go_xl = TuiApp::new_with_start(
        MultiGameFactory::new(SearchLimits::default(), 1),
        base_cfg,
        StartConfig {
            screen: StartScreen::Match,
            game_index: GameKind::Go.index(),
            board_size: 9,
        },
        160,
        50,
    );
    let _ = go_xl.render_diff_frame(160, 50);

    let xl_before = ALLOC_COUNT.load(Ordering::SeqCst);
    for key in [KeyEvent::Up, KeyEvent::FlipBoard, KeyEvent::FlipBoard] {
        assert!(shogi_xl.handle_key(key));
        let _ = shogi_xl.render_diff_frame(160, 50);
    }
    for key in [
        KeyEvent::SelectConfirm,
        KeyEvent::Right,
        KeyEvent::SelectConfirm,
        KeyEvent::Left,
    ] {
        assert!(go_xl.handle_key(key));
        let _ = go_xl.render_diff_frame(160, 50);
    }
    let xl_after = ALLOC_COUNT.load(Ordering::SeqCst);
    assert_eq!(
        xl_after - xl_before,
        0,
        "expected zero steady-state allocations in 160x50 Shogi & Go quadrant sprite rendering"
    );
}

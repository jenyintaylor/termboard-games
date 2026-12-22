//! Counting global allocator verification proving zero heap allocations in hot paths.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use termchess::chess::{
    format_san, generate_legal_captures, generate_legal_moves, parse_fen, perft, ChessGame,
    START_FEN,
};
use termchess::core::{
    ActionList, Board, GameMode, GameStatus, HumanPlayer, MatchSession, Player, SearchLimits, Side,
};
use termchess::engine::{ChessAgent, SearchEngine};
use termchess::tui::{KeyEvent, SessionFactory, TuiApp, TuiConfig};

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

    fn create_agents(&self) -> [Box<dyn Player>; 2] {
        let lim = SearchLimits {
            max_depth: 2,
            max_time_ms: 50,
            max_nodes: 500,
        };
        [
            Box::new(ChessAgent::new("A1", Side::First, lim, 1)),
            Box::new(ChessAgent::new("A2", Side::Second, lim, 1)),
        ]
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
            ascii: false,
            flipped: false,
            ava_delay_ms: 0,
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
    assert!(app.handle_key(KeyEvent::Up));
    let after_move_cursor = app.render_diff_frame(100, 32).len();
    let steady_unchanged = app.render_diff_frame(100, 32).len();
    let after = ALLOC_COUNT.load(Ordering::SeqCst);

    assert_eq!(nodes, 8_902);
    assert!(!san.is_empty());
    assert!(decision.stats.nodes > 0);
    assert!(after_select > 0);
    assert!(after_move_cursor > 0);
    assert_eq!(steady_unchanged, 0);
    assert_eq!(
        after - before,
        0,
        "expected zero heap allocations in movegen/perft/san/search/tui steady-state hot paths"
    );
}

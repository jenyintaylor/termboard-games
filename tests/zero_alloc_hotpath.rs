//! Counting global allocator verification proving zero heap allocations in chess hot paths.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use termchess::chess::{
    format_san, generate_legal_captures, generate_legal_moves, parse_fen, perft, START_FEN,
};
use termchess::core::{ActionList, GameStatus};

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

#[test]
fn chess_movegen_perft_and_san_perform_zero_heap_allocations() {
    let mut board = parse_fen(START_FEN).expect("valid start FEN");
    let mut moves = ActionList::<256>::new();
    let mut captures = ActionList::<256>::new();

    let before = ALLOC_COUNT.load(Ordering::SeqCst);
    generate_legal_moves(&mut board, &mut moves);
    generate_legal_captures(&mut board, &mut captures);
    let nodes = perft(&mut board, 3);
    let first = moves.get(0).expect("move present");
    let san = format_san(&board, first, &moves, GameStatus::InProgress);
    let after = ALLOC_COUNT.load(Ordering::SeqCst);

    assert_eq!(nodes, 8_902);
    assert!(!san.is_empty());
    assert_eq!(
        after - before,
        0,
        "expected zero heap allocations in movegen/perft/san hot paths"
    );
}

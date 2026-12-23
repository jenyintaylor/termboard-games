//! Tactical accuracy, cancellation latency, TT memory bounds, and full EvE engine tests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use termchess::chess::{format_uci, parse_fen, parse_uci, ChessGame};
use termchess::core::{GameMode, MatchSession, Player, SearchLimits, Side};
use termchess::engine::{evaluate, ChessAgent, TranspositionTable, MAX_TT_MIB, MIN_TT_MIB};

#[test]
fn finds_forced_mate_in_one() {
    let game = ChessGame::from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1").expect("valid FEN");
    let mut agent = ChessAgent::new(
        "Tactics",
        Side::First,
        SearchLimits {
            max_depth: 4,
            max_time_ms: 500,
            max_nodes: 0,
        },
        2,
    );
    let cancel = AtomicBool::new(false);
    let decision = agent.choose_action(&game, &cancel).expect("decision");
    assert_eq!(format_uci(decision.action).as_str(), "a1a8");
    assert!(decision.stats.score_cp > 28_000);
}

#[test]
fn finds_forced_mate_in_two() {
    let game =
        ChessGame::from_fen("r2r2k1/5ppp/8/8/8/8/3Q1PPP/3R2K1 w - - 0 1").expect("valid FEN");
    let mut agent = ChessAgent::new(
        "Mate2",
        Side::First,
        SearchLimits {
            max_depth: 6,
            max_time_ms: 1000,
            max_nodes: 0,
        },
        4,
    );
    let cancel = AtomicBool::new(false);
    let decision = agent.choose_action(&game, &cancel).expect("decision");
    assert_eq!(format_uci(decision.action).as_str(), "d2d8");
    assert!(decision.stats.score_cp > 28_000);
}

#[test]
fn captures_hanging_queen_without_blundering() {
    let game = ChessGame::from_fen("4k3/8/8/3q4/8/8/3R4/4K3 w - - 0 1").expect("valid FEN");
    let mut agent = ChessAgent::new(
        "Capture",
        Side::First,
        SearchLimits {
            max_depth: 4,
            max_time_ms: 500,
            max_nodes: 0,
        },
        2,
    );
    let cancel = AtomicBool::new(false);
    let decision = agent.choose_action(&game, &cancel).expect("decision");
    assert_eq!(decision.action, parse_uci("d2d5").expect("uci"));
}

#[test]
fn avoids_stalemate_and_repetition_when_winning() {
    let game = ChessGame::from_fen("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").expect("valid FEN");
    let mut agent = ChessAgent::new(
        "Convert",
        Side::First,
        SearchLimits {
            max_depth: 4,
            max_time_ms: 500,
            max_nodes: 0,
        },
        2,
    );
    let cancel = AtomicBool::new(false);
    let decision = agent.choose_action(&game, &cancel).expect("decision");
    let uci = format_uci(decision.action);
    assert!(
        matches!(uci.as_str(), "f7g7" | "f7f8" | "f7e8" | "f7h7"),
        "expected immediate mate, got {}",
        uci.as_str()
    );
    assert!(decision.stats.score_cp > 28_000);
}

#[test]
fn transposition_table_enforces_explicit_byte_bounds() {
    let small = TranspositionTable::new_mib(0);
    assert!(small.byte_size() <= MIN_TT_MIB * 1024 * 1024);
    assert!(small.byte_size() >= 1024 * 16);

    let huge = TranspositionTable::new_mib(999);
    assert!(huge.byte_size() <= MAX_TT_MIB * 1024 * 1024);
    assert!(huge.capacity_entries().is_power_of_two());
}

#[test]
fn atomic_cancellation_stops_deep_search_promptly() {
    let game = ChessGame::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_thread = Arc::clone(&cancel);

    let handle = thread::spawn(move || {
        let mut agent = ChessAgent::new(
            "Deep",
            Side::First,
            SearchLimits {
                max_depth: 32,
                max_time_ms: 15_000,
                max_nodes: 0,
            },
            4,
        );
        agent.choose_action(&game, &cancel_thread)
    });

    thread::sleep(Duration::from_millis(40));
    let cancel_sent = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let result = handle.join().expect("search thread joined cleanly");
    let stop_latency = cancel_sent.elapsed();

    assert!(result.is_some());
    assert!(
        stop_latency < Duration::from_millis(250),
        "cancellation took too long: {stop_latency:?}"
    );
}

#[test]
fn agent_vs_agent_match_plays_legal_moves_and_terminates_cleanly() {
    let limits = SearchLimits {
        max_depth: 3,
        max_time_ms: 80,
        max_nodes: 8_000,
    };
    let white = Box::new(ChessAgent::new("Engine-W", Side::First, limits, 2));
    let black = Box::new(ChessAgent::new("Engine-B", Side::Second, limits, 2));
    let game =
        Box::new(ChessGame::from_fen("6k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1").expect("valid FEN"));
    let mut session = MatchSession::new(game, white, black, GameMode::EvE);
    let cancel = AtomicBool::new(false);

    let mut plies = 0usize;
    while !session.game().status().is_terminal() && plies < 80 {
        assert!(session.is_agent_turn());
        let snapshot = session.game().clone_game();
        let decision = session
            .active_player_mut()
            .expect("active player checked in")
            .choose_action(snapshot.as_ref(), &cancel)
            .expect("agent produced legal decision");
        session
            .apply_action(decision.action)
            .expect("agent move must be strictly legal");
        plies += 1;
    }

    assert!(plies > 0);
    assert!(
        session.game().status().is_terminal(),
        "expected winning queen endgame to finish within 80 plies (ended at {})",
        session.game().export_state()
    );
}

#[test]
fn prioritizes_checkmate_over_fifty_move_rule_on_halfmove_99() {
    let game = ChessGame::from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 99 60").expect("valid FEN");
    let mut agent = ChessAgent::new(
        "Mate99",
        Side::First,
        SearchLimits {
            max_depth: 3,
            max_time_ms: 500,
            max_nodes: 0,
        },
        2,
    );
    let cancel = AtomicBool::new(false);
    let decision = agent.choose_action(&game, &cancel).expect("decision");
    assert_eq!(format_uci(decision.action).as_str(), "a1a8");
    assert!(decision.stats.score_cp > 28_000);
}

#[test]
fn doubled_opponent_pawns_still_block_passed_pawn_bonus() {
    let blocked = parse_fen("4k3/3p4/8/4P3/3p4/8/8/4K3 w - - 0 1").expect("valid FEN");
    let unblocked = parse_fen("4k3/7p/8/4P3/3p4/8/8/4K3 w - - 0 1").expect("valid FEN");
    assert!(
        evaluate(&unblocked) > evaluate(&blocked) + 15,
        "expected unblocked passed pawn ({}) to score higher than doubled-pawn blocked ({})",
        evaluate(&unblocked),
        evaluate(&blocked)
    );
}

//! Comprehensive Go rules, Tromp-Taylor scoring, SGF, and `GoAgent` integration tests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use termchess::core::{
    Action, ActionList, Coord, EndReason, Game, GameError, GameMode, GameStatus, HumanPlayer,
    MatchSession, Player, SearchLimits, Side, TopologyKind, MAX_GAME_ACTIONS,
};
use termchess::go::{
    format_go_action, format_go_coord, is_true_eye, parse_go_action, parse_go_coord, score_board,
    GoAgent, GoBoard, GoGame, GoSize, GoStone, GoTranspositionTable, DEFAULT_KOMI_HALVES,
    MAX_GO_TT_MIB, MIN_GO_TT_MIB,
};

const fn pt(row: u8, col: u8) -> Coord {
    Coord::new(row, col)
}

const fn act(row: u8, col: u8) -> Action {
    Action::Place { at: pt(row, col) }
}

fn place(game: &mut GoGame, row: u8, col: u8) {
    game.apply_action(act(row, col))
        .expect("expected legal placement");
}

fn setup_stones(board: &mut GoBoard, side: Side, coords: &[(u8, u8)]) {
    let stone = Some(GoStone::new(side));
    for &(r, c) in coords {
        assert!(board.set_setup_stone(pt(r, c), stone));
    }
}

fn game_from_setup(black: &[(u8, u8)], white: &[(u8, u8)], to_move: Side) -> GoGame {
    let mut board = GoBoard::new(GoSize::Nine);
    setup_stones(&mut board, Side::First, black);
    setup_stones(&mut board, Side::Second, white);
    board.set_side_to_move(to_move);
    GoGame::from_board(board, DEFAULT_KOMI_HALVES)
}

fn assert_hash_parity(game: &GoGame) {
    let b = game.board_ref();
    assert_eq!(b.stone_hash(), b.recompute_stone_hash());
    assert_eq!(game.board().zobrist_hash(), b.recompute_zobrist_hash());
}

fn pick(agent: &mut GoAgent, game: &GoGame) -> Action {
    agent
        .choose_action(game, &AtomicBool::new(false))
        .expect("agent decision")
        .action
}

fn setup_ko_shape(board: &mut GoBoard, r: u8, c: u8, white_holds_left: bool) {
    setup_stones(board, Side::First, &[(r - 1, c), (r + 1, c), (r, c - 1)]);
    setup_stones(
        board,
        Side::Second,
        &[(r - 1, c + 1), (r + 1, c + 1), (r, c + 2)],
    );
    if white_holds_left {
        setup_stones(board, Side::Second, &[(r, c)]);
    } else {
        setup_stones(board, Side::First, &[(r, c + 1)]);
    }
}

#[test]
fn board_sizes_intersections_and_standard_notation_skipping_i() {
    let g0 = GoGame::new();
    assert_eq!(g0.title(), "Go");
    assert_eq!(g0.size(), GoSize::Nine);
    assert_eq!(g0.side_label(Side::First), "Black");
    assert_eq!(g0.side_label(Side::Second), "White");
    assert_eq!(g0.board().geometry().topology, TopologyKind::Intersections);

    let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
    for (size, expected_actions) in [
        (GoSize::Nine, 82usize),
        (GoSize::Thirteen, 170usize),
        (GoSize::Nineteen, 362usize),
    ] {
        let g = GoGame::with_size(size);
        let geom = g.board().geometry();
        assert_eq!((geom.rows, geom.cols), (size.dim(), size.dim()));
        assert_eq!(geom.topology, TopologyKind::Intersections);
        g.legal_actions_into(&mut legal);
        assert_eq!(legal.len(), expected_actions);
        assert!(legal.contains(Action::Pass));
    }

    assert_eq!(format_go_coord(pt(5, 3), GoSize::Nine).as_str(), "D4");
    assert_eq!(format_go_coord(pt(0, 8), GoSize::Nine).as_str(), "J9");
    assert_eq!(parse_go_coord("D4", GoSize::Nine), Some(pt(5, 3)));
    assert_eq!(parse_go_coord("j9", GoSize::Nine), Some(pt(0, 8)));
    assert_eq!(parse_go_coord("I4", GoSize::Nine), None);
    assert_eq!(parse_go_coord("K5", GoSize::Nine), None);
    assert_eq!(parse_go_coord("D0", GoSize::Nine), None);
    assert_eq!(parse_go_coord("D10", GoSize::Nine), None);

    assert_eq!(format_go_coord(pt(3, 15), GoSize::Nineteen).as_str(), "Q16");
    assert_eq!(format_go_coord(pt(0, 18), GoSize::Nineteen).as_str(), "T19");
    assert_eq!(parse_go_coord("Q16", GoSize::Nineteen), Some(pt(3, 15)));
    assert_eq!(parse_go_coord("I10", GoSize::Nineteen), None);
    assert_eq!(
        format_go_action(Action::Pass, GoSize::Nine).as_str(),
        "Pass"
    );
    assert_eq!(parse_go_action("pass", GoSize::Nine), Some(Action::Pass));
    assert_eq!(
        parse_go_action("resign", GoSize::Nine),
        Some(Action::Resign)
    );
}

#[test]
fn multi_group_capture_updates_prisoners_reserve_slots_and_material_delta() {
    let mut board = GoBoard::new(GoSize::Nine);
    let captured_pts = [(3, 4), (5, 4), (4, 3), (4, 5), (4, 6)];
    setup_stones(&mut board, Side::Second, &captured_pts);
    setup_stones(
        &mut board,
        Side::First,
        &[
            (2, 4),
            (3, 3),
            (3, 5),
            (6, 4),
            (5, 3),
            (5, 5),
            (4, 2),
            (3, 6),
            (5, 6),
            (4, 7),
        ],
    );
    board.set_side_to_move(Side::First);

    let mut game = GoGame::from_board(board, DEFAULT_KOMI_HALVES);
    assert!(game.board().reserve_slots(Side::First).is_empty());
    assert_eq!(game.captured_material_delta(), 0);

    let rec = game
        .apply_action(act(4, 4))
        .expect("multi-group capture legal");
    assert!(rec.captured.is_some());
    assert_eq!(game.board_ref().prisoners(Side::First), 5);
    assert_eq!(game.board_ref().prisoners(Side::Second), 0);
    assert_eq!(game.captured_material_delta(), 5);

    let slots = game.board().reserve_slots(Side::First);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].count, 5);
    assert_eq!(slots[0].piece.side, Side::Second);
    assert!(game.board().reserve_slots(Side::Second).is_empty());

    for (r, c) in captured_pts {
        assert!(game.board_ref().stone_at(pt(r, c)).is_none());
    }
    assert_hash_parity(&game);
}

#[test]
fn suicide_rejected_while_capturing_into_zero_liberties_allowed() {
    let mut game = game_from_setup(&[], &[(0, 1), (1, 0)], Side::First);
    let corner = act(0, 0);
    assert_eq!(game.apply_action(corner), Err(GameError::IllegalAction));

    let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
    game.legal_actions_into(&mut legal);
    assert!(!legal.contains(corner));

    for (r, c) in [(0, 2), (1, 1), (2, 0)] {
        place(&mut game, r, c);
        game.apply_action(Action::Pass).expect("pass");
    }
    game.apply_action(corner)
        .expect("capturing both corner stones is legal");
    assert_eq!(game.board_ref().prisoners(Side::First), 2);
    assert!(game.board_ref().stone_at(pt(0, 1)).is_none());
    assert!(game.board_ref().stone_at(pt(1, 0)).is_none());
}

#[test]
fn snapback_recapture_is_legal() {
    let mut game = game_from_setup(
        &[(0, 3), (1, 2), (2, 1)],
        &[(0, 1), (1, 1), (0, 2), (2, 0)],
        Side::First,
    );
    place(&mut game, 1, 0);
    place(&mut game, 0, 0);
    assert_eq!(game.board_ref().prisoners(Side::Second), 1);

    place(&mut game, 1, 0);
    assert_eq!(game.board_ref().prisoners(Side::First), 4);
    for (r, c) in [(0, 0), (0, 1), (1, 1), (0, 2)] {
        assert!(game.board_ref().stone_at(pt(r, c)).is_none());
    }
}

#[test]
fn simple_ko_and_multi_move_positional_superko_are_enforced() {
    let mut board = GoBoard::new(GoSize::Nine);
    setup_ko_shape(&mut board, 4, 4, true);
    board.set_side_to_move(Side::First);

    let mut game = GoGame::from_board(board, DEFAULT_KOMI_HALVES);
    place(&mut game, 4, 5);
    assert_eq!(game.board_ref().prisoners(Side::First), 1);

    let recapture = act(4, 4);
    assert_eq!(game.apply_action(recapture), Err(GameError::IllegalAction));
    let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
    game.legal_actions_into(&mut legal);
    assert!(!legal.contains(recapture));

    place(&mut game, 0, 0);
    place(&mut game, 8, 8);
    game.apply_action(recapture)
        .expect("ko recapture legal after ko threat");
    assert_eq!(game.apply_action(act(4, 5)), Err(GameError::IllegalAction));

    let mut psk_board = GoBoard::new(GoSize::Nine);
    setup_ko_shape(&mut psk_board, 2, 2, true);
    setup_ko_shape(&mut psk_board, 6, 5, false);
    psk_board.set_side_to_move(Side::First);
    let mut psk = GoGame::from_board(psk_board, DEFAULT_KOMI_HALVES);

    place(&mut psk, 2, 3);
    place(&mut psk, 6, 5);
    psk.apply_action(Action::Pass)
        .expect("pass clears simple ko");
    place(&mut psk, 2, 2);

    let superko_cycle = act(6, 6);
    assert_eq!(
        psk.apply_action(superko_cycle),
        Err(GameError::IllegalAction)
    );
    psk.legal_actions_into(&mut legal);
    assert!(!legal.contains(superko_cycle));
}

#[test]
fn undo_maintains_exact_board_prisoners_and_zobrist_parity() {
    let mut game = GoGame::new();
    let mut snapshots = Vec::new();
    let seq = [act(0, 1), act(0, 0), act(1, 0), Action::Pass, Action::Pass];

    for action in seq {
        snapshots.push((
            *game.board_ref(),
            game.board_ref().stone_hash(),
            game.board().zobrist_hash(),
            game.captured_material_delta(),
            game.status(),
        ));
        game.apply_action(action).expect("sequence move legal");
        assert_hash_parity(&game);
    }
    assert!(game.status().is_terminal());

    while let Some((prev_board, prev_sh, prev_zh, prev_delta, prev_status)) = snapshots.pop() {
        assert!(game.undo_last());
        assert_eq!(*game.board_ref(), prev_board);
        assert_eq!(game.board_ref().stone_hash(), prev_sh);
        assert_eq!(game.board().zobrist_hash(), prev_zh);
        assert_eq!(game.captured_material_delta(), prev_delta);
        assert_eq!(game.status(), prev_status);
    }
    assert!(!game.undo_last());
}

#[test]
fn tromp_taylor_scoring_komi_and_sgf_export_are_exact() {
    let mut empty = GoGame::new();
    empty.apply_action(Action::Pass).expect("pass 1");
    empty.apply_action(Action::Pass).expect("pass 2");
    assert_eq!(
        empty.status(),
        GameStatus::Win {
            winner: Side::Second,
            reason: EndReason::Territory,
        }
    );
    let sgf_empty = empty.export_state();
    assert!(sgf_empty.starts_with("(;FF[4]GM[1]SZ[9]KM[6.5]RU[Tromp-Taylor]RE[W+6.5]"));
    assert!(sgf_empty.ends_with(";B[];W[])"));

    let mut board = GoBoard::new(GoSize::Nine);
    for r in 0..9 {
        board.set_setup_stone(pt(r, 3), Some(GoStone::black()));
        board.set_setup_stone(pt(r, 5), Some(GoStone::white()));
    }
    let score = score_board(&board, DEFAULT_KOMI_HALVES);
    assert_eq!(
        (score.black_stones, score.white_stones, score.dame),
        (9, 9, 9)
    );
    assert_eq!((score.black_territory, score.white_territory), (27, 27));
    assert_eq!((score.black_area(), score.white_area()), (36, 36));
    assert_eq!(score.margin_halves(), -13);
    assert_eq!(score.winner(), Some(Side::Second));

    let mut sgf_game = GoGame::new();
    place(&mut sgf_game, 3, 3);
    place(&mut sgf_game, 5, 5);
    sgf_game.apply_action(Action::Resign).expect("resign");
    assert_eq!(
        sgf_game.status(),
        GameStatus::Win {
            winner: Side::Second,
            reason: EndReason::Resignation,
        }
    );
    assert_eq!(
        sgf_game.apply_action(Action::Pass),
        Err(GameError::GameAlreadyEnded)
    );
    let sgf = sgf_game.export_state();
    assert!(sgf.contains("RE[W+R]"));
    assert!(sgf.contains(";B[dd];W[ff])"));
}

#[test]
fn go_agent_tactics_eye_safety_self_atari_and_opening() {
    let limits = SearchLimits {
        max_depth: 2,
        max_time_ms: 250,
        max_nodes: 4_000,
    };
    let mut agent = GoAgent::new("Tactician", Side::First, limits, 1);

    let cap_game = game_from_setup(
        &[(3, 4), (3, 5), (5, 4), (5, 5), (4, 3)],
        &[(4, 4), (4, 5)],
        Side::First,
    );
    assert_eq!(pick(&mut agent, &cap_game), act(4, 6));

    let esc_game = game_from_setup(
        &[(4, 4), (4, 5), (4, 6)],
        &[(3, 4), (3, 5), (3, 6), (5, 4), (5, 5), (5, 6), (4, 3)],
        Side::First,
    );
    assert_eq!(pick(&mut agent, &esc_game), act(4, 7));

    let mut eye_board = GoBoard::new(GoSize::Nine);
    for r in 0..9 {
        for c in 0..9 {
            if !((r == 0 && c == 0) || (r == 0 && c == 2)) {
                eye_board.set_setup_stone(pt(r, c), Some(GoStone::black()));
            }
        }
    }
    assert!(is_true_eye(&eye_board, 0, Side::First));
    assert!(is_true_eye(&eye_board, 2, Side::First));
    eye_board.set_side_to_move(Side::First);
    let eye_game = GoGame::from_board(eye_board, DEFAULT_KOMI_HALVES);
    assert_eq!(pick(&mut agent, &eye_game), Action::Pass);

    let sa_game = game_from_setup(&[], &[(0, 1), (1, 1), (2, 0)], Side::First);
    assert_ne!(pick(&mut agent, &sa_game), act(1, 0));

    for size in [GoSize::Nine, GoSize::Thirteen, GoSize::Nineteen] {
        let g = GoGame::with_size(size);
        let Action::Place { at } = pick(&mut agent, &g) else {
            panic!("expected placement on empty board");
        };
        let d = size.dim();
        assert!(at.row >= 2 && at.row <= d - 3 && at.col >= 2 && at.col <= d - 3);
    }
}

#[test]
fn go_agent_tt_bounds_cancellation_evh_and_eve_termination() {
    let small = GoTranspositionTable::new_mib(0);
    assert!(small.byte_size() <= MIN_GO_TT_MIB * 1024 * 1024);
    assert!(small.capacity_entries().is_power_of_two());
    let huge = GoTranspositionTable::new_mib(999);
    assert!(huge.byte_size() <= MAX_GO_TT_MIB * 1024 * 1024);
    assert!(huge.capacity_entries().is_power_of_two());

    let deep_game = GoGame::with_size(GoSize::Nineteen);
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let handle = thread::spawn(move || {
        let mut agent = GoAgent::new(
            "DeepGo",
            Side::First,
            SearchLimits {
                max_depth: 12,
                max_time_ms: 15_000,
                max_nodes: 0,
            },
            2,
        );
        agent.choose_action(&deep_game, &cancel_worker)
    });
    thread::sleep(Duration::from_millis(30));
    let t0 = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let res = handle.join().expect("thread joined");
    let stop_latency = t0.elapsed();
    assert!(res.is_some());
    assert!(stop_latency < Duration::from_millis(250));

    let limits = SearchLimits {
        max_depth: 2,
        max_time_ms: 60,
        max_nodes: 1_200,
    };
    let mut evh = MatchSession::new(
        Box::new(GoGame::new()),
        Box::new(HumanPlayer::new("Human", Side::First)),
        Box::new(GoAgent::new("Go-W", Side::Second, limits, 1)),
        GameMode::EvH {
            human_side: Side::First,
        },
    );
    assert!(evh.is_human_turn());
    evh.apply_action(act(4, 4)).expect("human move legal");
    assert!(evh.is_agent_turn());
    let evh_snap = evh.game().clone_game();
    let evh_dec = evh
        .active_player_mut()
        .expect("agent present")
        .choose_action(evh_snap.as_ref(), &AtomicBool::new(false))
        .expect("agent response");
    evh.apply_action(evh_dec.action).expect("agent reply legal");
    assert_eq!(evh.game().ply_count(), 2);

    let mut eve = MatchSession::new(
        Box::new(GoGame::new()),
        Box::new(GoAgent::new("Go-B", Side::First, limits, 1)),
        Box::new(GoAgent::new("Go-W", Side::Second, limits, 1)),
        GameMode::EvE,
    );
    let eve_cancel = AtomicBool::new(false);
    let mut plies = 0usize;
    while !eve.game().status().is_terminal() && plies < 200 {
        let snap = eve.game().clone_game();
        let dec = eve
            .active_player_mut()
            .expect("active agent present")
            .choose_action(snap.as_ref(), &eve_cancel)
            .expect("agent returned decision");
        eve.apply_action(dec.action).expect("agent move legal");
        plies += 1;
    }

    assert!(plies >= 12);
    assert!(matches!(
        eve.game().status(),
        GameStatus::Win {
            reason: EndReason::Territory,
            ..
        }
    ));
}

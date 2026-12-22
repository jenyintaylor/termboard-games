//! Comprehensive FIDE Chess rules, Perft ground-truth, FEN, SAN, and edge-case test suite.

use termchess::chess::{
    algebraic_to_coord, generate_legal_moves, parse_fen, parse_uci, perft, to_fen, ChessGame,
    ChessPieceKind, START_FEN,
};
use termchess::core::{
    Action, ActionList, DrawReason, EndReason, Game, GameError, GameStatus, Side, MAX_GAME_ACTIONS,
};

#[test]
fn perft_start_position_exact_d1_to_d5() {
    let mut board = parse_fen(START_FEN).expect("valid start FEN");
    assert_eq!(perft(&mut board, 1), 20);
    assert_eq!(perft(&mut board, 2), 400);
    assert_eq!(perft(&mut board, 3), 8_902);
    assert_eq!(perft(&mut board, 4), 197_281);
    assert_eq!(perft(&mut board, 5), 4_865_609);
    assert_eq!(to_fen(&board), START_FEN);
}

#[test]
fn perft_kiwipete_exact_d1_to_d4() {
    let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    let mut board = parse_fen(fen).expect("valid Kiwipete FEN");
    assert_eq!(perft(&mut board, 1), 48);
    assert_eq!(perft(&mut board, 2), 2_039);
    assert_eq!(perft(&mut board, 3), 97_862);
    assert_eq!(perft(&mut board, 4), 4_085_603);
    assert_eq!(to_fen(&board), fen);
}

#[test]
fn perft_position_3_en_passant_pins_exact_d1_to_d5() {
    let fen = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
    let mut board = parse_fen(fen).expect("valid Pos 3 FEN");
    assert_eq!(perft(&mut board, 1), 14);
    assert_eq!(perft(&mut board, 2), 191);
    assert_eq!(perft(&mut board, 3), 2_812);
    assert_eq!(perft(&mut board, 4), 43_238);
    assert_eq!(perft(&mut board, 5), 674_624);
    assert_eq!(to_fen(&board), fen);
}

#[test]
fn perft_position_4_promotions_and_castling_exact_d1_to_d4() {
    let fen = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
    let mut board = parse_fen(fen).expect("valid Pos 4 FEN");
    assert_eq!(perft(&mut board, 1), 6);
    assert_eq!(perft(&mut board, 2), 264);
    assert_eq!(perft(&mut board, 3), 9_467);
    assert_eq!(perft(&mut board, 4), 422_333);
}

#[test]
fn perft_position_5_tricky_exact_d1_to_d4() {
    let fen = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
    let mut board = parse_fen(fen).expect("valid Pos 5 FEN");
    assert_eq!(perft(&mut board, 1), 44);
    assert_eq!(perft(&mut board, 2), 1_486);
    assert_eq!(perft(&mut board, 3), 62_379);
    assert_eq!(perft(&mut board, 4), 2_103_487);
}

#[test]
fn en_passant_horizontal_discovered_check_is_rejected() {
    let fen = "8/8/8/K2pP2r/8/8/8/7k w - d6 0 1";
    let game = ChessGame::from_fen(fen).expect("valid EP pin FEN");
    let mut moves = ActionList::<MAX_GAME_ACTIONS>::new();
    game.legal_actions_into(&mut moves);
    let ep_move = parse_uci("e5d6").expect("valid uci");
    assert!(!moves.contains(ep_move));
}

#[test]
fn castling_blocked_through_check_and_rights_cleared_on_rook_capture() {
    let fen_check_transit = "4k3/8/8/8/8/5r2/8/R3K2R w KQ - 0 1";
    let game = ChessGame::from_fen(fen_check_transit).expect("valid FEN");
    let mut moves = ActionList::<MAX_GAME_ACTIONS>::new();
    game.legal_actions_into(&mut moves);
    assert!(!moves.contains(parse_uci("e1g1").expect("uci")));
    assert!(moves.contains(parse_uci("e1c1").expect("uci")));

    let fen_rook_cap = "r3k2r/8/8/8/8/8/1B6/4K3 w kq - 0 1";
    let mut cap_game = ChessGame::from_fen(fen_rook_cap).expect("valid FEN");
    cap_game
        .apply_action(parse_uci("b2h8").expect("uci"))
        .expect("capture rook on h8");
    let mut black_moves = ActionList::<MAX_GAME_ACTIONS>::new();
    cap_game.legal_actions_into(&mut black_moves);
    assert!(!black_moves.contains(parse_uci("e8g8").expect("uci")));
    assert!(black_moves.contains(parse_uci("e8c8").expect("uci")));
}

#[test]
fn promotion_choices_and_execution_work_for_all_four_pieces() {
    let fen = "7k/4P3/8/8/8/8/8/4K3 w - - 0 1";
    let base = ChessGame::from_fen(fen).expect("valid promo FEN");
    let from = algebraic_to_coord("e7").expect("e7");
    let to = algebraic_to_coord("e8").expect("e8");
    assert_eq!(base.promotion_choices(from, to).len(), 4);

    for (uci, expected_kind) in [
        ("e7e8q", ChessPieceKind::Queen),
        ("e7e8r", ChessPieceKind::Rook),
        ("e7e8b", ChessPieceKind::Bishop),
        ("e7e8n", ChessPieceKind::Knight),
    ] {
        let mut g = base.clone();
        let rec = g
            .apply_action(parse_uci(uci).expect("uci"))
            .expect("legal promotion");
        assert!(rec.notation.as_str().contains('='));
        let piece = g.board_ref().get(to).expect("promoted piece on e8");
        assert_eq!(piece.kind, expected_kind);
        assert!(piece.promoted);
    }
}

#[test]
fn checkmate_stalemate_fifty_move_threefold_and_insufficient_material() {
    let mut fools = ChessGame::new();
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        fools
            .apply_action(parse_uci(uci).expect("uci"))
            .expect("legal move");
    }
    assert_eq!(
        fools.status(),
        GameStatus::Win {
            winner: Side::Second,
            reason: EndReason::Checkmate
        }
    );
    assert_eq!(
        fools.history().last().map(|r| r.notation.as_str()),
        Some("Qh4#")
    );
    assert_eq!(
        fools.apply_action(Action::Resign),
        Err(GameError::GameAlreadyEnded)
    );

    let stale = ChessGame::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").expect("valid FEN");
    assert_eq!(stale.status(), GameStatus::Draw(DrawReason::Stalemate));

    let fifty = ChessGame::from_fen("8/8/8/4k3/8/8/3R4/4K3 w - - 100 60").expect("valid FEN");
    assert_eq!(fifty.status(), GameStatus::Draw(DrawReason::FiftyMoveRule));

    let mut rep = ChessGame::new();
    for uci in [
        "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
    ] {
        rep.apply_action(parse_uci(uci).expect("uci"))
            .expect("legal repetition move");
    }
    assert_eq!(
        rep.status(),
        GameStatus::Draw(DrawReason::ThreefoldRepetition)
    );

    let kk = ChessGame::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").expect("valid FEN");
    assert_eq!(
        kk.status(),
        GameStatus::Draw(DrawReason::InsufficientMaterial)
    );

    let same_bishops = ChessGame::from_fen("4k3/8/8/3b4/8/8/2B5/4K3 w - - 0 1").expect("valid FEN");
    assert_eq!(
        same_bishops.status(),
        GameStatus::Draw(DrawReason::InsufficientMaterial)
    );

    let opp_bishops = ChessGame::from_fen("4k3/8/8/2b5/8/8/2B5/4K3 w - - 0 1").expect("valid FEN");
    assert_eq!(opp_bishops.status(), GameStatus::InProgress);
}

#[test]
fn fen_parser_fails_closed_on_malformed_inputs() {
    for bad in [
        "",
        "8/8/8/8/8/8/8/8 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3/8 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K2P w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 x - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w KK - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - e4 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 0",
        "4k3/4R3/8/8/8/8/8/4K3 w - - 0 1",
    ] {
        assert_eq!(
            parse_fen(bad),
            Err(GameError::InvalidStateFormat),
            "expected malformed FEN rejection for: {bad}"
        );
    }
}

#[test]
fn incremental_zobrist_hash_matches_full_recompute_and_undo_restores_state() {
    let mut game =
        ChessGame::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1")
            .expect("valid FEN");
    let initial_fen = game.export_state();
    let initial_hash = game.board().zobrist_hash();

    let mut moves = ActionList::<256>::new();
    let mut played = 0usize;
    for _ in 0..14 {
        let mut board_copy = *game.board_ref();
        generate_legal_moves(&mut board_copy, &mut moves);
        let Some(action) = moves.get(played % moves.len().max(1)) else {
            break;
        };
        game.apply_action(action).expect("legal move");
        assert_eq!(
            game.board().zobrist_hash(),
            game.board_ref().compute_full_hash()
        );
        played += 1;
        if game.status().is_terminal() {
            break;
        }
    }

    for _ in 0..played {
        assert!(game.undo_last());
        assert_eq!(
            game.board().zobrist_hash(),
            game.board_ref().compute_full_hash()
        );
    }
    assert_eq!(game.export_state(), initial_fen);
    assert_eq!(game.board().zobrist_hash(), initial_hash);
}

#[test]
fn fen_rejects_invalid_en_passant_and_phantom_castling_and_parse_uci_is_utf8_safe() {
    assert_eq!(
        ChessGame::from_fen("4k3/8/8/8/3pK3/8/8/8 b - e3 0 1").err(),
        Some(GameError::InvalidStateFormat)
    );
    assert_eq!(
        ChessGame::from_fen("4k3/8/8/8/3p4/8/8/4K3 b - e3 0 1").err(),
        Some(GameError::InvalidStateFormat)
    );
    assert_eq!(
        ChessGame::from_fen("4k3/8/8/8/3pP3/8/4P3/4K3 b - e3 0 1").err(),
        Some(GameError::InvalidStateFormat)
    );
    assert_eq!(
        ChessGame::from_fen("4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1").err(),
        Some(GameError::InvalidStateFormat)
    );
    assert_eq!(parse_uci("aéa"), None);
    assert_eq!(parse_uci("♕a"), None);
}

#[test]
fn fide_threefold_repetition_ignores_unplayable_en_passant_after_double_pawn_push() {
    let mut game = ChessGame::new();
    for mv in [
        "e2e4", "g8f6", "g1f3", "f6g8", "f3g1", "g8f6", "g1f3", "f6g8", "f3g1",
    ] {
        game.apply_action(parse_uci(mv).expect("uci"))
            .expect("legal move");
    }
    assert_eq!(
        game.status(),
        GameStatus::Draw(DrawReason::ThreefoldRepetition)
    );
}

#[test]
fn san_emits_check_plus_even_when_capture_draws_by_insufficient_material() {
    let mut game = ChessGame::from_fen("4k3/3p4/8/1B6/8/8/8/4K3 w - - 0 1").expect("valid FEN");
    let rec = game
        .apply_action(parse_uci("b5d7").expect("uci"))
        .expect("legal capture");
    assert_eq!(
        game.status(),
        GameStatus::Draw(DrawReason::InsufficientMaterial)
    );
    assert_eq!(rec.notation.as_str(), "Bxd7+");
}

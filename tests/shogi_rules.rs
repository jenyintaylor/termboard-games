//! Integration tests for 9x9 Shogi rules, SFEN, promotions, drops, Sennichite, and `ShogiAgent`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use termchess::core::{
    Action, ActionList, Board, Coord, DrawReason, EndReason, Game, GameError, GameMode, GameStatus,
    HumanPlayer, MatchSession, Piece, Player, SearchLimits, Side, TopologyKind, MAX_GAME_ACTIONS,
};
use termchess::shogi::{
    coord_to_shogi, format_usi, generate_legal_actions, in_check, is_square_attacked, parse_sfen,
    parse_usi, shogi_to_coord, to_sfen, HandPieceKind, ShogiAgent, ShogiBoard, ShogiGame,
    ShogiPiece, ShogiPieceKind, ShogiTranspositionTable, MATE_THRESHOLD, MAX_SHOGI_TT_MIB,
    MIN_SHOGI_TT_MIB, START_SFEN,
};

fn sq(s: &str) -> Coord {
    shogi_to_coord(s).expect("valid square")
}

fn sfen(s: &str) -> ShogiGame {
    ShogiGame::from_sfen(s).expect("valid SFEN")
}

fn mv(from: &str, to: &str, promo: Option<ShogiPieceKind>) -> Action {
    Action::Move {
        from: sq(from),
        to: sq(to),
        promotion: promo.map(ShogiPieceKind::id),
    }
}

fn drop_act(kind: ShogiPieceKind, to: &str) -> Action {
    Action::Drop {
        piece_kind: kind.id(),
        to: sq(to),
    }
}

fn assert_illegal(game: &mut ShogiGame, action: Action) {
    assert_eq!(game.apply_action(action), Err(GameError::IllegalAction));
}

fn perft(board: &mut ShogiBoard, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut actions = ActionList::<MAX_GAME_ACTIONS>::new();
    generate_legal_actions(board, &mut actions);
    if depth == 1 {
        return actions.len() as u64;
    }
    let mut nodes = 0u64;
    for action in actions.iter() {
        let undo = board.make_move(action).expect("legal move applies");
        nodes += perft(board, depth - 1);
        board.unmake_move(undo);
    }
    nodes
}

#[test]
fn startpos_setup_canonical_perft_and_zero_tofu_glyphs() {
    let game = ShogiGame::new();
    assert_eq!(game.title(), "Shogi");
    assert_eq!(
        (game.side_label(Side::First), game.side_label(Side::Second)),
        ("Sente", "Gote")
    );
    assert_eq!(game.status(), GameStatus::InProgress);
    let geom = game.board().geometry();
    assert_eq!(
        (geom.rows, geom.cols, geom.topology),
        (9, 9, TopologyKind::Cells)
    );
    assert_eq!(game.export_state(), START_SFEN);
    assert_eq!(game.captured_material_delta(), 0);
    assert!(game.board().reserve_slots(Side::First).is_empty());

    let mut board = *game.board_ref();
    let snap = board;
    assert_eq!(
        (
            perft(&mut board, 1),
            perft(&mut board, 2),
            perft(&mut board, 3)
        ),
        (30, 900, 25_470)
    );
    assert_eq!(board, snap);
    assert_eq!(board.zobrist_hash(), board.compute_full_hash());

    let mut ascii_seen = [false; 128];
    for id in 0..14u8 {
        let kind = ShogiPieceKind::from_id(id).expect("kind");
        let a = kind.ascii_char() as usize;
        assert!(a < 128 && !ascii_seen[a]);
        ascii_seen[a] = true;
        for side in [Side::First, Side::Second] {
            let view = ShogiPiece::new(side, kind).to_view();
            let ch = view.unicode.chars().next().expect("glyph");
            assert_eq!(view.unicode.chars().count(), 1);
            assert_eq!(view.nerd, view.unicode);
            assert!((ch as u32) < 0x3000, "tofu U+{:04X}", ch as u32);
            assert_eq!(view.promoted, kind.is_promoted());
        }
    }
}

#[test]
fn sfen_roundtrip_and_fail_closed_validation() {
    let complex = "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL w BP2p 15";
    let parsed = parse_sfen(complex).expect("valid complex SFEN");
    assert_eq!(
        (
            parsed.side_to_move(),
            parsed.hand_count(Side::First, HandPieceKind::Bishop),
            parsed.hand_count(Side::First, HandPieceKind::Pawn),
            parsed.hand_count(Side::Second, HandPieceKind::Pawn),
        ),
        (Side::Second, 1, 1, 2)
    );
    assert_eq!(parsed.zobrist_hash(), parsed.compute_full_hash());
    assert_eq!(parse_sfen(&to_sfen(&parsed)).expect("reparse"), parsed);

    for bad in [
        "",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1 x",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1 b - 1",
        "lnsgkgsnl/1r5b1/ppppppppp/8/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
        "4k4/9/9/9/9/9/9/9/4+K4 b - 1",
        "4k4/9/9/9/9/9/9/9/4+G4 b - 1",
        "4k4/9/9/9/9/9/9/9/9 b - 1",
        "4k4/4k4/9/9/9/9/9/9/4K4 b - 1",
        "P3k4/9/9/9/9/9/9/9/4K4 b - 1",
        "4k4/N8/9/9/9/9/9/9/4K4 b - 1",
        "4k4/9/9/9/9/9/9/n8/4K4 b - 1",
        "4k4/9/9/4P4/4P4/9/9/9/4K4 b - 1",
        "4k4/4R4/9/9/9/9/9/9/4K4 b - 1",
        "4k4/9/9/9/9/9/9/9/4K4 x - 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 1P 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 0P 1",
        "4k4/9/9/9/9/9/9/9/4K4 b K 1",
        "4k4/9/9/9/9/9/9/9/4K4 b PP 1",
        "4k4/9/9/9/9/9/9/9/4K4 b 3R 1",
        "4k4/9/9/9/9/9/9/9/4K4 b - 0",
        "4k4/9/9/9/9/9/9/9/4K4 b 歩 1",
    ] {
        assert_eq!(
            ShogiGame::from_sfen(bad).unwrap_err(),
            GameError::InvalidStateFormat
        );
    }
}

#[test]
fn all_piece_and_promoted_movements_match_direction_and_attacks() {
    use ShogiPieceKind as K;
    let gf: &[&str] = &["6d", "5d", "4d", "6e", "4e", "5f"];
    let gs: &[&str] = &["6f", "5f", "4f", "6e", "4e", "5d"];
    let cases: &[(Side, K, &[&str])] = &[
        (Side::First, K::Gold, gf),
        (Side::Second, K::Gold, gs),
        (Side::First, K::Silver, &["6d", "5d", "4d", "6f", "4f"]),
        (Side::Second, K::Silver, &["6f", "5f", "4f", "6d", "4d"]),
        (Side::First, K::Knight, &["6c", "4c"]),
        (Side::Second, K::Knight, &["6g", "4g"]),
        (Side::First, K::Lance, &["5d", "5c", "5b", "5a"]),
        (Side::Second, K::Lance, &["5f", "5g", "5h", "5i"]),
        (Side::First, K::Pawn, &["5d"]),
        (Side::Second, K::Pawn, &["5f"]),
        (Side::First, K::Tokin, gf),
        (Side::First, K::PromotedSilver, gf),
        (Side::First, K::PromotedKnight, gf),
        (Side::First, K::PromotedLance, gf),
    ];

    for &(side, kind, expected) in cases {
        let mut board = ShogiBoard::empty();
        board.set_piece(sq("9i"), Some(ShogiPiece::new(Side::First, K::King)));
        board.set_piece(sq("1a"), Some(ShogiPiece::new(Side::Second, K::King)));
        board.set_piece(sq("5e"), Some(ShogiPiece::new(side, kind)));
        board.set_side_to_move(side);

        let mut actions = ActionList::<MAX_GAME_ACTIONS>::new();
        generate_legal_actions(&mut board, &mut actions);
        let mut got: Vec<[u8; 2]> = actions
            .iter()
            .filter_map(|a| match a {
                Action::Move { from, to, .. } if from == sq("5e") => Some(coord_to_shogi(to)),
                _ => None,
            })
            .collect();
        got.sort();
        got.dedup();
        let mut exp: Vec<[u8; 2]> = expected.iter().map(|s| coord_to_shogi(sq(s))).collect();
        exp.sort();
        assert_eq!(got, exp, "mismatch for {side:?} {kind:?}");
        for s in expected {
            assert!(is_square_attacked(&board, sq(s), side));
        }
    }

    let dragon = parse_sfen("k8/9/9/9/4+R4/9/9/9/8K b - 1").expect("dragon");
    assert!(
        is_square_attacked(&dragon, sq("5a"), Side::First)
            && is_square_attacked(&dragon, sq("1e"), Side::First)
            && is_square_attacked(&dragon, sq("4d"), Side::First)
            && !is_square_attacked(&dragon, sq("3c"), Side::First)
    );

    let horse = parse_sfen("1k7/9/9/9/4+B4/9/9/9/7K1 b - 1").expect("horse");
    assert!(
        is_square_attacked(&horse, sq("2b"), Side::First)
            && is_square_attacked(&horse, sq("5d"), Side::First)
            && !is_square_attacked(&horse, sq("5c"), Side::First)
    );
}

#[test]
fn optional_and_mandatory_promotions_enforced_strictly() {
    use ShogiPieceKind as K;
    let mut game = sfen("4k4/1P7/2S6/7R1/9/9/9/2N6/4K4 b - 1");
    let r_in = game.promotion_choices(sq("2d"), sq("2c"));
    assert_eq!(r_in.len(), 2);
    assert_eq!(r_in[0].kind_id, K::Dragon.id());
    assert_eq!(r_in[1].kind_id, K::Rook.id());
    let s_out = game.promotion_choices(sq("7c"), sq("6d"));
    assert_eq!(s_out.len(), 2);
    assert_eq!(s_out[0].kind_id, K::PromotedSilver.id());
    assert_eq!(s_out[1].kind_id, K::Silver.id());

    let p_mand = game.promotion_choices(sq("8b"), sq("8a"));
    assert_eq!(p_mand.len(), 1);
    assert_eq!(p_mand[0].kind_id, K::Tokin.id());
    assert_illegal(&mut game, mv("8b", "8a", None));
    assert_illegal(&mut game, mv("8b", "8a", Some(K::Pawn)));
    let rec = game.apply_action(mv("8b", "8a", Some(K::Tokin))).unwrap();
    assert_eq!(rec.notation.as_str(), "P-8a+");
    assert!(game.undo_last());

    let keep = game.apply_action(mv("2d", "2c", Some(K::Rook))).unwrap();
    assert_eq!(keep.notation.as_str(), "R-2c=");
    assert_eq!(
        game.board_ref().get(sq("2c")),
        Some(ShogiPiece::new(Side::First, K::Rook))
    );

    let mut kn = sfen("4k4/9/9/2N6/9/9/9/9/4K4 b - 1");
    let kn_m = kn.promotion_choices(sq("7d"), sq("6b"));
    assert_eq!(kn_m.len(), 1);
    assert_eq!(kn_m[0].kind_id, K::PromotedKnight.id());
    assert_illegal(&mut kn, mv("7d", "6b", None));
}

#[test]
fn captures_drops_nifu_dead_ranks_and_uchifuzume_boundaries() {
    use ShogiPieceKind as K;
    let mut cap = sfen("4k4/9/4+r4/9/4R4/9/4+P4/9/4K4 b PN 1");
    let rec = cap.apply_action(mv("5e", "5c", Some(K::Dragon))).unwrap();
    assert_eq!(rec.notation.as_str(), "Rx5c+");
    assert!(cap
        .board()
        .reserve_slots(Side::First)
        .iter()
        .any(|s| s.piece.kind_id == K::Rook.id() && s.count == 1));

    let mut drops = sfen("4k4/9/9/9/4P4/3+P5/9/9/4K4 b PNL 1");
    assert_illegal(&mut drops, drop_act(K::Pawn, "5d"));
    drops.apply_action(drop_act(K::Pawn, "6d")).unwrap();
    assert!(drops.undo_last());
    for (k, t) in [
        (K::Pawn, "3a"),
        (K::Lance, "3a"),
        (K::Knight, "3a"),
        (K::Knight, "3b"),
        (K::Pawn, "5e"),
    ] {
        assert_illegal(&mut drops, drop_act(k, t));
    }

    let mut chk = sfen("4k4/9/9/4r4/9/9/9/9/4K4 b G 1");
    assert_eq!(chk.status(), GameStatus::Check(Side::First));
    assert_illegal(&mut chk, drop_act(K::Gold, "1e"));
    chk.apply_action(drop_act(K::Gold, "5g")).unwrap();

    let mut uchi = sfen("3lkl3/9/4G4/9/9/9/9/9/4K4 b PG 1");
    let mut legal = ActionList::<MAX_GAME_ACTIONS>::new();
    uchi.legal_actions_into(&mut legal);
    assert!(!legal.contains(drop_act(K::Pawn, "5b")));
    assert_illegal(&mut uchi, drop_act(K::Pawn, "5b"));
    let sente_mate = GameStatus::Win {
        winner: Side::First,
        reason: EndReason::Checkmate,
    };
    uchi.apply_action(drop_act(K::Gold, "5b")).unwrap();
    assert_eq!(uchi.status(), sente_mate);

    let mut pin = sfen("3lkl3/5g3/4G4/7B1/9/9/9/9/4K4 b P 1");
    assert_illegal(&mut pin, drop_act(K::Pawn, "5b"));
    let mut unpin = sfen("3lkl3/5g3/4G4/9/9/9/9/9/4K4 b P 1");
    unpin.apply_action(drop_act(K::Pawn, "5b")).unwrap();
    assert_eq!(unpin.status(), GameStatus::Check(Side::Second));
    assert_eq!(unpin.in_check_coord(), Some(sq("5a")));

    let mut kn_m = sfen("3lkl3/3npn3/9/9/9/9/9/9/4K4 b N 1");
    kn_m.apply_action(drop_act(K::Knight, "4c")).unwrap();
    assert_eq!(kn_m.status(), sente_mate);

    let mut tsuki = sfen("3lkl3/3p1p3/4P4/4R4/9/9/9/9/4K4 b - 1");
    tsuki.apply_action(mv("5c", "5b", None)).unwrap();
    assert_eq!(tsuki.status(), sente_mate);
}

#[test]
fn sennichite_fourfold_repetition_and_undo_zobrist_parity() {
    let mut game = ShogiGame::new();
    let initial = *game.board_ref();
    for rep in 0..3 {
        for u in ["2h3h", "8b7b", "3h2h", "7b8b"] {
            let a = parse_usi(u, game.board_ref()).expect("usi");
            game.apply_action(a).expect("cycle");
            assert_eq!(
                game.board_ref().zobrist_hash(),
                game.board_ref().compute_full_hash()
            );
        }
        assert_eq!(
            game.status(),
            if rep < 2 {
                GameStatus::InProgress
            } else {
                GameStatus::Draw(DrawReason::Repetition)
            }
        );
    }
    assert_eq!(game.current_repetition_count(), 4);
    while game.undo_last() {
        assert_eq!(
            game.board_ref().zobrist_hash(),
            game.board_ref().compute_full_hash()
        );
    }
    assert_eq!(*game.board_ref(), initial);
    assert_eq!(game.export_state(), START_SFEN);

    let mut h1 = parse_sfen("4k4/9/9/9/9/9/9/9/4K4 b - 1").expect("h1");
    let h2 = parse_sfen("4k4/9/9/9/9/9/9/9/4K4 b P 1").expect("h2");
    let hw = parse_sfen("4k4/9/9/9/9/9/9/9/4K4 w - 1").expect("hw");
    assert!(h1.zobrist_hash() != h2.zobrist_hash() && h1.zobrist_hash() != hw.zobrist_hash());
    h1.set_hand_count(Side::First, HandPieceKind::Pawn, 1);
    assert_eq!(h1.zobrist_hash(), h2.zobrist_hash());
}

#[test]
fn shogi_agent_tactics_tt_bounds_cancellation_evh_and_eve() {
    let small = ShogiTranspositionTable::new_mib(0);
    let huge = ShogiTranspositionTable::new_mib(999);
    assert!(small.byte_size() <= MIN_SHOGI_TT_MIB * 1024 * 1024);
    assert!(huge.byte_size() <= MAX_SHOGI_TT_MIB * 1024 * 1024);
    assert!(
        small.capacity_entries().is_power_of_two() && huge.capacity_entries().is_power_of_two()
    );

    let cancel = AtomicBool::new(false);
    let tactical_lim = SearchLimits {
        max_depth: 5,
        max_time_ms: 800,
        max_nodes: 0,
    };
    let mut agent = ShogiAgent::new("ShogiAI", Side::First, tactical_lim, 4);

    for (label, sfen, exp_uci) in [
        ("m1 drop", "3lkl3/9/4G4/9/9/9/9/9/4K4 b G 1", "G*5b"),
        ("m1 move", "3lkl3/9/4G4/9/4R4/9/9/9/4K4 b - 1", "5c5b"),
    ] {
        let g = ShogiGame::from_sfen(sfen).expect(label);
        let d = agent.choose_action(&g, &cancel).expect(label);
        assert_eq!(format_usi(d.action).as_str(), exp_uci, "{label}");
        assert!(d.stats.score_cp > MATE_THRESHOLD, "{label}");
    }

    let m2 = ShogiGame::from_sfen("4k4/9/4P4/9/9/9/9/9/4K4 b RG 1").expect("m2");
    let d3 = agent.choose_action(&m2, &cancel).expect("d3");
    assert!(d3.stats.score_cp > MATE_THRESHOLD);
    let mut chk_m2 = m2.clone();
    chk_m2.apply_action(d3.action).expect("m2 legal");
    assert!(in_check(chk_m2.board_ref(), Side::Second));

    let hang = ShogiGame::from_sfen("4k4/9/9/9/4r4/9/9/4R4/4K4 b - 1").expect("hang");
    let cap_d = agent.choose_action(&hang, &cancel).expect("cap");
    assert_eq!(format_usi(cap_d.action).as_str(), "5h5e");

    let stop = Arc::new(AtomicBool::new(false));
    let stop_w = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        let g = ShogiGame::new();
        let lim = SearchLimits {
            max_depth: 24,
            max_time_ms: 15_000,
            max_nodes: 0,
        };
        ShogiAgent::new("Deep", Side::First, lim, 2).choose_action(&g, &stop_w)
    });
    thread::sleep(Duration::from_millis(35));
    let t0 = Instant::now();
    stop.store(true, Ordering::Relaxed);
    assert!(handle.join().expect("joined").is_some() && t0.elapsed() < Duration::from_millis(250));

    let lim = SearchLimits {
        max_depth: 3,
        max_time_ms: 120,
        max_nodes: 8_000,
    };
    let mut evh = MatchSession::new(
        Box::new(ShogiGame::new()),
        Box::new(HumanPlayer::new("Human", Side::First)),
        Box::new(ShogiAgent::new("GoteAI", Side::Second, lim, 2)),
        GameMode::EvH {
            human_side: Side::First,
        },
    );
    evh.apply_action(mv("7g", "7f", None)).expect("7g7f");
    let snap = evh.game().clone_game();
    let rep = evh
        .active_player_mut()
        .expect("ai")
        .choose_action(snap.as_ref(), &cancel)
        .expect("rep");
    evh.apply_action(rep.action).expect("legal reply");
    assert_eq!(evh.game().ply_count(), 2);

    let mut eve = MatchSession::new(
        Box::new(ShogiGame::from_sfen("4k4/9/9/9/9/9/9/2R6/4K4 b 2G 1").expect("endgame")),
        Box::new(ShogiAgent::new("SenteAI", Side::First, lim, 2)),
        Box::new(ShogiAgent::new("GoteAI", Side::Second, lim, 2)),
        GameMode::EvE,
    );
    for _ in 0..40 {
        if eve.game().status().is_terminal() {
            break;
        }
        let s = eve.game().clone_game();
        let d = eve
            .active_player_mut()
            .expect("ai")
            .choose_action(s.as_ref(), &cancel)
            .expect("d");
        eve.apply_action(d.action).expect("legal");
    }
    assert_eq!(
        eve.game().status(),
        GameStatus::Win {
            winner: Side::First,
            reason: EndReason::Checkmate
        }
    );
}

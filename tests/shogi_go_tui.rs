//! Interactive Shogi drop/promotion and Go board/capture/pass TUI integration tests.

use termchess::core::{Coord, EndReason, GameMode, GameStatus, SearchLimits, Side};
use termchess::factory::{GameKind, MultiGameFactory};
use termchess::tui::render::compute_layout_for;
use termchess::tui::{
    decode_bytes, GlyphMode, KeyEvent, StartConfig, StartScreen, TuiApp, TuiConfig,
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

fn new_game_app(
    game: GameKind,
    board_size: u8,
    shogi_sfen: Option<&str>,
) -> TuiApp<MultiGameFactory> {
    let limits = SearchLimits {
        max_depth: 2,
        max_time_ms: 80,
        max_nodes: 2_000,
    };
    let mut factory = MultiGameFactory::new(limits, 1);
    factory.shogi_sfen = shogi_sfen.map(str::to_string);
    TuiApp::new_with_start(
        factory,
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 100,
        },
        StartConfig {
            screen: StartScreen::Match,
            game_index: game.index(),
            board_size,
        },
        100,
        32,
    )
}

fn move_cursor_and_confirm(app: &mut TuiApp<MultiGameFactory>, target: Coord) {
    while app.cursor().row > target.row {
        assert!(app.handle_key(KeyEvent::Up));
    }
    while app.cursor().row < target.row {
        assert!(app.handle_key(KeyEvent::Down));
    }
    while app.cursor().col > target.col {
        assert!(app.handle_key(KeyEvent::Left));
    }
    while app.cursor().col < target.col {
        assert!(app.handle_key(KeyEvent::Right));
    }
    assert!(app.handle_key(KeyEvent::SelectConfirm));
}

#[test]
fn shogi_interactive_drop_enforces_nifu_and_supports_optional_and_mandatory_promo() {
    let nifu_blocked = "4k4/9/9/9/9/9/PPPPPPPPP/9/4K4 b P 1";
    let mut app = new_game_app(GameKind::Shogi, 0, Some(nifu_blocked));
    let rendered = snap_text(&mut app, 100, 32);
    assert!(rendered.contains("IN HAND"));
    assert!(rendered.contains("Sente:"));
    assert!(app.handle_key(KeyEvent::DropPiece));
    assert!(app.status_note().contains("No legal hand drops"));

    let open_file = "4k4/9/9/9/9/9/1PPPPPPPP/9/4K4 b PG 1";
    let mut app2 = new_game_app(GameKind::Shogi, 0, Some(open_file));
    let before_cursor = app2.cursor();
    assert!(app2.handle_key(KeyEvent::DropPiece));
    let modal_frame = snap_text(&mut app2, 100, 32);
    assert!(modal_frame.contains("DROP FROM HAND"));
    assert!(modal_frame.contains("Gold"));
    assert!(modal_frame.contains("Pawn"));

    assert!(app2.handle_key(KeyEvent::Digit(2)));
    assert!(app2.drop_piece().is_some());
    assert_eq!(app2.cursor().col, 0);
    assert!(app2.cursor().row >= 1);

    for _ in 0..8 {
        assert!(app2.handle_key(KeyEvent::Right));
        assert_eq!(
            app2.cursor().col,
            0,
            "Nifu must restrict pawn drop cursor strictly to file 9 (col 0)"
        );
    }

    assert!(app2.handle_key(KeyEvent::Escape));
    assert!(app2.drop_piece().is_none());
    assert_eq!(app2.cursor(), before_cursor);

    assert!(app2.handle_key(KeyEvent::DropPiece));
    assert!(app2.handle_key(KeyEvent::Digit(2)));
    let drop_target = app2.cursor();
    assert!(app2.handle_key(KeyEvent::SelectConfirm));
    assert!(app2.drop_piece().is_none());
    assert_eq!(app2.session().game().ply_count(), 1);
    assert!(app2
        .session()
        .game()
        .board()
        .piece_at_view(drop_target)
        .is_some());

    let opt_promo = "4k4/9/9/4P4/9/9/9/9/4K4 b - 1";
    let mut app3 = new_game_app(GameKind::Shogi, 0, Some(opt_promo));
    move_cursor_and_confirm(&mut app3, Coord::new(3, 4));
    assert_eq!(app3.cursor(), Coord::new(2, 4));
    assert!(app3.handle_key(KeyEvent::SelectConfirm));
    let promo_frame = snap_text(&mut app3, 100, 32);
    assert!(promo_frame.contains("PROMOTE PIECE"));
    assert!(promo_frame.contains("Promote (+P)"));
    assert!(promo_frame.contains("Keep (P)"));
    assert!(app3.handle_key(KeyEvent::Digit(1)));
    let promoted = app3
        .session()
        .game()
        .board()
        .piece_at_view(Coord::new(2, 4))
        .expect("promoted tokin");
    assert!(promoted.promoted);
    assert!(snap_text(&mut app3, 100, 32).contains('+'));

    let mand_promo = "4k4/1P7/9/9/9/9/9/9/4K4 b - 1";
    let mut app4 = new_game_app(GameKind::Shogi, 0, Some(mand_promo));
    move_cursor_and_confirm(&mut app4, Coord::new(1, 1));
    assert_eq!(app4.cursor(), Coord::new(0, 1));
    assert!(app4.handle_key(KeyEvent::SelectConfirm));
    let mand_frame = snap_text(&mut app4, 100, 32);
    assert!(mand_frame.contains("PROMOTE PIECE"));
    assert!(mand_frame.contains("Promote (+P)"));
    assert!(!mand_frame.contains("Keep (P)"));
    assert!(app4.handle_key(KeyEvent::Enter));
    let forced = app4
        .session()
        .game()
        .board()
        .piece_at_view(Coord::new(0, 1))
        .expect("mandatory tokin");
    assert!(forced.promoted);
}

#[test]
fn go_intersection_board_captures_and_double_pass_tromp_taylor_scoring() {
    let mut app = new_game_app(GameKind::Go, 9, None);
    assert_eq!(app.cursor(), Coord::new(4, 4));
    let initial = snap_text(&mut app, 100, 32);
    assert!(initial.contains('┌'));
    assert!(initial.contains('┐'));
    assert!(initial.contains('└'));
    assert!(initial.contains('┘'));
    assert!(initial.contains('•'));
    assert!(!initial.contains('╋'));
    assert!(initial.contains("PRISONERS"));
    assert!(initial.contains("Komi:6.5"));

    assert!(app.handle_key(KeyEvent::SelectConfirm));
    assert_eq!(app.session().game().ply_count(), 1);
    assert!(app.handle_key(KeyEvent::SelectConfirm));
    assert!(app.status_note().contains("Illegal placement"));

    assert!(app.handle_key(KeyEvent::PassTurn));
    assert_eq!(app.session().game().status(), GameStatus::InProgress);
    assert!(app.status_note().contains("passed"));

    assert!(app.handle_key(KeyEvent::PassTurn));
    assert!(app.session().game().status().is_terminal());
    assert_eq!(
        app.session().game().status(),
        GameStatus::Win {
            winner: Side::First,
            reason: EndReason::Territory,
        }
    );
    let scored = snap_text(&mut app, 100, 32);
    assert!(scored.contains("Final: B+"));

    let mut cap_app = new_game_app(GameKind::Go, 9, None);
    move_cursor_and_confirm(&mut cap_app, Coord::new(0, 1));
    move_cursor_and_confirm(&mut cap_app, Coord::new(0, 0));
    move_cursor_and_confirm(&mut cap_app, Coord::new(1, 0));
    assert!(cap_app
        .session()
        .game()
        .board()
        .piece_at_view(Coord::new(0, 0))
        .is_none());
    let cap_frame = snap_text(&mut cap_app, 100, 32);
    assert!(cap_frame.contains("Cap B:1 W:0"));
    assert!(cap_frame.contains("x1"));

    let mut keys = [KeyEvent::Escape; 8];
    let n = decode_bytes(b"gidx", &mut keys);
    assert_eq!(
        &keys[..n],
        &[
            KeyEvent::MainMenu,
            KeyEvent::Instructions,
            KeyEvent::DropPiece,
            KeyEvent::PassTurn,
        ]
    );
}

#[test]
fn quit_exits_from_shogi_drop_modal() {
    let open_file = "4k4/9/9/9/9/9/1PPPPPPPP/9/4K4 b PG 1";
    let mut app = new_game_app(GameKind::Shogi, 0, Some(open_file));
    assert!(app.handle_key(KeyEvent::DropPiece));
    let frame = snap_text(&mut app, 100, 32);
    assert!(frame.contains("DROP FROM HAND"));
    assert!(
        !app.handle_key(KeyEvent::Quit),
        "q must exit cleanly from Shogi DropSelect modal"
    );
}

#[test]
fn nine_by_nine_boards_render_all_four_stats_rows_at_100x32() {
    let shogi_layout = compute_layout_for(100, 32, 9, 9, false).expect("Shogi 9x9 fits");
    assert!(shogi_layout.has_panel());
    assert!(shogi_layout.panel_h >= 22);
    assert!(shogi_layout.panel_y >= 1);
    assert!(shogi_layout.panel_y + shogi_layout.panel_h <= 29);

    let go9_layout = compute_layout_for(100, 32, 9, 9, true).expect("Go 9x9 fits");
    assert!(go9_layout.has_panel());
    assert!(go9_layout.panel_h >= 22);
    assert!(go9_layout.panel_y >= 1);
    assert!(go9_layout.panel_y + go9_layout.panel_h <= 29);

    let chess_layout = compute_layout_for(100, 32, 8, 8, false).expect("Chess 8x8 fits");
    assert_eq!(chess_layout.panel_h, 25);
    assert_eq!(chess_layout.panel_y, chess_layout.board_y);

    let go13_layout = compute_layout_for(100, 32, 13, 13, true).expect("Go 13x13 fits");
    assert_eq!(go13_layout.panel_h, 26);
    assert_eq!(go13_layout.panel_y, go13_layout.board_y);

    let mut shogi = new_game_app(GameKind::Shogi, 0, None);
    let shogi_frame = snap_text(&mut shogi, 100, 32);
    assert!(shogi_frame.contains("STATS & SCORE"));
    assert!(shogi_frame.contains("S:"));
    assert!(shogi_frame.contains("G:"));
    assert!(shogi_frame.contains("Ply: 0"));
    assert!(shogi_frame.contains("Engine: idle"));

    let mut go9 = new_game_app(GameKind::Go, 9, None);
    let go9_frame = snap_text(&mut go9, 100, 32);
    assert!(go9_frame.contains("STATS & SCORE"));
    assert!(go9_frame.contains("Komi:6.5"));
    assert!(go9_frame.contains("Cap B:0 W:0"));
    assert!(go9_frame.contains("Ply: 0"));
    assert!(go9_frame.contains("Engine: idle"));
}

#[test]
fn shogi_uniform_board_scaling_and_directional_legibility_across_viewports() {
    let l160 = compute_layout_for(160, 50, 9, 9, false).expect("160x50 fits");
    let l130 = compute_layout_for(130, 42, 9, 9, false).expect("130x42 fits");
    let l100 = compute_layout_for(100, 32, 9, 9, false).expect("100x32 fits");
    let l80 = compute_layout_for(80, 24, 9, 9, false).expect("80x24 fits");
    assert_eq!((l160.cell_h, l160.has_panel()), (4, true));
    assert_eq!((l130.cell_h, l130.has_panel()), (3, true));
    assert_eq!((l100.cell_h, l100.has_panel()), (2, true));
    assert_eq!(l80.cell_h, 1);

    let sfen = "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15";
    let mut app = new_game_app(GameKind::Shogi, 0, Some(sfen));
    assert!(!app.session().game().board().has_checkerboard());

    for &(w, h) in &[(160u16, 50u16), (130, 42), (100, 32), (80, 24)] {
        let raw = String::from_utf8(app.render_snapshot(w, h).to_vec()).expect("utf8");
        assert!(
            !raw.contains("48;5;236"),
            "Shogi must not render Chess checkerboard dark bg at {w}x{h}"
        );
        let plain = strip_ansi(&raw);
        for dingbat in ['★', '☆', '◆', '◇', '✧', '✦', '♕', '♛', '◈', '⊕', '✚']
        {
            assert!(
                !plain.contains(dingbat),
                "unexpected dingbat {dingbat:?} in Shogi at {w}x{h}"
            );
        }
        assert!(plain.contains("+R") && plain.contains("+B"));
        assert!(plain.contains('•'));
    }

    let compact = snap_text(&mut app, 80, 24);
    assert!(compact.contains("▲K") && compact.contains("▼K"));
    assert!(compact.contains("▲+R") && compact.contains("▼+B"));
}

#[test]
fn go_uncapped_scaling_solid_stones_and_decoupled_cursor_last_move() {
    let g9_160 = compute_layout_for(160, 50, 9, 9, true).expect("9x9 160x50");
    let g9_130 = compute_layout_for(130, 42, 9, 9, true).expect("9x9 130x42");
    let g9_100 = compute_layout_for(100, 32, 9, 9, true).expect("9x9 100x32");
    let g9_80 = compute_layout_for(80, 24, 9, 9, true).expect("9x9 80x24");
    assert_eq!(
        (g9_160.cell_w, g9_160.cell_h, g9_160.has_panel()),
        (10, 5, true)
    );
    assert_eq!(
        (g9_130.cell_w, g9_130.cell_h, g9_130.has_panel()),
        (8, 4, true)
    );
    assert_eq!(
        (g9_100.cell_w, g9_100.cell_h, g9_100.has_panel()),
        (6, 3, true)
    );
    assert_eq!(
        (g9_80.cell_w, g9_80.cell_h, g9_80.has_panel()),
        (4, 2, true)
    );

    let g13_160 = compute_layout_for(160, 50, 13, 13, true).expect("13x13 160x50");
    let g13_100 = compute_layout_for(100, 32, 13, 13, true).expect("13x13 100x32");
    let g19_160 = compute_layout_for(160, 50, 19, 19, true).expect("19x19 160x50");
    let g19_100 = compute_layout_for(100, 32, 19, 19, true).expect("19x19 100x32");
    let g19_80 = compute_layout_for(80, 24, 19, 19, true).expect("19x19 80x24");
    assert_eq!((g13_160.cell_w, g13_160.cell_h), (6, 3));
    assert_eq!((g13_100.cell_w, g13_100.cell_h), (4, 2));
    assert_eq!((g19_160.cell_w, g19_160.cell_h), (4, 2));
    assert_eq!((g19_100.cell_w, g19_100.cell_h), (3, 1));
    assert_eq!((g19_80.cell_w, g19_80.cell_h), (2, 1));

    let mut app9 = new_game_app(GameKind::Go, 9, None);
    assert!(app9.handle_key(KeyEvent::SelectConfirm));
    for &(w, h) in &[(160u16, 50u16), (130, 42), (100, 32), (80, 24)] {
        let frame = snap_text(&mut app9, w, h);
        assert!(frame.contains('['), "cursor bracket missing at {w}x{h}");
        assert!(frame.contains(']'), "cursor bracket missing at {w}x{h}");
        assert!(
            frame.contains('◉'),
            "last-move marker erased by cursor at {w}x{h}"
        );
    }

    let mut app19 = new_game_app(GameKind::Go, 19, None);
    assert!(app19.handle_key(KeyEvent::SelectConfirm));
    assert!(app19.handle_key(KeyEvent::Right));
    assert!(app19.handle_key(KeyEvent::SelectConfirm));
    let compact19 = snap_text(&mut app19, 100, 32);
    assert!(compact19.contains('●'));
    assert!(compact19.contains('◉'));
    assert!(!compact19.contains('○'));
    assert!(!compact19.contains('╋'));
}

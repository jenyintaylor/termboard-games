//! Integration tests for dark-square shading, legal-target navigation, right panel, and help.

use termchess::chess::{ChessGame, ChessPiece, ChessPieceKind};
use termchess::core::{
    Action, Coord, Game, GameMode, HumanPlayer, MatchSession, Piece, Player, Side,
};
use termchess::tui::boards::DARK_SQUARE_BG;
use termchess::tui::render::compute_layout_for;
use termchess::tui::{
    Color, FocusTarget, GlyphMode, KeyEvent, PanelSection, PanelState, SessionFactory, TuiApp,
    TuiConfig,
};

struct PreplayedFactory {
    fen: Option<String>,
    moves: Vec<(Coord, Coord, Option<u8>)>,
}

impl SessionFactory for PreplayedFactory {
    fn create_session(&self, mode: GameMode) -> MatchSession {
        let mut game = match &self.fen {
            Some(f) => ChessGame::from_fen(f).expect("valid FEN"),
            None => ChessGame::new(),
        };
        for &(from, to, promotion) in &self.moves {
            game.apply_action(Action::Move {
                from,
                to,
                promotion,
            })
            .expect("valid preplayed move");
        }
        let p1: Box<dyn Player> = Box::new(HumanPlayer::new("White", Side::First));
        let p2: Box<dyn Player> = Box::new(HumanPlayer::new("Black", Side::Second));
        MatchSession::new(Box::new(game), p1, p2, mode)
    }
}

fn new_app(
    fen: Option<&str>,
    moves: Vec<(Coord, Coord, Option<u8>)>,
    glyphs: GlyphMode,
    w: u16,
    h: u16,
) -> TuiApp<PreplayedFactory> {
    TuiApp::new(
        PreplayedFactory {
            fen: fen.map(str::to_string),
            moves,
        },
        TuiConfig {
            mode: GameMode::HvH,
            glyphs,
            flipped: false,
            eve_delay_ms: 0,
        },
        w,
        h,
    )
}

fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            let _ = chars.next();
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[test]
fn chess_piece_material_values_match_standard_points() {
    let cases = [
        (ChessPieceKind::Pawn, 1u16),
        (ChessPieceKind::Knight, 3),
        (ChessPieceKind::Bishop, 3),
        (ChessPieceKind::Rook, 5),
        (ChessPieceKind::Queen, 9),
        (ChessPieceKind::King, 0),
    ];
    for (kind, expected) in cases {
        let piece = ChessPiece::new(Side::First, kind);
        assert_eq!(piece.material_value(), expected);
        assert_eq!(piece.to_view().value, expected);
    }
}

#[test]
fn shaded_dark_squares_emit_dark_bg_and_grid_at_every_supported_tier() {
    let dark_code = match DARK_SQUARE_BG {
        Color::Indexed(n) => format!("48;5;{n}"),
        _ => panic!("expected indexed dark square bg"),
    };
    for &(w, h) in &[(160, 50), (130, 42), (100, 32), (80, 24), (30, 21)] {
        let mut app = new_app(None, vec![], GlyphMode::Nerd, w, h);
        let raw = String::from_utf8(app.render_snapshot(w, h).to_vec()).expect("utf8");
        assert!(raw.contains(&dark_code), "missing {dark_code} at {w}x{h}");
        let layout = compute_layout_for(w, h, 8, 8, false).expect("fits");
        assert!(layout.grid_lines, "expected grid lines at {w}x{h}");
        let plain = strip_ansi(&raw);
        assert!(plain.contains('┌') && plain.contains('┼') && plain.contains('┘'));
    }
}

#[test]
fn legal_target_navigation_dedups_promos_and_respects_board_flip() {
    let mut app = new_app(
        Some("4k3/p7/8/8/3N4/8/P7/4K3 w - - 0 1"),
        vec![],
        GlyphMode::Ascii,
        100,
        32,
    );
    while app.cursor().row > 4 {
        app.handle_key(KeyEvent::Up);
    }
    while app.cursor().col > 3 {
        app.handle_key(KeyEvent::Left);
    }
    assert_eq!(app.cursor(), Coord::new(4, 3));

    app.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(app.selected(), Some(Coord::new(4, 3)));
    let origin = Coord::new(4, 3);
    assert_ne!(app.cursor(), origin);

    app.handle_key(KeyEvent::Right);
    let after_right = app.cursor();
    assert_ne!(after_right, origin);
    app.handle_key(KeyEvent::FlipBoard);
    app.handle_key(KeyEvent::Left);
    assert!(app.cursor().col >= after_right.col);

    app.handle_key(KeyEvent::Escape);
    assert_eq!(app.selected(), None);
    assert_eq!(app.cursor(), origin);
    assert_eq!(app.panel().focus, FocusTarget::Board);

    let mut promo = new_app(
        Some("4k3/P7/8/8/8/8/8/4K3 w - - 0 1"),
        vec![],
        GlyphMode::Ascii,
        100,
        32,
    );
    while promo.cursor().row > 1 {
        promo.handle_key(KeyEvent::Up);
    }
    while promo.cursor().col > 0 {
        promo.handle_key(KeyEvent::Left);
    }
    promo.handle_key(KeyEvent::SelectConfirm);
    assert_eq!(promo.cursor(), Coord::new(0, 0));
    assert!(promo.status_note().contains("(1 legal)"));
    promo.handle_key(KeyEvent::Up);
    assert_eq!(promo.cursor(), Coord::new(0, 0));
    promo.handle_key(KeyEvent::Down);
    assert_eq!(promo.cursor(), Coord::new(0, 0));
}

#[test]
fn panel_focus_expand_captures_and_resize_hide_behave_consistently() {
    let moves = vec![
        (Coord::new(6, 4), Coord::new(4, 4), None),
        (Coord::new(1, 3), Coord::new(3, 3), None),
        (Coord::new(4, 4), Coord::new(3, 3), None),
    ];
    let mut app = new_app(None, moves, GlyphMode::Ascii, 100, 32);
    assert!(app.panel().visible);
    assert_eq!(app.panel().focus, FocusTarget::Board);

    let base = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(base.contains("STATS & SCORE"));
    assert!(base.contains("CAPTURED"));
    assert!(base.contains("LAST EVENT"));
    assert!(base.contains("HISTORY"));
    assert!(base.contains("White: px1 (+1)"));
    assert!(base.contains("Black: none"));
    assert!(base.contains("W: Q 1 R 2 N 2 B 2 P 8 K 1"));
    assert!(base.contains("B: q 1 r 2 n 2 b 2 p 7 k 1"));
    assert!(base.contains("exd5"));

    app.handle_key(KeyEvent::FocusRight);
    assert_eq!(app.panel().focus, FocusTarget::Panel);
    assert_eq!(app.panel().section, PanelSection::History);
    app.handle_key(KeyEvent::FocusUp);
    assert_eq!(app.panel().section, PanelSection::LastEvent);
    app.handle_key(KeyEvent::FocusUp);
    assert_eq!(app.panel().section, PanelSection::Captured);
    app.handle_key(KeyEvent::FocusUp);
    assert_eq!(app.panel().section, PanelSection::Stats);
    app.handle_key(KeyEvent::FocusUp);
    assert_eq!(app.panel().section, PanelSection::Stats);

    app.handle_key(KeyEvent::SelectConfirm);
    assert!(app.panel().expanded);
    let stats = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(stats.contains("STATS & SCORE [-]"));
    assert!(stats.contains("Material White:39 Black:38"));
    assert!(stats.contains("Balance  +1 White"));
    assert!(stats.contains("Piece         W   B  Val"));
    assert!(stats.contains("Q Queen       1   1    9"));

    app.handle_key(KeyEvent::FocusDown);
    assert_eq!(app.panel().section, PanelSection::Captured);
    let caps = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(caps.contains("CAPTURED [-]"));
    assert!(caps.contains("White: 1 pcs (+1 pts)"));
    assert!(caps.contains("exd5"));

    app.handle_key(KeyEvent::Unselect);
    assert!(!app.panel().expanded);
    assert_eq!(app.panel().focus, FocusTarget::Panel);

    app.handle_key(KeyEvent::SelectConfirm);
    let _ = app.render_snapshot(80, 24);
    assert!(!app.panel().visible);
    assert!(!app.panel().expanded);
    assert_eq!(app.panel().focus, FocusTarget::Board);

    app.handle_key(KeyEvent::FocusRight);
    assert_eq!(app.panel().focus, FocusTarget::Board);

    app.handle_key(KeyEvent::ToggleHelp);
    let help = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(help.contains("H J K L"));
    assert!(help.contains("HvH/EvH/EvE"));
    assert!(help.contains("legal targets"));
}

#[test]
fn history_panel_auto_follows_overflows_and_clamps_manual_scroll() {
    let moves = vec![
        (Coord::new(6, 4), Coord::new(4, 4), None),
        (Coord::new(1, 4), Coord::new(3, 4), None),
        (Coord::new(6, 3), Coord::new(4, 3), None),
        (Coord::new(1, 3), Coord::new(3, 3), None),
        (Coord::new(4, 4), Coord::new(3, 3), None),
        (Coord::new(0, 3), Coord::new(3, 3), None),
        (Coord::new(6, 0), Coord::new(5, 0), None),
        (Coord::new(1, 0), Coord::new(2, 0), None),
        (Coord::new(6, 1), Coord::new(5, 1), None),
        (Coord::new(1, 1), Coord::new(2, 1), None),
        (Coord::new(6, 2), Coord::new(5, 2), None),
        (Coord::new(1, 2), Coord::new(2, 2), None),
        (Coord::new(6, 5), Coord::new(5, 5), None),
        (Coord::new(1, 5), Coord::new(2, 5), None),
        (Coord::new(6, 6), Coord::new(5, 6), None),
        (Coord::new(1, 6), Coord::new(2, 6), None),
        (Coord::new(6, 7), Coord::new(5, 7), None),
        (Coord::new(1, 7), Coord::new(2, 7), None),
        (Coord::new(5, 0), Coord::new(4, 0), None),
        (Coord::new(2, 0), Coord::new(3, 0), None),
        (Coord::new(5, 1), Coord::new(4, 1), None),
        (Coord::new(2, 1), Coord::new(3, 1), None),
    ];

    let mut app = new_app(None, moves, GlyphMode::Ascii, 100, 32);
    let bottom = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(bottom.contains("HISTORY [3-11/11]"));

    app.handle_key(KeyEvent::FocusRight);
    assert!(app.panel().history_auto_follow);
    app.handle_key(KeyEvent::Up);
    assert!(!app.panel().history_auto_follow);
    let up_once = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(up_once.contains("HISTORY [2-10/11]"));

    for _ in 0..10 {
        app.handle_key(KeyEvent::Up);
    }
    let at_top = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(at_top.contains("HISTORY [1-9/11]"));

    for _ in 0..10 {
        app.handle_key(KeyEvent::Down);
    }
    assert!(app.panel().history_auto_follow);
    let back_bot = strip_ansi(std::str::from_utf8(app.render_snapshot(100, 32)).expect("utf8"));
    assert!(back_bot.contains("HISTORY [3-11/11]"));

    let mut state = PanelState::new(true);
    state.scroll_by(-5, 3, 9);
    assert_eq!(state.effective_scroll(PanelSection::History, 3, 9), 0);
    state.scroll_by(50, 11, 9);
    assert_eq!(state.effective_scroll(PanelSection::History, 11, 9), 2);
}

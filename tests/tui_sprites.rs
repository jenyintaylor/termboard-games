//! Unit tests covering resolution-matched chess sprite masks and full-height rasterization.

use termchess::chess::sprites::{chess_sprite, chess_sprite_masks};
use termchess::chess::{ChessPiece, ChessPieceKind};
use termchess::core::{Piece, Side};
use termchess::go::sprites::{go_stone_masks, go_stone_sprite};
use termchess::go::GoStone;
use termchess::shogi::sprites::{shogi_sprite, shogi_sprite_masks};
use termchess::shogi::{ShogiPiece, ShogiPieceKind};
use termchess::tui::sprites::{render_sprite, render_sprite_ex, SpriteOptions};
use termchess::tui::surface::{Color, ScreenBuffer, Style};

const ALL_KINDS: [ChessPieceKind; 6] = [
    ChessPieceKind::King,
    ChessPieceKind::Queen,
    ChessPieceKind::Rook,
    ChessPieceKind::Bishop,
    ChessPieceKind::Knight,
    ChessPieceKind::Pawn,
];

#[test]
fn chess_sprite_for_selects_exact_resolution_and_falls_back() {
    let white_king = ChessPiece::new(Side::First, ChessPieceKind::King).to_view();
    let black_king = ChessPiece::new(Side::Second, ChessPieceKind::King).to_view();

    let m3 = white_king.sprite_for(6, 3).expect("12x6 mask");
    assert_eq!((m3.width, m3.height), (12, 6));
    assert_eq!(m3, black_king.sprite_for(6, 3).expect("shared silhouette"));

    let m4 = white_king.sprite_for(8, 4).expect("16x8 mask");
    assert_eq!((m4.width, m4.height), (16, 8));

    let m5 = white_king.sprite_for(10, 5).expect("fallback mask");
    assert_eq!(m5, chess_sprite(ChessPieceKind::King));
    assert_eq!((m5.width, m5.height), (16, 8));
}

#[test]
fn chess_masks_are_distinct_and_preserve_pawn_height_hierarchy() {
    for kind in ALL_KINDS {
        let masks = chess_sprite_masks(kind);
        assert_eq!(masks.len(), 2);
        let (w12, h12) = (masks[0].width as usize, masks[0].height as usize);
        let (w16, h16) = (masks[1].width as usize, masks[1].height as usize);
        assert_eq!((w12, h12), (12, 6));
        assert_eq!((w16, h16), (16, 8));
        assert!(masks[0].samples.iter().any(|&v| v > 0));
        assert!(masks[1].samples.iter().any(|&v| v > 0));
        if kind == ChessPieceKind::Pawn {
            assert!(masks[0].samples[..w12].iter().all(|&v| v == 0));
            assert!(masks[1].samples[..w16].iter().all(|&v| v == 0));
        } else {
            assert!(masks[0].samples[..w12].iter().any(|&v| v > 0));
            assert!(masks[1].samples[..w16].iter().any(|&v| v > 0));
        }
    }

    for (i, &kind_a) in ALL_KINDS.iter().enumerate() {
        for &kind_b in ALL_KINDS.iter().skip(i + 1) {
            let a = chess_sprite_masks(kind_a);
            let b = chess_sprite_masks(kind_b);
            assert_ne!(a[0].samples, b[0].samples);
            assert_ne!(a[1].samples, b[1].samples);
        }
    }
}

#[test]
fn render_sprite_uses_full_vertical_cell_budget_without_top_padding() {
    let mut buf = ScreenBuffer::new(16, 8);
    let king = ChessPiece::new(Side::First, ChessPieceKind::King).to_view();
    let bg = Color::Indexed(236);
    let style = Style::plain().bold();

    let m3 = king.sprite_for(6, 3).expect("12x6 mask");
    render_sprite(&mut buf, m3, 0, 0, 6, 3, style, bg);
    assert_eq!(buf.back_cell(2, 0).expect("row 0 cell").ch, '▟');
    assert_eq!(buf.back_cell(3, 0).expect("row 0 cell").ch, '▙');
    assert_eq!(buf.back_cell(0, 0).expect("bg cell").style.bg, bg);

    buf.clear(Style::plain());
    let m4 = king.sprite_for(8, 4).expect("16x8 mask");
    render_sprite(&mut buf, m4, 0, 0, 8, 4, style, bg);
    assert_eq!(buf.back_cell(3, 0).expect("row 0 cell").ch, '▟');
    assert_eq!(buf.back_cell(4, 0).expect("row 0 cell").ch, '▙');
    assert_eq!(buf.back_cell(3, 3).expect("row 3 cell").ch, '█');
}

#[test]
fn shogi_masks_are_single_source_distinct_and_flip_vertically() {
    let base_kinds = [
        ShogiPieceKind::King,
        ShogiPieceKind::Rook,
        ShogiPieceKind::Bishop,
        ShogiPieceKind::Gold,
        ShogiPieceKind::Silver,
        ShogiPieceKind::Knight,
        ShogiPieceKind::Lance,
        ShogiPieceKind::Pawn,
    ];
    for kind in base_kinds {
        let masks = shogi_sprite_masks(kind);
        assert_eq!(masks.len(), 2);
        assert_eq!((masks[0].width, masks[0].height), (12, 6));
        assert_eq!((masks[1].width, masks[1].height), (16, 8));
        let sente = ShogiPiece::new(Side::First, kind).to_view();
        let gote = ShogiPiece::new(Side::Second, kind).to_view();
        assert!(sente.directional && gote.directional);
        assert_eq!(sente.sprite_for(6, 3), gote.sprite_for(6, 3));
        assert_eq!(sente.sprite_for(8, 4), Some(shogi_sprite(kind)));
        if kind == ShogiPieceKind::Pawn {
            assert!(masks[0].samples[..12].iter().all(|&v| v == 0));
            assert!(masks[1].samples[..16].iter().all(|&v| v == 0));
        } else {
            assert!(masks[0].samples[..12].iter().any(|&v| v > 0));
            assert!(masks[1].samples[..16].iter().any(|&v| v > 0));
        }
    }
    for (i, &a) in base_kinds.iter().enumerate() {
        for &b in base_kinds.iter().skip(i + 1) {
            assert_ne!(
                shogi_sprite_masks(a)[0].samples,
                shogi_sprite_masks(b)[0].samples
            );
            assert_ne!(
                shogi_sprite_masks(a)[1].samples,
                shogi_sprite_masks(b)[1].samples
            );
        }
    }
    assert_eq!(
        shogi_sprite_masks(ShogiPieceKind::Dragon),
        shogi_sprite_masks(ShogiPieceKind::Rook)
    );
    assert_eq!(
        shogi_sprite_masks(ShogiPieceKind::Tokin),
        shogi_sprite_masks(ShogiPieceKind::Pawn)
    );

    let king = ShogiPiece::new(Side::First, ShogiPieceKind::King).to_view();
    let m3 = king.sprite_for(6, 3).expect("12x6 shogi king");
    let mut up = ScreenBuffer::new(6, 3);
    render_sprite_ex(
        &mut up,
        m3,
        0,
        0,
        6,
        3,
        Style::plain().bold(),
        Color::Default,
        SpriteOptions {
            flip_y: false,
            transparent_empty: false,
        },
    );
    assert_eq!(up.back_cell(2, 0).expect("up apex").ch, '▟');
    assert_eq!(up.back_cell(0, 2).expect("up base").ch, '█');

    let mut down = ScreenBuffer::new(6, 3);
    render_sprite_ex(
        &mut down,
        m3,
        0,
        0,
        6,
        3,
        Style::plain().bold(),
        Color::Default,
        SpriteOptions {
            flip_y: true,
            transparent_empty: false,
        },
    );
    assert_eq!(down.back_cell(0, 0).expect("down base").ch, '█');
    assert_eq!(down.back_cell(2, 2).expect("down apex").ch, '▜');
}

#[test]
fn go_stone_masks_match_all_sprite_tiers_and_preserve_underlying_grid() {
    let masks = go_stone_masks();
    assert_eq!(masks.len(), 3);
    assert_eq!((masks[0].width, masks[0].height), (8, 4));
    assert_eq!((masks[1].width, masks[1].height), (12, 6));
    assert_eq!((masks[2].width, masks[2].height), (16, 8));

    let black = GoStone::black().to_view();
    let white = GoStone::white().to_view();
    assert_eq!(black.sprite_for(4, 2), white.sprite_for(4, 2));
    assert_eq!(black.sprite_for(6, 3), white.sprite_for(6, 3));
    assert_eq!(black.sprite_for(8, 4), Some(go_stone_sprite()));

    let mut buf = ScreenBuffer::new(8, 4);
    buf.put(0, 0, '┌', Style::plain().dim());
    buf.put(7, 3, '┘', Style::plain().dim());
    render_sprite_ex(
        &mut buf,
        go_stone_sprite(),
        0,
        0,
        8,
        4,
        Style::plain().bold(),
        Color::Default,
        SpriteOptions {
            flip_y: false,
            transparent_empty: true,
        },
    );
    assert_eq!(buf.back_cell(0, 0).expect("transparent corner").ch, '┌');
    assert_eq!(buf.back_cell(7, 3).expect("transparent corner").ch, '┘');
    assert_eq!(buf.back_cell(3, 1).expect("solid stone core").ch, '█');
}

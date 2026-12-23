//! Unit tests covering resolution-matched chess sprite masks and full-height rasterization.

use termchess::chess::sprites::{chess_sprite, chess_sprite_masks};
use termchess::chess::{ChessPiece, ChessPieceKind};
use termchess::core::{Piece, Side};
use termchess::tui::sprites::render_sprite;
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

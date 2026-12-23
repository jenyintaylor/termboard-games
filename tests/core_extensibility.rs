//! Integration tests proving `src/core` supports Chess, Shogi, and Go topologies cleanly.

use termchess::core::{
    Action, ActionList, Board, BoardGeometry, Coord, GameMode, GridBoard, HumanPlayer, InlineText,
    Piece, Player, PlayerKind, SearchLimits, Side, TopologyKind,
};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct ShogiProbePiece {
    side: Side,
    promoted: bool,
}

impl Piece for ShogiProbePiece {
    fn side(&self) -> Side {
        self.side
    }

    fn kind_id(&self) -> u8 {
        if self.promoted {
            1
        } else {
            0
        }
    }

    fn symbol_unicode(&self) -> &'static str {
        if self.promoted {
            "と"
        } else {
            "歩"
        }
    }

    fn symbol_ascii(&self) -> char {
        if self.promoted {
            '+'
        } else {
            'P'
        }
    }

    fn name(&self) -> &'static str {
        if self.promoted {
            "Tokin"
        } else {
            "Pawn"
        }
    }

    fn is_promoted(&self) -> bool {
        self.promoted
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct GoProbeStone {
    side: Side,
}

impl Piece for GoProbeStone {
    fn side(&self) -> Side {
        self.side
    }

    fn kind_id(&self) -> u8 {
        0
    }

    fn symbol_unicode(&self) -> &'static str {
        match self.side {
            Side::First => "●",
            Side::Second => "○",
        }
    }

    fn symbol_ascii(&self) -> char {
        match self.side {
            Side::First => 'X',
            Side::Second => 'O',
        }
    }

    fn name(&self) -> &'static str {
        "Stone"
    }
}

#[test]
fn grid_board_supports_shogi_9x9_and_promoted_pieces() {
    let geom = BoardGeometry::new(9, 9, TopologyKind::Cells);
    let mut board = GridBoard::<ShogiProbePiece, 81>::new(geom);
    let c = Coord::new(2, 4);
    let promoted_pawn = ShogiProbePiece {
        side: Side::First,
        promoted: true,
    };
    assert_eq!(board.set(c, Some(promoted_pawn)), None);
    assert_eq!(board.occupied_count(), 1);
    let dyn_board: &dyn Board = &board;
    let view = dyn_board.piece_at_view(c).expect("piece view present");
    assert!(view.promoted);
    assert_eq!(view.unicode, "と");
    assert_eq!(view.nerd, "と");
    assert!(view.sprite.is_none());
    assert_eq!(dyn_board.geometry().rows, 9);
    assert_eq!(dyn_board.geometry().cols, 9);
}

#[test]
fn grid_board_supports_go_19x19_intersections() {
    let geom = BoardGeometry::new(19, 19, TopologyKind::Intersections);
    let mut board = GridBoard::<GoProbeStone, 361>::new(geom);
    let tengen = Coord::new(9, 9);
    let corner = Coord::new(18, 18);
    board.set(tengen, Some(GoProbeStone { side: Side::First }));
    board.set(corner, Some(GoProbeStone { side: Side::Second }));
    assert_eq!(board.occupied_count(), 2);
    let dyn_board: &dyn Board = &board;
    assert_eq!(dyn_board.geometry().topology, TopologyKind::Intersections);
    assert_eq!(dyn_board.piece_at_view(tengen).map(|v| v.ascii), Some('X'));
    assert_eq!(dyn_board.piece_at_view(corner).map(|v| v.ascii), Some('O'));
    assert!(!dyn_board.in_bounds(Coord::new(19, 0)));
}

#[test]
fn action_list_respects_fixed_capacity_without_growth() {
    let mut list = ActionList::<4>::new();
    for i in 0..4u8 {
        assert!(list.push(Action::Place {
            at: Coord::new(0, i)
        }));
    }
    assert_eq!(list.len(), 4);
    assert!(!list.push(Action::Pass));
    assert_eq!(list.len(), 4);
    list.clear();
    assert!(list.is_empty());
}

#[test]
fn inline_text_truncates_on_utf8_boundaries() {
    let mut buf = InlineText::<5>::new();
    buf.push_str("♔♕");
    assert_eq!(buf.as_str(), "♔");
    assert_eq!(buf.len(), 3);
}

#[test]
fn modes_and_search_limits_enforce_bounds() {
    assert_eq!(GameMode::HvH.side_kind(Side::First), PlayerKind::Human);
    assert_eq!(GameMode::HvH.side_kind(Side::Second), PlayerKind::Human);
    let evh_white = GameMode::EvH {
        human_side: Side::First,
    };
    assert_eq!(evh_white.side_kind(Side::First), PlayerKind::Human);
    assert_eq!(evh_white.side_kind(Side::Second), PlayerKind::Agent);
    assert_eq!(GameMode::EvE.side_kind(Side::First), PlayerKind::Agent);
    assert_eq!(GameMode::EvE.side_kind(Side::Second), PlayerKind::Agent);
    assert_eq!(view_value_default(), 0);

    let clamped = SearchLimits {
        max_depth: 0,
        max_time_ms: 1,
        max_nodes: 0,
    }
    .clamped();
    assert_eq!(clamped.max_depth, 1);
    assert_eq!(clamped.max_time_ms, 10);

    let human = HumanPlayer::new("Tester", Side::First);
    assert_eq!(human.name(), "Tester");
    assert_eq!(human.kind(), PlayerKind::Human);
    assert_eq!(human.side(), Side::First);
}

fn view_value_default() -> u16 {
    GoProbeStone { side: Side::First }.to_view().value
}

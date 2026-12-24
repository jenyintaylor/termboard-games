//! Static Chess instructions document and catalog descriptor owned by `src/chess/`.

use crate::core::{GameDescriptor, GameInstructions, InstructionSection};

const SECTIONS: &[InstructionSection] = &[
    InstructionSection {
        heading: "OBJECTIVE",
        lines: &[
            "Checkmate the opponent's King so it is in check with no legal escape.",
            "White moves first and Black moves second on an 8x8 checkered board.",
            "Draws occur by Stalemate, Threefold Repetition, 50-Move Rule, or Insufficient Material.",
        ],
    },
    InstructionSection {
        heading: "PIECES & MOVEMENT",
        lines: &[
            "- King: moves 1 square in any direction; may never move into check.",
            "- Queen: slides any distance along ranks, files, or diagonals.",
            "- Rook: slides any distance along ranks or files.",
            "- Bishop: slides any distance along diagonals.",
            "- Knight: leaps in an L-shape (2 + 1 squares) and jumps over pieces.",
            "- Pawn: advances 1 square (or 2 from its starting rank) and captures 1 square diagonally forward.",
        ],
    },
    InstructionSection {
        heading: "SPECIAL RULES",
        lines: &[
            "- Castling: move the King 2 squares toward an unmoved Rook when squares between are empty and the King does not start in, pass through, or land in check.",
            "- En Passant: immediately after an enemy Pawn advances 2 squares beside your Pawn, capture it diagonally on the skipped square.",
            "- Promotion: a Pawn reaching the far rank promotes to Queen, Rook, Bishop, or Knight (choose via 1-4 or q/r/b/n).",
        ],
    },
    InstructionSection {
        heading: "CONTROLS",
        lines: &[
            "- h j k l / Arrows: move board cursor, step legal targets while selected, or scroll a focused panel.",
            "- Space: select piece under cursor, confirm target square, or expand focused panel section.",
            "- u / Esc: unselect piece, collapse panel, or close dialogs.",
            "- H J K L: switch focus between the board (H) and right panel sections (L, J, K).",
            "- m: switch mode (HvH / EvH / EvE)   p / n / [ / ]: EvE pause, step, speed.",
            "- f: flip board   r: restart   g: main menu   i: instructions   ?: help   q: quit.",
        ],
    },
];

/// Static Chess instructions page rendered polymorphically by the TUI viewer.
pub static CHESS_INSTRUCTIONS: GameInstructions = GameInstructions {
    tab_label: "Chess",
    title: "Chess — Rules & Controls",
    subtitle: "Classic 8x8 Western Chess with FIDE rules and alpha-beta engine",
    sections: SECTIONS,
};

/// Static catalog entry registering Chess in the multi-game Main Menu.
pub static CHESS_DESCRIPTOR: GameDescriptor = GameDescriptor {
    id: "chess",
    title: "Chess",
    subtitle: "8x8 FIDE Chess with castling, en passant & engine",
    first_side: "White",
    second_side: "Black",
    board_sizes: &[],
    default_board_size: 8,
    instructions: &CHESS_INSTRUCTIONS,
};

//! Static Shogi instructions document and catalog descriptor owned by `src/shogi/`.

use crate::core::{GameDescriptor, GameInstructions, InstructionSection};

const SECTIONS: &[InstructionSection] = &[
    InstructionSection {
        heading: "OBJECTIVE",
        lines: &[
            "Checkmate the opponent's King on a 9x9 board (files 9-1, ranks a-i).",
            "Sente (white koma pointing up) moves first; Gote (cyan koma pointing down) moves second.",
            "Fourfold repetition of the exact board, hands, and turn (Sennichite) ends in a draw.",
        ],
    },
    InstructionSection {
        heading: "PIECES & MOVEMENT",
        lines: &[
            "- King (K): 1 step in any of the 8 directions.",
            "- Rook (R): slides orthogonally. Promotes to Dragon (+R: adds 1 diagonal step).",
            "- Bishop (B): slides diagonally. Promotes to Horse (+B: adds 1 orthogonal step).",
            "- Gold (G): 1 step orthogonally or diagonally forward (cannot promote).",
            "- Silver (S): 1 step diagonally or straight forward. Promotes to Gold movement (+S).",
            "- Knight (N): leaps 2 forward and 1 sideways. Promotes to Gold movement (+N).",
            "- Lance (L): slides straight forward only. Promotes to Gold movement (+L).",
            "- Pawn (P): moves and captures 1 step straight forward. Promotes to Tokin (+P, Gold).",
        ],
    },
    InstructionSection {
        heading: "PROMOTION ZONE",
        lines: &[
            "- The far 3 ranks form your promotion zone (ranks a-c for Sente, g-i for Gote, marked by •).",
            "- Moving into, inside, or out of the zone lets eligible pieces promote (vermilion +token).",
            "- Promotion is mandatory if an unpromoted Pawn/Lance reaches the last rank or a Knight reaches the last 2 ranks (dead ranks).",
        ],
    },
    InstructionSection {
        heading: "CAPTURES & HAND DROPS",
        lines: &[
            "- Captured enemy pieces flip to your side, demote, and appear in the IN HAND panel.",
            "- Instead of moving a board piece, drop any piece from your hand onto an empty square:",
            "- Nifu: you may not drop a Pawn on a file where you already have an unpromoted Pawn.",
            "- Dead Rank: you may not drop a Pawn/Lance on the far rank or a Knight on the far 2 ranks.",
            "- Uchifuzume: you may not drop a Pawn to deliver immediate checkmate.",
        ],
    },
    InstructionSection {
        heading: "CONTROLS",
        lines: &[
            "- h j k l / Arrows: move cursor or step strictly across legal move / drop targets.",
            "- Space: select piece / confirm move or drop. Choose promotion with 1/p (promote) or 2/k (keep).",
            "- d: open Hand drop picker (1-7 or j/k + Space), then hjkl + Space on highlighted drop squares.",
            "- u / Esc: cancel selection, cancel drop mode, collapse panel, or close modal.",
            "- H J K L: focus board / right panel (IN HAND, STATS, HISTORY). g: menu   i: rules   ?: help.",
        ],
    },
];

/// Static Shogi instructions page rendered polymorphically by the TUI viewer.
pub static SHOGI_INSTRUCTIONS: GameInstructions = GameInstructions {
    tab_label: "Shogi",
    title: "Shogi — Rules & Controls",
    subtitle: "9x9 Japanese Chess with promotion zones, captures-to-hand & drops",
    sections: SECTIONS,
};

/// Static catalog entry registering Shogi in the multi-game Main Menu.
pub static SHOGI_DESCRIPTOR: GameDescriptor = GameDescriptor {
    id: "shogi",
    title: "Shogi",
    subtitle: "9x9 Japanese Chess with promotions and hand drops",
    first_side: "Sente",
    second_side: "Gote",
    board_sizes: &[],
    default_board_size: 9,
    instructions: &SHOGI_INSTRUCTIONS,
};

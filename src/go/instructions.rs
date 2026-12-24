//! Static Go instructions document and catalog descriptor owned by `src/go/`.

use crate::core::{GameDescriptor, GameInstructions, InstructionSection};

const BOARD_SIZES: &[u8] = &[9, 13, 19];

const SECTIONS: &[InstructionSection] = &[
    InstructionSection {
        heading: "OBJECTIVE",
        lines: &[
            "Surround more total area (stones on board + enclosed empty territory) than your opponent.",
            "Play on 9x9, 13x13, or 19x19 intersections (columns A-T skipping I; hoshi star points marked ╋).",
            "Black (● cyan) moves first; White (○ white) moves second and receives +6.5 komi.",
        ],
    },
    InstructionSection {
        heading: "LIBERTIES & CAPTURES",
        lines: &[
            "- Stones are placed directly on empty intersections and never move once placed.",
            "- Orthogonally connected stones of the same color form a group; adjacent empty points are its liberties.",
            "- Filling the final liberty of an enemy group captures and removes those stones as prisoners.",
        ],
    },
    InstructionSection {
        heading: "SUICIDE & SUPERKO",
        lines: &[
            "- Suicide is illegal: you may not place a stone that leaves your own group with 0 liberties unless the placement immediately captures enemy stones.",
            "- Positional Superko: you may not play a move that recreates any previously seen board stone configuration.",
        ],
    },
    InstructionSection {
        heading: "PASSING & TROMP-TAYLOR SCORING",
        lines: &[
            "- Press x at any turn to pass when no profitable play remains.",
            "- Two consecutive passes end the match and trigger exact Tromp-Taylor area scoring.",
            "- Each side scores living stones + empty intersections strictly surrounded by their color; White adds +6.5 komi.",
            "- The right panel displays live area estimates, komi, dame, and prisoner counts throughout the game.",
        ],
    },
    InstructionSection {
        heading: "CONTROLS",
        lines: &[
            "- h j k l / Arrows: move intersection cursor or scroll focused panel.",
            "- Space: place stone directly at the cursor intersection.",
            "- x: pass turn (two consecutive passes score and finish the match).",
            "- H J K L: focus board / right panel (STATS & SCORE, PRISONERS, HISTORY).",
            "- m: mode switcher   f: flip   r: restart   g: main menu   i: instructions   ?: help   q: quit.",
        ],
    },
];

/// Static Go instructions page rendered polymorphically by the TUI viewer.
pub static GO_INSTRUCTIONS: GameInstructions = GameInstructions {
    tab_label: "Go",
    title: "Go — Rules & Controls",
    subtitle: "9x9 / 13x13 / 19x19 Go with superko, captures & Tromp-Taylor +6.5 komi",
    sections: SECTIONS,
};

/// Static catalog entry registering Go in the multi-game Main Menu.
pub static GO_DESCRIPTOR: GameDescriptor = GameDescriptor {
    id: "go",
    title: "Go",
    subtitle: "9x9 / 13x13 / 19x19 Go with superko & +6.5 komi",
    first_side: "Black",
    second_side: "White",
    board_sizes: BOARD_SIZES,
    default_board_size: 9,
    instructions: &GO_INSTRUCTIONS,
};

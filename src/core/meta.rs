//! Polymorphic static game catalog descriptors, instructions, and live telemetry views.

use super::action::InlineText;

/// One titled section inside a game's scrollable instructions document.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct InstructionSection {
    /// Section heading displayed in accent color.
    pub heading: &'static str,
    /// Paragraph or bullet lines belonging to this section.
    pub lines: &'static [&'static str],
}

/// Complete game-owned instructions page rendered polymorphically by the TUI.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GameInstructions {
    /// Compact tab title (e.g. `"Chess"`, `"Shogi"`, `"Go"`).
    pub tab_label: &'static str,
    /// Full document title displayed in the viewer header.
    pub title: &'static str,
    /// One-line tagline summarizing the game.
    pub subtitle: &'static str,
    /// Ordered sections teaching objective, rules, edge cases, and controls.
    pub sections: &'static [InstructionSection],
}

/// Static catalog descriptor exposed by a concrete game for Main Menu and Instructions.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GameDescriptor {
    /// Canonical lowercase CLI identifier (e.g. `"chess"`, `"shogi"`, `"go"`).
    pub id: &'static str,
    /// Display title shown in menus and headers.
    pub title: &'static str,
    /// Short one-line description shown under the menu selector.
    pub subtitle: &'static str,
    /// Display name for `Side::First`.
    pub first_side: &'static str,
    /// Display name for `Side::Second`.
    pub second_side: &'static str,
    /// Optional selectable square board sizes (empty for fixed-size games).
    pub board_sizes: &'static [u8],
    /// Default board dimension used when launching this game.
    pub default_board_size: u8,
    /// Game-owned instructions document.
    pub instructions: &'static GameInstructions,
}

/// Stack-allocated live score and telemetry snapshot for games with custom scoring (e.g. Go).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct GameTelemetry {
    /// Primary score summary line (e.g. area totals, komi, and live leader).
    pub summary_line: InlineText<64>,
    /// Secondary live breakdown (e.g. territory, dame, prisoners, pass counter).
    pub detail_line: InlineText<64>,
    /// Optional tertiary status or final score summary line.
    pub extra_line: InlineText<64>,
    /// Signed lead indicator (`> 0` First leads, `< 0` Second leads, `0` even).
    pub lead_sign: i8,
}

---
name: rust-tui-zero-alloc-architecture
description: Strict core/tui layer decoupling, polymorphic multi-game traits and static instructions/catalog views, zero steady-state heap allocations including wrapped text, post-cargo-fmt line-budget modularization, and fail-closed CLI/docs consistency.
---

# Rust TUI Zero-Alloc Architecture

Apply these rules when adding games, screens, panels, telemetry, or instructions, extending `core` abstractions, or decomposing modules under strict Rust hygiene constraints.

## 1. Strict `core` / `tui` Decoupling & Polymorphic Contracts
- Keep `src/core/` and `src/tui/` 100% free of concrete game or engine imports (`crate::chess`, `crate::shogi`, `crate::go`, `crate::engine`, etc.). Update repo layering checks whenever new game modules exist so violations fail fast.
- Expose per-game metadata, rules text, coordinates, and capabilities through tiny zero-alloc default trait methods and `&'static` / `Copy` view types in `src/core/`:
  - `Board`: `col_label`, `row_label`, `format_coord`, `is_star_point`, `reserve_slots`.
  - `Game`: `instructions` (`&'static GameInstructions`), `telemetry` (`GameTelemetry`), `reserve_section_title`, `uses_reserve_panel`, `supports_drops`, `legal_drops_for`, `supports_pass`, `promotion_choices`.
  - Static `GameEntry` catalog descriptors (`id`, `title`, `subtitle`, `side_labels`, `board_sizes`, `instructions`) supplied by each game module and assembled only in a thin composition root (`src/factory.rs` / `src/main.rs`).
- Keep `Player` / `PlayerKind` abstractions generic so human, built-in engines, and future external/MCP players share one orchestration loop.

## 2. Zero Steady-State Heap Allocations (Including Wrapped Text)
- Never call `format!`, `.to_string()`, `String::new()`, `Vec::new()`, `vec![]`, `Box::new()`, or dynamic map constructors inside render functions, menu/instructions draw paths, panel formatters, status builders, or steady-state input/tick handlers.
- Format numbers, move pairs, coordinates, komi/score telemetry, scroll ranges, and menu pills into fixed-capacity stack buffers (`InlineText<N>` implementing `core::fmt::Write`), truncating safely on UTF-8 char boundaries.
- For scrollable prose (Instructions / manuals / wrapped help text), never build a `Vec<String>` of wrapped lines:
  - Store source text in `&'static str` slices (`InstructionSection`).
  - Write a pure stack iterator/helper (`next_wrapped_slice(text: &str, max_cols: usize) -> (&str, &str)`) that splits on ASCII whitespace or char boundaries with zero allocation; run a fast counting pass for `total_rows` and stream only visible `[scroll_offset .. scroll_offset + visible_rows]` slices directly to `ScreenBuffer`.
- Watch subtle hidden allocations in Rust: `.to_lowercase()`, `.to_uppercase()`, `.replace()`, `.collect::<Vec<_>>()`. Prefer ASCII byte/char helpers, `[T; MAX]` + `len`, `sort_unstable_by`, and `Copy` enums.
- Exercise **every** screen and steady-state interaction (Main Menu, Instructions tab switching + scrolling, Chess, Shogi drop targeting, Go placement/pass/telemetry, expanded panels, modals) under the release zero-alloc hot-path test suite.

## 3. Zero-External-Crate Discipline & Post-`fmt` Line-Budget Headroom
- Use only `std` / `core` (no external crates for layout, wrapping, input, width, or integer formatting).
- Respect repo line-count caps proactively: `cargo fmt` expands multi-argument draw calls and match arms across lines and often adds 10–30 lines to UI files. Target **`<= 400` lines** when authoring new screen/board/modal renderers (`menu_render.rs`, `instructions_render.rs`, `intersection_board.rs`, `modals.rs`) by:
  - Factoring shared card borders, pill buttons, `render_too_small_box`, and wrapped-line helpers into a small shared widget module instead of duplicating boilerplate per screen.
  - Separating state transitions (`screen_state.rs`, `controller_actions.rs`) from rendering (`menu_render.rs`, `modals.rs`) and runtime orchestration (`app_runtime.rs`).
- Where doc-only comments are enforced (no inline `//` or `/* */`; only `///` or `//!`), use expressive helper/variable names and concise item doc comments.

## 4. Fail-Closed CLI, Help & Cross-Surface Consistency
- Validate CLI flags fail-closed before launching the TUI (exit code 2 with clear diagnostic on unknown game, invalid `--board-size` for non-sized games, or incompatible position flags). Keep bare invocation behavior vs explicit direct-launch flags (`--game`, `--mode`, `--fen`, `--once`, `--menu`, `--instructions`) unambiguous and backward-compatible.
- Render `?` help modals and bottom key hints dynamically from `core` capability hooks (`supports_drops()`, `supports_pass()`, `TopologyKind`) so each game shows accurate, uncluttered controls.
- Grep across `src/`, `tests/`, `README.md`, and `docs/` whenever adding games, flags, or keybindings so CLI `--help`, in-app help, docs, and tests stay 100% synchronized.

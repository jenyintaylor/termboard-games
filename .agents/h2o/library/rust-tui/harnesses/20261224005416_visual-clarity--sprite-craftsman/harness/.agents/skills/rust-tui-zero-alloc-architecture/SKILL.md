---
name: rust-tui-zero-alloc-architecture
description: Strict core/tui layer decoupling, polymorphic visual and multi-game core traits, zero steady-state heap allocations including wrapped text and sprite rasterization, proactive post-cargo-fmt line-budget modularization, and fail-closed CLI/--moves replay alignment.
---

# Rust TUI Zero-Alloc Architecture

Apply these rules when adding games, visual traits, sprites, screens, panels, or CLI flags, extending `core` abstractions, or decomposing modules under strict Rust hygiene constraints.

## 1. Strict `core` / `tui` Decoupling & Polymorphic Visual Contracts
- Keep `src/core/` and `src/tui/` 100% free of concrete game or engine imports (`crate::chess`, `crate::shogi`, `crate::go`, `crate::engine`, etc.) and game-named files (name TUI modules by topology/role: `boards.rs`, `intersection_board.rs`, `sprites.rs`, `layout.rs`, `menu_render.rs`).
- Expose per-game visual behavior, metadata, coordinates, and capabilities through tiny zero-alloc default trait methods and `&'static` / `Copy` view types in `src/core/`:
  - `Piece` / `PieceView`: `sprite_masks`, `is_directional` / `directional`, `is_promoted` / `promoted`, `glyphs`, `material_value`.
  - `Board`: `has_checkerboard` (default `true`), `is_grid_marker` (default `false`), `is_star_point` (default `false`), `col_label`, `row_label`, `format_coord`, `reserve_slots`.
  - `Game`: `instructions` (`&'static GameInstructions`), `telemetry` (`GameTelemetry`), `reserve_section_title`, `uses_reserve_panel`, `supports_drops`, `legal_drops_for`, `supports_pass`, `promotion_choices`.
- Wire concrete game types, position parsers, and move-sequence parsers **only** inside thin composition-root modules (`src/cli.rs`, `src/factory.rs`, `src/main.rs`).

## 2. Zero Steady-State Heap Allocations (Sprites, Render & Wrapped Text)
- Never call `format!`, `.to_string()`, `String::new()`, `Vec::new()`, `vec![]`, `Box::new()`, or dynamic map constructors inside sprite rasterizers, board renderers, menu/instructions draw paths, panel formatters, or steady-state input/tick handlers.
- Store sprite masks as `const` / `&'static` fixed arrays parsed at compile time via `const fn`; pass `&mut ScreenBuffer` and stack slices/indices (`u16`, `bool`) during rasterization.
- Format numbers, move pairs, coordinates, komi/score telemetry, scroll ranges, and badges into fixed-capacity stack buffers (`InlineText<N>` implementing `core::fmt::Write`), truncating safely on UTF-8 char boundaries.
- For scrollable prose (Instructions / manuals / wrapped help text), store `&'static str` sections and stream wrapped slices with a pure zero-alloc `next_wrapped_slice(text: &str, max_cols: usize) -> (&str, &str)` helper rather than allocating a `Vec<String>`.
- Watch subtle hidden allocations in Rust: `.to_lowercase()`, `.to_uppercase()`, `.replace()`, `.collect::<Vec<_>>()`. Prefer ASCII byte/char helpers, `[T; MAX]` + `len`, `sort_unstable_by`, and `Copy` enums.
- Exercise every screen, board topology, sprite tier (including large `160x50` frames with directional flips and intersection sprites), and steady-state interaction under `tests/zero_alloc_hotpath.rs` in release mode.

## 3. Zero-External-Crate Discipline & Proactive Post-`fmt` Line-Budget Headroom
- Use only `std` / `core` (zero external crates).
- Plan line-budget headroom **before** editing files already near the repo cap (`<= 475` lines): `cargo fmt` wraps multi-argument draw calls and match arms, frequently expanding UI files by 15–35 lines.
  - When a file is already `> 400` lines (e.g., `src/tui/render.rs`, `src/tui/boards.rs`, `tests/render_shots.py`), proactively extract cohesive helper functions, sub-modules (e.g., `src/tui/layout.rs`, `src/tui/directional.rs`), or compact data-driven tables instead of squeezing formatting down to 474/475 lines.
  - Target `<= 400` lines on new modules (`>= 30` lines of post-`fmt` margin).
  - Separate state transitions (`screen_state.rs`, `controller_actions.rs`) from rendering (`render.rs`, `layout.rs`, `boards.rs`, `intersection_board.rs`, `menu_render.rs`, `modals.rs`).
- Where doc-only comments are enforced (zero inline `//` or `/* */`; only `///` or `//!`), rely on descriptive helper/variable names and concise item doc comments.

## 4. Fail-Closed CLI, Replay & Cross-Surface Consistency
- Validate every CLI flag fail-closed before launching the TUI (exit code 2 with clear diagnostic on unknown game, invalid `--board-size`, malformed `--fen`/`--sfen`, or invalid/illegal `--moves <m1,m2,...>` replay tokens).
- Keep `--moves` replay validation in `cli.rs` and replay execution in `factory.rs` using each game's real parser (`parse_uci`, `parse_usi`, `parse_go_action`) and `apply_action` so deterministic midgame screenshots and debugging share one source of truth.
- Render `?` help modals and footer key hints dynamically from `core` capability hooks (`supports_drops()`, `supports_pass()`, `TopologyKind`) and keep CLI `--help`, per-game instructions, and tests 100% synchronized whenever piece tokens, symbols, or flags change.

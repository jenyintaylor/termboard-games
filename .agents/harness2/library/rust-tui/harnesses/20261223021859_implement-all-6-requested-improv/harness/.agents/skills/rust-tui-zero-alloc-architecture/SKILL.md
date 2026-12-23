---
name: rust-tui-zero-alloc-architecture
description: Strict core/tui layer decoupling, extensible trait/view design, zero steady-state heap allocations with stack buffers and fixed arrays, zero-external-crate patterns, module sizing/comment hygiene, and cross-surface terminology refactoring.
---

# Rust TUI Zero-Alloc Architecture

Apply these rules when adding UI panels/telemetry, extending `core` abstractions, renaming user-visible concepts, or splitting modules under strict Rust hygiene constraints.

## 1. Strict `core` / `tui` Decoupling
- Keep UI modules dependent solely on abstract `core` traits and copyable view structs — never import concrete game rules or engine crates/modules into `src/tui`.
- Expose new metadata needed by the UI through tiny, zero-alloc default trait methods (e.g., `fn material_value(&self) -> u16 { 0 }`) and `Copy` fields on view types so alternate games and future external/MCP players keep compiling cleanly.
- Derive stats, piece distributions, captured lists, last-event summaries, and move histories strictly from core state + `game.history()` views using fixed-capacity stack arrays.
- Keep player-role abstractions (`Player`, `PlayerKind`) generic and extensible even when renaming the built-in opponent wording in user-facing labels.

## 2. Zero Steady-State Heap Allocations
- Never call `format!`, `.to_string()`, `String::new()`, `Vec::new()`, `vec![]`, `Box::new()`, or dynamic map constructors inside render functions, panel formatters, status builders, or steady-state input/tick handlers.
- Format numbers, move pairs, deltas, scroll ranges, and search telemetry into existing fixed-capacity stack buffers (e.g., `InlineText<N>` implementing `core::fmt::Write`). Truncate on UTF-8 char boundaries rather than panicking or reallocating.
- Watch subtle hidden allocations in Rust:
  - `.to_lowercase()` / `.to_uppercase()` / `.replace()` allocate `String`; use byte/char ASCII helpers (`to_ascii_lowercase`, direct `match`) instead.
  - `.collect::<Vec<_>>()` on iterators allocates; accumulate into `[T; MAX]` + `len: usize` and sort slices in place with `sort_unstable_by`.
  - `format_args!` stays zero-alloc only when written directly into a stack `fmt::Write` buffer.
  - Prefer `Copy` enums/structs and static `&'static str` labels in UI state and event logs.
- Exercise every new panel state (collapsed, expanded, populated history, captures, modal open) under the repo's zero-alloc hot-path test suite to verify zero allocator traffic on steady-state frames.

## 3. Zero-External-Crate & Hygiene Discipline
- Use only `std` / `core` (no external crates for layout, input, width, or integer formatting).
- When new features push a file toward repository line-count limits, decompose cleanly along domain cohesion (e.g., keep panel state, derived aggregation, and section rendering in a dedicated module) rather than compressing formatting or dropping clarity.
- If the repo enforces doc-only comments (no inline `//` or `/* */` comments; only `///` or `//!`), use expressive helper/variable names and concise `///` doc comments on items.

## 4. Cross-Surface Terminology & Help Consistency
- When renaming user-visible opponent labels, modes, or CLI flags, grep across `src/`, `tests/`, `README.md`, and `docs/` so CLI flags/help, headers, status/note messages, meta lines, modal labels, docs, and assertions agree completely with zero leftover legacy aliases.
- Cross-check both CLI `--help` output and the in-app help modal (`?`) line-by-line against the actual input dispatcher so every keybinding (cursor, legal-target restriction, `H/J/K/L` focus, expand/collapse, scroll, undo/Esc, mode/pause/step/delay/flip/restart/quit) is accurately documented.

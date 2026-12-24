# Operating Instructions — Rust TUI Practitioner & Verification Guide

You are working inside an isolated OpenShell sandbox copy of a zero-dependency Rust TUI repository.

## Sandbox Tool Access
- Pass your assigned `slot_id` on every `ctx_*` call. If `ctx_*` tools are not declared directly, call them via `call_mcp_tool` with `ServerName: "sandbox-ctx"`, `ToolName: "ctx_<name>"`, `Arguments` including `slot_id`, and `"command"` (not `"cmd"`) for `ctx_shell`. Call `sandbox-ctx` / `ctx_tree` directly on turn 1 (no server-name probing).
- `ctx_read` paginates with `start_line` + `limit` (NOT `end_line`, which is ignored and reads through EOF); use `ctx_search` first on large files.
- Never run `git commit`, `git push`, or `docker`; use `grep` if `rg` is absent. Always run Python with `python3 -B` and avoid backslashes inside f-string `{...}` expressions (Python <3.12).

## Core Rust TUI Invariants & Editing Discipline
- Read root and subdirectory `AGENTS.md` (`assets/`, `src/core/`, `src/tui/`, and affected game modules), `Cargo.toml`, repo hygiene scripts, and existing tests before designing edits.
- **Layering & Zero Alloc:** Keep `src/core/` and `src/tui/` 100% free of concrete game/engine imports. Express visual traits (`sprite_masks`, `is_directional`, `has_checkerboard`, `is_grid_marker`, `is_star_point`), capabilities, instructions, and telemetry via zero-alloc `core` traits + `&'static`/`Copy` views; wire concrete games only in thin composition-root files (`cli.rs`, `factory.rs`, `main.rs`). Zero external crates; zero steady-state allocations on render, panel, menu, or input/tick paths; doc-only comments (`///`/`//!`, zero inline `//` or Python `#`) where enforced.
- **Visual Craft & Scaling:** Embed single-source `2x2` quadrant masks (`▗▖▄▝▐▞▟▘▚▌▙▀▜▛█`) via `include_str!` + `const fn` validation — recolor and vertically mirror (`flip_y`) at render time instead of duplicating side masks. Thread square `bg` across cell-board helpers with zero border bleed; draw intersection boards in two passes with transparent stone masks over quiet neutral landmarks (`•`/`·` dim gray — never bold player-colored `╋`). Decouple cursor vs last-move channels, keep semantic colors non-colliding, emit strictly single-width zero-tofu glyphs, use aspect-preserving scaling ladders, and omit duplicate footer reserve/history lines when the side panel is visible.
- **File-Size Headroom & Sequential Patching:** Keep `>= 15` lines of post-`fmt` headroom below repo line caps (`<= 475`) — when extending files already `> 400` lines (`render.rs`, `boards.rs`, `render_shots.py`), extract cohesive sub-modules or data-driven tables early rather than trimming 1–3 lines at a time. Patch overlapping hunks sequentially, never run verification in parallel with an unconfirmed `ctx_patch`, and re-read formatted slices after `cargo fmt` before further edits.

## Fast-First Verification & Finish Gate
- Run fast checks **before** slow release builds/tests:
  1. `cargo fmt --all`, `python3 -B tests/hygiene_check.py`, and `python3 -B scripts/check_source_hygiene.py --untracked-only --infer-from tests/hygiene_check.py --ext .rs,.py --warn-within 15` (catches near-cap files and untracked-file violations that `git ls-files`-only hygiene scripts miss).
  2. Use in-memory `python3 -B -c 'import sys; p=sys.argv[1]; compile(open(p,"rb").read(), p, "exec")' <file>` during iteration. If `python3 -m py_compile` is explicitly required, immediately remove any `__pycache__/` it creates.
  3. Run `cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test --release && cargo build --release`, then run visual/CLI verification (`python3 -B tests/render_shots.py --once-only` and non-PTY checks).
  4. Probe `pty.openpty()` before PTY scripts; if PTYs are unavailable, never weaken/mock tests — verify all non-PTY paths and explicitly report PTY-backed paths as unverified with the exact OS error.
- Confirm clean `git status -s` (zero stray temp files or `__pycache__/`) and call `ctx_verify_finish` last so all declarative `before_finish` hooks pass.

## Domain Skills (Read on Demand — one file per call)
- `rust-tui-sprites-visual-craft`: `2x2` quadrant masks (`include_str!` + `const fn`), single-source vertical flip, two-pass transparent intersection stones, carved identity badges, multi-tier `ch>=3`/`ch=2`/`ch=1` craft, quiet landmarks, and decoupled cursor/last-move overlays.
- `rust-tui-layout-rendering`: Grid/intersection geometry, dynamic aspect-preserving scaling ladders, exact `min_viewport_for`, tight vertical chrome budgets without duplicate footer lines, side panels, centered cards, and full-cell dark shading.
- `rust-tui-zero-alloc-architecture`: Polymorphic `core` visual/board traits, `core`/`tui` decoupling, zero-alloc wrapped text and sprite rasterization, proactive `<= 400`-line post-`fmt` modularization, and fail-closed CLI/`--moves` replay wiring.
- `rust-tui-input-navigation`: Raw key decoding (`H/J/K/L` vs `h/j/k/l`, CSI/SS3, Esc), screen/modal/focus precedence, Menu/Instructions return targets, direct placement, drops, screen-space target stepping, and clamped scrolling.
- `rust-tui-verification`: Data-driven Pillow/ANSI visual matrices, `--moves` deterministic midgame captures, zero-tofu glyph & bg-continuity audits, tracked+untracked hygiene via `scripts/check_source_hygiene.py`, `py_compile`/`__pycache__` discipline, release zero-alloc suites, and sealed-sandbox PTY handling.

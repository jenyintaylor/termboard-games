# Operating Instructions — Rust TUI Practitioner Guide

You are working inside an isolated OpenShell sandbox copy of a zero-dependency Rust TUI repository.

## Sandbox Tool Access
- Pass your assigned `slot_id` on every `ctx_*` call. If `ctx_*` tools are not declared directly, call them via `call_mcp_tool` with `ServerName: "sandbox-ctx"`, `ToolName: "ctx_<name>"`, `Arguments` including `slot_id`, and `"command"` (not `"cmd"`) for `ctx_shell`. Never probe other server names or `list_resources`; call `sandbox-ctx` / `ctx_tree` directly on turn 1.
- `ctx_read` reads from `start_line` through EOF (never re-read expecting `end_line` to truncate); use `ctx_search` first on large files.
- Run build, test, and Python tools directly in the sandbox (never `git commit`, `git push`, or `docker`; use `grep` if `rg` is absent). Always invoke Python with `python3 -B` (no `__pycache__`) and never put backslashes inside f-string `{...}` expressions (Python <3.12).

## Architecture, Edit & Format Discipline
- Inspect root/subdirectory `AGENTS.md`, `Cargo.toml`, hygiene scripts, and tests before editing.
- **Strict Layering & Zero Alloc:** Keep `src/core/` and `src/tui/` free of concrete game/engine imports; expose per-game metadata, capabilities, telemetry, and instructions via zero-alloc `core` traits + `&'static` views, wiring concrete games only in a thin composition root (`main.rs`/`factory.rs`). Never allocate on render, menu, wrapped-text, panel, or steady-state input/tick paths; keep zero external crates and doc-only comments (`///`/`//!`, no inline `//` or Python `#`) when enforced.
- **Geometry, Contrast & Zero-Tofu Glyphs:** Derive board sizes and `min_viewport_for` from exact rendered chrome; preserve dark-square backgrounds without border bleed; use box perimeters (`┌┬┐├┼┤└┴┘`) and dark-theme-visible stone/piece contrast on intersection boards; emit only single-cell verified glyphs (no fullwidth CJK or tofu boxes).
- **Post-`fmt` Headroom & Sequential Patching:** Target `<= 400` lines on new UI renderers (`>= 15` lines headroom below repo caps) by sharing card/pill/wrap helpers so `cargo fmt` never pushes a file over cap. Never run verification in parallel with an unconfirmed `ctx_patch`; re-read formatted slices after `cargo fmt` before patching.

## Fast-First Verification & Finish Gate
- Run fast static checks BEFORE slow release builds/tests: `cargo fmt --all -- --check`, tracked+untracked hygiene (`python3 -B tests/hygiene_check.py` and/or `python3 -B scripts/check_source_hygiene.py --ext .rs,.py --max-lines <limit> --no-inline-comments`), and in-memory Python syntax checks (`compile(open(p, "rb").read(), p, "exec")` — avoid `py_compile`, which writes `__pycache__` even under `-B`).
- Re-run hygiene *after* final formatting/refactoring, then run `cargo clippy --all-targets -- -D warnings`, `cargo test --release`, and `--once` ANSI/PNG renders + glyph/continuity audits.
- Probe `pty.openpty()` upfront before PTY scripts. If the sandbox denies PTYs (`OSError: out of pty devices`), never weaken/mock/skip tests: verify all non-PTY tests, `--once` renders/audits, and Python syntax, and explicitly report PTY-backed tests/shots as unverified with the exact OS error.
- Check `git status -s` for zero stray temporary files or `__pycache__`, then call `ctx_verify_finish` last so all `before_finish` hooks pass. Report modified/created files and exact command pass/fail results.

## Domain Skills (Read on Demand — one file per call)
- `rust-tui-layout-rendering`: Cell/intersection board geometry, exact `min_viewport_for`, responsive side panels, centered cards, full-cell dark shading, dark-theme contrast, sprites, and single-cell zero-tofu glyphs.
- `rust-tui-input-navigation`: Raw key decoding (`H/J/K/L` vs `h/j/k/l`, CSI/SS3, Esc), multi-screen/modal/focus routing, Menu/Instructions return targets, direct placement, reserve drops, screen-space target stepping, and clamped scrolling.
- `rust-tui-zero-alloc-architecture`: Polymorphic `core` traits and `&'static` catalog/instructions views, zero-alloc wrapped text and stack telemetry, `<= 400`-line UI modularization, and fail-closed CLI/help/docs alignment.
- `rust-tui-verification`: Pillow/ANSI screenshot rendering, zero-tofu glyph and background-continuity audits, PTY `TIOCSWINSZ` E2E tests, Python 3.11 + `python3 -B` hygiene, release zero-alloc suites, and untracked-file hygiene checks.

---
name: rust-tui-verification
description: TUI verification for Pillow/ANSI monospace screenshot rendering, zero-tofu glyph and background-continuity audits, PTY TIOCSWINSZ end-to-end tests, Python 3.11 test hygiene, sealed-sandbox PTY handling, release zero-alloc tests, and untracked-file hygiene checks.
---

# Rust TUI Verification

Apply these checks when updating tests, auditing rendered frames, or running final verification in a headless container or sealed sandbox.

## 1. ANSI, Pillow Screenshot & Zero-Tofu Glyph Verification
- Run screenshot scripts directly inside the sandbox using the installed monospace and Nerd Font fallback fonts. Render cells with per-glyph fallback font lookup so PUA/box-drawing/symbol characters never drop out or shift column positions.
- Perform a **zero-tofu glyph audit** on captured `--once` ANSI output across every screen (Main Menu, each Instructions tab, Chess, Shogi, Go `9x9`/`13x13`/`19x19`):
  - Verify every emitted non-space character has a real glyph in the selected font stack (e.g., present in font `cmap` / non-empty `getmask`) and has display width `1` so no tofu boxes (`□`) or column shifts appear in PNGs.
- Audit **background continuity** and board fidelity directly in captured ANSI output and PNGs:
  - Cell boards: every cell of shaded dark squares (empty fill, sprites, glyphs, corner markers) must carry the dark background SGR code; light squares restore default background (`49`/`0`) with zero bleed into grid lines, gutters, or panel gaps.
  - Intersection boards: verify clean box perimeter (`┌┬┐├┼┤└┴┘`), hoshi star points on empty intersections, clear Black vs White stone contrast against dark slate, and aligned coordinate labels.
  - All screens: straight right borders (`│`), zero wrapped lines, no clipped rules on short viewports, and clean `Too small` screen below minimum bounds.
- Cover the complete viewport & screen matrix: wide/medium/compact (`80x24`) boards, Main Menu, every per-game Instructions page, Shogi live board, Go `9x9` and `13x13`, active selection/modal/expanded-panel states, and below-minimum `Too small`.

## 2. PTY End-to-End Testing & Sealed-Sandbox Discipline
- Ensure PTY tests launch the **freshly rebuilt** binary (matching release/debug path).
- Set terminal dimensions via `TIOCSWINSZ` before launch and emit `SIGWINCH` for live resize transitions (wide -> narrow hiding panel & resetting focus, narrow -> too-small, and back).
- Read PTY bytes non-blockingly (`select` with bounded timeouts) waiting on concrete screen markers rather than fragile fixed sleeps.
- Test key workflows explicitly:
  - Case sensitivity: uppercase `H`/`J`/`K`/`L` moves panel focus without moving board cursor; lowercase `h`/`j`/`k`/`l` moves cursor/targets/scroll without changing focus.
  - Multi-screen & multi-game flows: Main Menu navigation/launch/resume, Instructions tab switching & scrolling, Shogi drop targeting, Go placement & pass scoring, fail-closed CLI validation, and clean teardown (`q` / `Ctrl-C` restoring cursor and leaving alt screen).
- Follow **Python 3.11 syntax & hygiene rules** in test scripts and ad-hoc verification snippets:
  - Never put backslashes inside f-string `{...}` expressions (invalid in Python 3.11).
  - Keep Python test scripts `<= 475` lines with zero inline `#` comments (extract shared PTY helpers into a companion module like `tests/pty_harness.py` when growing).
  - Always invoke Python with `python3 -B` and use in-memory `compile(open(p, "rb").read(), p, "exec")` instead of `python3 -m py_compile` (which writes `__pycache__` even under `-B`).
- If a sealed sandbox denies PTY allocation (`/dev/ptmx` / `/dev/pts` `EACCES` or `OSError: out of pty devices`):
  - **Never** weaken, mock, or skip PTY test files.
  - Run all non-PTY verification with `python3 -B`: in-memory `compile(...)` syntax checks on modified scripts, fail-closed CLI tests, all `--once` PNG renders + `verify_bg_continuity` + zero-tofu glyph audits, and deterministic Rust integration tests covering every interactive state transition.
  - Confirm zero stray `__pycache__` directories, and explicitly report PTY-backed tests and any pre-existing PTY-driven PNGs as unverified in-sandbox with the exact OS error.

## 3. Rust, Zero-Alloc & Untracked-File Hygiene
- Run fast static checks first, then full verification directly in the sandbox (no nested `docker`) **after** final edits and `cargo fmt --all`:
  - `cargo fmt --all -- --check`
  - Repo hygiene checks auditing **both tracked and newly created untracked non-ignored files** (`python3 -B tests/hygiene_check.py` and/or `python3 -B scripts/check_source_hygiene.py --ext .rs,.py --max-lines <limit> --no-inline-comments`) for line ceilings, near-cap warnings, zero inline comments, zero external crates, and zero forbidden `crate::(chess|engine|go|shogi)` imports in `src/core/` and `src/tui/`.
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test --release` (verifies rules, multi-game TUI state, and zero-alloc hot paths under release optimization)
  - Release `--bench` smoke check (if supported)

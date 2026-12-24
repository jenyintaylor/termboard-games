---
name: rust-tui-verification
description: Data-driven Pillow/ANSI visual matrix verification, deterministic --moves midgame captures, zero-tofu glyph and background-continuity audits, tracked+untracked hygiene via scripts/check_source_hygiene.py, Python 3.11 and py_compile/__pycache__ discipline, release zero-alloc tests, and sealed-sandbox PTY handling.
---

# Rust TUI Verification

Apply these checks when updating tests, expanding screenshot matrices, auditing rendered frames, or running final verification in a headless container or sealed sandbox.

## 1. Data-Driven Visual Matrix, Zero-Tofu & Continuity Audits
- Keep `tests/render_shots.py` compact and well under the repo line ceiling by using a **data-driven table** of `(filename, width, height, cli_args, check_bg)` tuples processed by one shared runner instead of per-shot boilerplate functions.
- Cover the complete visual matrix deterministically via `--once` paired with `--fen`/`--sfen`/`--moves`:
  - Full viewport ladder (`160x50`, `130x42`, `100x32`, `80x24`, plus minimum and below-minimum `Too small`).
  - All games, board sizes (`9x9`, `13x13`, `19x19`), flipped orientations, and real midgame states (promoted directional pieces, hand reserves, captures, and simultaneous cursor + last-move overlap).
- Run `verify_zero_tofu_glyphs` on **every** captured ANSI frame (verifying every emitted non-space character exists in the monospace/Nerd font stack and has display width `1`), and run `verify_bg_continuity` on checkerboard frames (every cell of shaded dark squares carries the dark background SGR code with zero bleed onto borders, gutters, or light squares).
- Spot-check rendered `--once` terminal text slices across representative viewports (e.g., flipped directional sprites and midgame intersection captures) to confirm silhouette shape, badge centering, and grid continuity visually before finishing.
- Add Rust unit/integration tests covering sprite compile-time mask validation, directional vertical flip, transparent grid preservation, uniform vs checkerboard board styling, uncapped intersection scaling across board sizes, cursor/last-move decoupling, and zero steady-state heap allocations at `160x50`.

## 2. Fast-First Order, Tracked+Untracked Hygiene & Python 3.11 Discipline
- Run fast checks **before** slow release builds/tests so line-cap or comment issues fail in <1 second instead of after a full release test run:
  1. `cargo fmt --all`
  2. `python3 -B tests/hygiene_check.py && python3 -B scripts/check_source_hygiene.py --untracked-only --infer-from tests/hygiene_check.py --ext .rs,.py --warn-within 15` (repo hygiene scripts using `git ls-files` audit tracked files only; `scripts/check_source_hygiene.py` catches untracked `.rs`/`.py` violations and warns on near-cap files).
  3. Fast syntax check on modified Python scripts: prefer in-memory `python3 -B -c 'import sys; [compile(open(p,"rb").read(), p, "exec") for p in sys.argv[1:]]' ...` because `python3 -m py_compile` creates `__pycache__` even under `-B`. If a task explicitly requires `python3 -m py_compile`, remove `__pycache__` immediately afterward and verify `git status -s` is clean.
  4. `cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test --release && cargo build --release`
  5. Run `python3 -B tests/render_shots.py --once-only`, non-PTY fail-closed CLI checks, and finish with `ctx_verify_finish` so all declarative `before_finish` gates pass.
- Follow Python 3.11 rules in all test scripts: zero backslashes inside f-string `{...}` expressions, zero inline `#` comments, `<= 475` lines per file.

## 3. PTY End-to-End Testing & Sealed-Sandbox Discipline
- Ensure PTY tests launch the freshly rebuilt binary, set dimensions via `TIOCSWINSZ`, emit `SIGWINCH` for live resize transitions, and wait on concrete screen markers with bounded `select` timeouts rather than fixed sleeps.
- Probe `pty.openpty()` upfront before executing PTY scripts. If a sealed sandbox denies PTY allocation (`EACCES` or `OSError: out of pty devices`):
  - **Never** weaken, mock, or skip PTY test files.
  - Run all non-PTY verification (`--once-only` renders + zero-tofu/continuity audits, Python syntax checks, fail-closed CLI checks, and deterministic Rust TUI tests), ensure zero stray `__pycache__` artifacts, and explicitly report PTY-backed tests/shots as unverified in-sandbox with the exact OS error.

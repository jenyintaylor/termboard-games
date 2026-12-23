---
name: rust-tui-verification
description: TUI-specific verification practices for Pillow/ANSI monospace screenshot rendering, PTY TIOCSWINSZ end-to-end tests, case-sensitive keystroke checks, release zero-alloc tests, and hygiene checks on untracked files.
---

# Rust TUI Verification

Apply these checks when updating tests, inspecting rendered frames, or running final verification in a headless container.

## 1. ANSI & Pillow Screenshot Verification
- Run screenshot scripts directly inside the container using the installed monospace and Nerd Font fallback fonts. When drawing via Pillow, render cells with fallback font lookup per glyph so missing/PUA characters never drop out or shift column positions.
- Inspect **background continuity** directly in captured ANSI output and rendered PNGs:
  - Every cell of shaded dark squares (empty cells, sprites, glyphs, corner markers) must carry the dark background SGR code (`48;5;<n>` or configured RGB).
  - Light squares restore default background (`49` / `0`), with no background bleed into grid lines, gutters, panel gaps, or margins.
- Cover the key viewport and state matrix:
  - Wide and medium viewports showing side-by-side board + right panel with grid lines and dark squares.
  - Compact viewport (e.g., `80x24`) confirming grid lines remain on, panel hides cleanly, and pieces stay crisp at `cell_h = 1` or `2`.
  - Selected piece with restricted legal targets, post-move state (captures, last event, history, telemetry), expanded panel section, help modal (`?`), and below-minimum "Too small" viewport.
- Verify straight right borders (`│`), zero wrapped lines, and no leaked ANSI escape fragments.

## 2. PTY End-to-End Testing
- Ensure the PTY harness launches the **freshly rebuilt** binary (debug vs release path).
- Set terminal dimensions via `TIOCSWINSZ` before launch and emit `SIGWINCH` when verifying live resize transitions (wide -> narrow hiding panel & resetting focus, narrow -> too-small, and back).
- Read PTY bytes non-blockingly (`select` with bounded timeouts) rather than fragile fixed sleeps, and wait for concrete screen markers before asserting.
- Test case sensitivity explicitly: uppercase `H`/`J`/`K`/`L` must move focus without moving the board cursor; lowercase `h`/`j`/`k`/`l` must move the cursor / legal target / scroll without changing panel focus.
- Verify clean exit on `q` and `Ctrl-C` (including from the "Too small" viewport and modals) restores cursor visibility and leaves the alt screen cleanly.
- If a sealed sandbox denies PTY allocation (`/dev/ptmx` `EACCES` / `OSError: out of pty devices`), do **not** weaken, mock, or skip test files; run all non-PTY checks (CLI fail-closed validation, `--once` viewport/mode matrix, ANSI background-continuity assertions, and non-PTY screenshot captures) and report PTY-backed tests explicitly as unverified with the exact OS error.

## 3. Rust, Zero-Alloc & Untracked-File Hygiene
- Run the full suite directly in the sandbox (no nested `docker`):
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test --release` (confirms zero-alloc hot-path tests and unit/state tests in release optimization)
  - PTY end-to-end, screenshot generation, and repo hygiene scripts.
- Remember that hygiene scripts built on `git ls-files` **skip brand-new untracked files** until staged. Explicitly verify line counts, forbidden inline comments, and forbidden module imports on every newly created file (e.g., `python3 scripts/check_source_hygiene.py --max-lines <limit> --no-inline-comments`) before finishing — without running `git commit`.

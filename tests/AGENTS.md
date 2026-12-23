# tests — Standing Rules

Extends [`../AGENTS.md`](../AGENTS.md).

## Execution Discipline

- Run every Rust, PTY, benchmark, and screenshot test inside Docker via [`../Makefile`](../Makefile) (`make check`, `make pty`, `make bench`, `make shot`). Only `make audit` (`hygiene_check.py`) runs read-only on the host.
- **No fake or weakened checks:** Never mock the subsystem under test, assert on source text instead of behavior, loosen failing tolerances, or leave skipped/ignored/flaky tests behind. A test must fail when the guarded invariant breaks.

## Required Verification Axes

- **Domain extensibility (`core_extensibility.rs`):** Keep `src/core` verified against non-chess topologies (Shogi `9x9` cells + promotion, Go `19x19` intersections), fixed stack capacities, and UTF-8 boundary truncation.
- **Exact rules (`chess_rules.rs`):** Guard FIDE edge cases and canonical Perft node counts (startpos d1–d5, Kiwipete d1–d4, Positions 3/4/5).
- **Engine invariants (`engine_tactics.rs`):** Guard forced mates, tactical captures, 50-move/stalemate priority, fixed TT byte bounds, and prompt atomic cancellation.
- **Zero-allocation guard (`zero_alloc_hotpath.rs`):** Assert `0` heap allocations via custom `GlobalAlloc` across movegen, Perft, SAN formatting, search, steady-state TUI repaints, and full-screen post-resize repaints.
- **TUI state, panel & sprites (`tui_state.rs`, `tui_panel.rs`, `tui_sprites.rs`):** Test input decoding, focus/expand/scroll clamping, dark-square bg continuity, exact sprite resolution matching, full vertical quadrant height, and rapid cancel/restart churn.
- **Real-PTY E2E (`pty_e2e.py`):** Exercise real raw-mode keystrokes, promotions, `EvH`, `EvE` pause/step/cancel, `SIGWINCH`, small viewports, PTY EOF/hangup exit, and fail-closed CLI errors.
- **Visual audit (`render_shots.py`):** Generate PNGs across viewport tiers and run `verify_bg_continuity`; inspect rendered PNGs directly for visual changes.
- **Hygiene gate (`hygiene_check.py`):** Enforces `<= 475` lines per tracked file, zero inline code comments, zero external deps in `Cargo.toml`, zero machine-specific home paths, and zero `crate::(chess|engine)` imports in `src/core/` or `src/tui/`.

## Script Conventions

- Python scripts in `tests/` follow the zero inline `#` comment rule (line-1 `#!` and docstrings are allowed) and stay `<= 475` lines.

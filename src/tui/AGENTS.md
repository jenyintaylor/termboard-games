# src/tui — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Layout/control contracts: [`../../docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md).

## Strict Layering

- **`core`-only UI:** Never import `crate::chess` or `crate::engine` anywhere under `src/tui/` (enforced by `tests/hygiene_check.py`). Wire concrete games and engines exclusively through `SessionFactory`.
- Keep rendering generic across `TopologyKind::Cells` and `TopologyKind::Intersections`, and across `GlyphMode::{Nerd, Unicode, Ascii}`.

## Memory, Surface & Concurrency Invariants

- **Zero steady-state heap allocation:** `ScreenBuffer` (`surface.rs`) clamps dimensions to `<= 512x256`, reuses `front`/`back` grids and one pre-reserved output `Vec<u8>`, and emits minimal cursor/SGR diffs (0 bytes on unchanged frames). Format dynamic strings into `InlineText` rather than `format!()`.
- **Single-flight lazy worker (`worker.rs`):** Do not spawn threads or allocate engine memory in `HvH`. Check out at most one `Box<dyn Player>` at a time and gate replies with dual generations (`session_gen`, `turn_gen`) + `Arc<AtomicBool>` cancellation.
- **Deterministic teardown (`terminal.rs`):** Arm `TerminalGuard` RAII before entering alternate screen; handle `POLLHUP`/`POLLERR`/0-byte EOF without spinning; restore `termios`, signal handlers, cursor visibility, and primary screen on exit, signals, and panics.

## Layout, Palette & Input Ergonomics

- **Grid & shading (`boards.rs`, `render.rs`):** Keep `grid_lines = true` across all supported cell viewports (`min_viewport_for(8, 8) == (30, 21)`); shade dark squares with `Color::Indexed(236)` through empty fills, sprites, glyphs, and markers without bleeding onto borders or headers. Degrade smaller viewports cleanly to `Too small` with `q` still working.
- **Sprites (`sprites.rs`):** Sample full vertical cell budget (`pad_top = 0`) using `PieceView::sprite_for(draw_w, ch)`; keep `render_sprite` generic and allocation-free.
- **Keyboard-first Vim UX (`input.rs`, `controller.rs`):** Preserve `hjkl`/arrows (legal-target-only motion when a piece is selected, scroll when focused in panel), `HJKL` focus traversal (`H` board, `L` panel, `K`/`J` sections), `Space` select/confirm/expand, `u`/`Esc` back/unselect/collapse, `?` help modal, and no unsolicited mouse capture.
- Keep `panel_views.rs`, `panel_expanded.rs`, `panel_format.rs` internal to `src/tui/` and stay under the `475`-line ceiling per file.

## Verification Bar

- Run `make check`, `make pty` (real PTY keystrokes, resize, EOF, teardown), and `make shot` (`verify_bg_continuity`). Visually inspect rendered PNGs at `high` resolution before claiming any visual/UI fix is done.

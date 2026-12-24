# src/tui — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Layout/control contracts: [`../../docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md).

## Strict Layering

- **`core`-only UI:** Never import `crate::chess`, `crate::engine`, `crate::go`, or `crate::shogi` anywhere under `src/tui/` (enforced by `tests/hygiene_check.py`). Wire concrete games, catalog descriptors, and engines exclusively through `SessionFactory` in `src/factory.rs`.
- Keep rendering generic across `TopologyKind::Cells` and `TopologyKind::Intersections`, across `GlyphMode::{Nerd, Unicode, Ascii}`, and across Main Menu, tabbed Instructions, and Match screens using `&'static GameDescriptor`, `&'static GameInstructions`, and `GameTelemetry` from `src/core/`.

## Memory, Surface & Concurrency Invariants

- **Zero steady-state heap allocation:** `ScreenBuffer` (`surface.rs`) clamps dimensions to `<= 512x256`, reuses `front`/`back` grids and one pre-reserved output `Vec<u8>`, and emits minimal cursor/SGR diffs (0 bytes on unchanged frames). Format dynamic strings into `InlineText` rather than `format!()`, and stream wrapped prose via zero-alloc `next_wrapped_slice` (`instructions_render.rs`).
- **Single-flight lazy worker (`worker.rs`):** Do not spawn threads or allocate engine memory in `HvH`. Check out at most one `Box<dyn Player>` at a time and gate replies with dual generations (`session_gen`, `turn_gen`) + `Arc<AtomicBool>` cancellation. Pause/gate worker scheduling whenever `ActiveScreen != Match`.
- **Deterministic teardown (`terminal.rs`):** Arm `TerminalGuard` RAII before entering alternate screen; handle `POLLHUP`/`POLLERR`/0-byte EOF without spinning; restore `termios`, signal handlers, cursor visibility, and primary screen on exit, signals, and panics.

## Layout, Palette & Input Ergonomics

- **Grid & shading (`boards.rs`, `intersection_board.rs`, `render.rs`):** Keep `grid_lines = true` across all supported cell viewports (`min_viewport_for(8, 8) == (30, 21)`); shade dark squares with `Color::Indexed(236)` through empty fills, sprites, glyphs, and markers without bleeding onto borders or headers. Draw intersection boards with box perimeters (`┌┬┐├┼┤└┴┘`), hoshi star points (`╋`), and dark-theme-visible stone contrast. Degrade smaller viewports cleanly to `Too small` on every screen with `q` still working.
- **Sprites & zero-tofu glyphs (`sprites.rs`, `boards.rs`):** Sample full vertical cell budget (`pad_top = 0`) using `PieceView::sprite_for(draw_w, ch)`; emit only verified single-cell glyphs (zero CJK fullwidth or tofu boxes).
- **Keyboard-first Vim UX (`input.rs`, `controller.rs`, `controller_screens.rs`):** Preserve `hjkl`/arrows (legal-target/drop-only motion when active, scroll in panel/instructions, option cycling in menu), `HJKL` focus traversal (`H` board, `L` panel, `K`/`J` sections), `Space`/`Enter` select/place/confirm/expand, `d` reserve drops, `x` pass, `g` Main Menu, `i` Instructions (with return-target preservation), `u`/`Esc` back/unselect/collapse, dynamic `?` help modal, and no unsolicited mouse capture.
- Keep `app_runtime.rs`, `controller_nav.rs`, `controller_screens.rs`, `intersection_board.rs`, `modals.rs`, `panel_views.rs`, `panel_expanded.rs`, `panel_format.rs` modular and well under the `475`-line ceiling per file.

## Verification Bar

- Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release`, `python3 -B tests/hygiene_check.py`, `tests/pty_e2e.py`, and `tests/render_shots.py` (`verify_bg_continuity` + `verify_zero_tofu_glyphs`). Visually inspect rendered frames across Chess, Shogi, Go, Main Menu, and Instructions before concluding.

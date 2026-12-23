# termchess

Zero-dependency, object-oriented terminal board game engine and TUI in pure Rust (`std` only). Chess is implemented in full (FIDE rules + bounded alpha-beta/PVS engine), while core domain abstractions (`Board`, `Piece`, `Game`, `Player`, `MatchSession`) are decoupled and ready for future **Shogi**, **Go**, and external/MCP agents.

## Modes

- **HvH** — Human vs Human (`--mode hvh`)
- **EvH** — Engine vs Human, human playing White or Black (`--mode evh --side white|black`)
- **EvE** — Engine vs Engine autonomous play with pause/resume, single-step, and speed controls (`--mode eve`)

## Controls (Keyboard-First, Vim Ergonomics)

| Key | Action |
|---|---|
| `h` `j` `k` `l` / Arrow keys | Move cursor (restricted to legal targets when selected; scrolls panel when focused) |
| `H` `J` `K` `L` | Move focus between board (`H`) and right-side panel sections (`L`, `J`, `K`) |
| `Space` | Select piece / confirm hovered legal target / expand focused panel section |
| `u` / `Esc` | Unselect (restores origin square) / collapse panel / return to board / close modal |
| `1`–`4` / `q` `r` `b` `n` | Pick promotion piece when promotion modal is open |
| `m` | Open live mode switcher (`HvH`, `EvH` White, `EvH` Black, `EvE`) |
| `p` / `n` | Pause or resume `EvE` / single-step one ply while paused |
| `[` / `]` | Slower / faster `EvE` move cadence (`0`–`2000ms`) |
| `f` / `r` | Flip board orientation / restart match |
| `?` / `q` / `Ctrl-C` | Toggle help overlay / quit cleanly (restores terminal state) |

## Quick Start (Docker-First)

All builds, tests, real-PTY E2E tests, screenshots, and benchmarks run cleanly inside Docker with explicit CPU/memory ceilings (`--cpus=4 --memory=2g --memory-swap=2g`):

```bash
make run      # Build and launch interactive TUI in Docker
make check    # cargo fmt --check, clippy -D warnings, cargo test --release
make pty      # Real-PTY E2E suite (Vim controls, promotions, EvH, EvE, SIGWINCH, teardown)
make bench    # Perft NPS, Search NPS, steady-state TUI diff latency, live /proc RSS & CPU%
make shot     # Render ANSI frames to screenshots/*.png
make audit    # Enforce <= 475 lines/file, 0 inline comments, 0 external deps, strict layering
```

### CLI Options

```text
termchess [OPTIONS]
  --mode <hvh|evh|eve>   Match mode (default: evh)
  --side <white|black>   Human side in EvH mode (default: white)
  --depth <1..64>        Engine max search depth (default: 8)
  --time-ms <10..30000>  Engine max search time in ms (default: 450)
  --tt-mb <1..64>        Fixed transposition table budget in MiB (default: 16)
  --eve-delay-ms <ms>    Delay between EvE moves in ms (default: 350)
  --fen <FEN>            Start from a validated custom FEN position
  --nerd | --unicode | --ascii
                         Piece sprites: Nerd Font (default), Unicode, or ASCII
  --flip                 Flip board orientation
  --once                 Render one ANSI snapshot to stdout and exit
  --width <1..=512>      Viewport width override for --once rendering
  --height <1..=256>     Viewport height override for --once rendering
  --bench                Run release Perft, Search, and TUI repaint benchmarks
```

## Object-Oriented Architecture & Multi-Game Extensibility

- `src/core/` — Pure polymorphic traits and zero-allocation primitives: `Piece` (including default `material_value() -> u16`), `PieceView` (including `value: u16`), `Board`, `GridBoard<P, MAX_CELLS>`, `TopologyKind` (`Cells` | `Intersections`), `ReserveSlot`, `Action` (`Move` | `Drop` | `Place` | `Pass` | `Resign`), `ActionList<MAX_GAME_ACTIONS>` (`640`), `Game`, `Player`, `PlayerKind` (extensible for search engines and future MCP agents), `HumanPlayer`, `MatchSession`.
- `src/chess/` — Concrete `ChessPiece`, `ChessBoard`, `ChessGame` with full FIDE legality, incremental Zobrist hashing, SAN/UCI formatting, fail-closed FEN parsing, and exact Perft verification.
- `src/engine/` — Bounded-memory `SearchEngine` and `ChessAgent` (fixed power-of-2 16-byte TT clamped to `1..=64` MiB, PeSTO tapered evaluation, iterative-deepening PVS, aspiration windows, quiescence with check evasions, null-move pruning, LMR, killer/history ordering, atomic cancellation).
- `assets/` — Canonical `32x32` sprite coverage masks sampled from Nerd Font v3 chess glyphs (`assets/chess/white/` outlined Font Awesome, `assets/chess/black/` solid Material Design), regenerated reproducibly via `make assets` (`scripts/generate_sprites.py`) and ready for future `assets/shogi/` and `assets/go/` sets.
- `src/tui/` — Pure `core`-only terminal interface (zero `crate::chess` or `crate::engine` imports), with always-on grid lines across every supported cell viewport (minimum `30x21` for `8x8` chess), shaded dark squares (`Color::Indexed(236)`) carrying full-cell background through sprites/glyphs/markers, dynamic `2x2` Unicode quadrant sprites (`8x4` at `160x50`, `6x3` at `130x42`) and crisp centered Nerd Font glyphs at compact tiers (`100x32` `ch=2`, `80x24` `ch=1`, `30x21` `ch=1`), plus a responsive side-by-side right panel (`panel_w >= 26`: Stats & Score, Captured, Last Event, scrollable auto-following History with expand/collapse via `Space`), restricted screen-space legal-target navigation when a piece is selected, `--unicode`/`--ascii` modes, live `SIGWINCH` resize, POSIX `termios`/`ioctl`/`poll`/signal RAII guard, bounded double-buffered cell-diff `ScreenBuffer` (`<= 512x256`), and single-flight lazy `AgentWorker`.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/ALGORITHMS.md](docs/ALGORITHMS.md) for full details.

## Measured Performance & Memory Footprint (Docker `--cpus=4 --memory=2g`)

- **Zero heap allocations** verified via custom `GlobalAlloc` across `generate_legal_moves`, `generate_legal_captures`, `perft(3)`, `format_san`, `SearchEngine::search`, steady-state `TuiApp` input + right-panel expand/collapse + diff repaints (0 bytes emitted on unchanged frames), and worst-case full-screen alternating-style repaints after viewport resize.
- **Perft (startpos, depth 5):** `4,865,609` nodes in `327.55 ms` (`14.85M NPS`).
- **Search (Kiwipete, depth 7):** `751,033` nodes in `485.62 ms` (`1.55M NPS`, `22,345` TT hits, fixed `16 MiB` TT).
- **TUI Diff Repaint (`100x32`, 2000 steady frames):** `10.15 us/frame`.
- **Live PTY RSS / CPU (`/proc`):**
  - Idle `HvH` (`--tt-mb 4`): **`1.98 MiB` RSS / `1.98 MiB` peak HWM, `0.0%` CPU** (zero engine memory allocated).
  - Active `EvE` (`--tt-mb 4`, two 4 MiB TTs): **`10.21 MiB` RSS / `10.21 MiB` peak HWM, `41.6%` CPU**.

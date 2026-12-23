# termchess — Architecture

## 1. Design Goal & Domain Extensibility

`termchess` is a pure standard-library Rust terminal board-game framework and Chess implementation designed around four first-class object-oriented domain abstractions:

1. **`Piece`** (`src/core/piece.rs`) — polymorphic piece contract (`side`, `kind_id`, Nerd Font v3 / Unicode / ASCII glyphs, optional `SpriteMask` embedded from `assets/`, display name, `is_promoted`, `material_value`) plus a stack-allocated `Copy` descriptor `PieceView` (including `value: u16`) so generic renderers and inspectors query any game's pieces with zero heap allocation.
2. **`Board`** (`src/core/board.rs`) — polymorphic spatial grid contract (`BoardGeometry`, `in_bounds`, `piece_at_view`, `reserve_slots`, `zobrist_hash`) backed by a reusable stack-allocated `GridBoard<P, MAX_CELLS>` container.
3. **`Game`** (`src/core/game.rs`) — polymorphic rules and match-state contract (`title`, `board`, `side_to_move`, `side_label`, `status`, `legal_actions_into`, `legal_targets_from`, `promotion_choices`, `apply_action`, `undo_last`, `export_state`, `clone_game`).
4. **`Player`** (`src/core/player.rs`) — polymorphic actor contract (`HumanPlayer`, `ChessAgent`, extensible for future MCP agents) orchestrated by `MatchSession` across three first-class modes:
   - **`HvH`** (Human vs Human)
   - **`EvH`** (Engine vs Human, human on either side)
   - **`EvE`** (Engine vs Engine, autonomous play with pause/resume/single-step/cadence controls)

### Future Game Readiness (Shogi & Go)

Without carrying speculative dead code, every core abstraction supports Chess today and Shogi/Go cleanly tomorrow:

| Capability | Chess (implemented) | Shogi (future) | Go (future) |
|---|---|---|---|
| `BoardGeometry` | `8x8`, `TopologyKind::Cells` | `9x9`, `TopologyKind::Cells` | `9x9`/`13x13`/`19x19`, `TopologyKind::Intersections` |
| `GridBoard<P, N>` | `GridBoard<ChessPiece, 64>` | `GridBoard<ShogiPiece, 81>` | `GridBoard<GoStone, 361>` |
| `Piece::is_promoted` | Promoted pieces | Promoted Shogi ranks | `false` |
| `Board::reserve_slots` | Empty slice `&[]` | Captured pieces in hand | Prisoner counts |
| `Action` | `Move { from, to, promotion }`, `Resign` | `Move`, `Drop { piece_kind, to }`, `Resign` | `Place { at }`, `Pass`, `Resign` |
| `Game::promotion_choices` | Q/R/B/N on last rank | Optional promote/keep in zone | Empty slice `&[]` |

## 2. Subsystem Boundaries & Dependency Graph

Dependencies flow strictly downward (acyclic):

```text
src/main.rs        (CLI parsing, entrypoint, --once / --bench / interactive dispatch)
   │
   ├──► src/tui/   (POSIX raw terminal, persistent ScreenBuffer diff renderer, Vim cursor UI, async worker)
   │       └──► depends ONLY on src/core/ traits (&dyn Game, &dyn Board, &dyn Player) + factory hook
   │
   ├──► src/engine/ (ChessAgent implementing Player, bounded TT, alpha-beta/PVS/quiescence, tapered eval)
   │       └──► depends on src/core/ and src/chess/
   │
   ├──► src/chess/  (ChessPiece, ChessBoard, ChessGame, Zobrist, movegen, FEN, SAN/UCI, Perft)
   │       └──► depends on src/core/
   │
   └──► src/core/   (Coord, Side, Piece, PieceView, Board, GridBoard, Action, ActionList, Game, Player, MatchSession)
           └──► zero internal dependencies; Rust std only
```

## 3. Coordinate & Board Conventions

- Canonical coordinates use `Coord { row: u8, col: u8 }` with `(0, 0)` at the top-left of the unflipped board (in Chess: `row = 0` is Rank 8, `row = 7` is Rank 1; `col = 0` is File `a`, `col = 7` is File `h`).
- Flipping the board (`f`) is strictly a viewport transform inside `src/tui/`; visual cursor movement (`h`/`j`/`k`/`l`) always maps intuitively to visual left/down/up/right on screen.

## 4. Terminal Controls & Interaction Contract

- `h` / `j` / `k` / `l` (and arrow keys): move board cursor; when a piece is selected, move strictly among deduplicated legal target squares in screen space (staying put if no target lies in that direction); when focused in the right panel, `j`/`k`/Up/Down scroll `History` or any expanded section clamped to `[0, max_scroll]`.
- `H` / `J` / `K` / `L`: switch focus between the board (`H`) and the right-side panel (`L`), and step up/down across `Stats`, `Captured`, `LastEvent`, and `History` (`K`/`J`).
- `<Space>` (board, no selection): select piece under cursor if owned by active human player and it has at least one legal action; snaps cursor to the first unique legal target square.
- `<Space>` (board, piece selected): confirm/execute action to the hovered legal target square (opening inline promotion picker `1`/`q`, `2`/`r`, `3`/`b`, `4`/`n`, or `Enter`/`Space` for Queen when promotion is required).
- `<Space>` (right panel): toggle expanded mode for the focused section.
- `u` (or `Esc`): unselect currently selected piece and restore cursor to its origin square, collapse an expanded panel section, return focus from panel to board, or close open modal.
- `m`: switch mode (`HvH`, `EvH` White, `EvH` Black, `EvE`).
- `p` / `n` / `[` / `]`: pause/resume `EvE`, single-step paused `EvE`, adjust `EvE` move delay.
- `f`: flip board perspective; `r`: restart match; `?`: keymap help; `q` / `Ctrl-C`: cancel worker and restore terminal cleanly.

## 5. Layout & Shading Invariants

- Cell-based boards keep `grid_lines = true` at every supported viewport (`bh = 1 + rows*(ch+1) + 1`, `bw = 3 + 1 + cols*(cw+1)`). For `8x8` chess, `min_viewport_for(8, 8) = (30, 21)`; smaller viewports show `Too small` with the exact minimum and exit cleanly on `q`.
- Dark squares are shaded across every cell (empty fills, sprites, glyphs, and markers) with `Color::Indexed(236)`; light squares and grid borders keep `Color::Default`.
- When viewport width leaves at least `26` columns plus a 1-column gap beside the gridded board, the four-section right panel (`src/tui/panel.rs`, `panel_views.rs`, `panel_expanded.rs`, `panel_format.rs`) renders side-by-side centered; narrower viewports hide it and reset focus to `Board`.

## 6. Strict Memory Management & Resource Contract

- **Zero external crates:** `Cargo.toml` uses pure Rust `std` and POSIX libc FFI (`termios`, `ioctl`, `poll`, signal handlers) so builds are offline-safe and binaries stay minimal.
- **Zero allocation in search/movegen hot paths:** `ActionList<256>` (internal chess movegen) and `ActionList<MAX_GAME_ACTIONS>` (`640`, game-level API supporting Chess/Go/Shogi) are stack-allocated; make/unmake returns a `Copy` `UndoEntry` kept on the call stack during tree search.
- **Bounded Transposition Table:** Single contiguous power-of-2 allocation sized strictly from `--tt-mb` (default 16 MiB, clamped to `1..=64` MiB); never grows.
- **Zero steady-state allocation in TUI repainting:** `ScreenBuffer` clamps dimensions to `<= 512x256`, owns reusable `front`/`back` cell grids and a single pre-reserved ANSI byte output buffer, and emits only changed cell diffs per frame.
- **Non-blocking single-flight lazy agent worker:** `MatchSession` is the single canonical owner of `Player` objects (zero agent memory allocated in `HvH`). On an agent turn, `AgentWorker` checks out at most one `Box<dyn Player>` to one lazily spawned background thread monitored via dual-generation (`session_gen`/`turn_gen`) + per-request `AtomicBool` cancellation every 2048 nodes, returning the player cleanly on completion/turn-cancel or dropping stale runs on session reset/quit.
- **Deterministic teardown:** `TerminalGuard` RAII is armed before entering alternate screen, detects PTY EOF/hangup (`POLLHUP`/`POLLERR`/0-byte read) without spinning, and restores original `termios`, signal handlers, cursor visibility, and primary screen on normal exit, signals, and panics.

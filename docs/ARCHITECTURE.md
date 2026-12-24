# termchess — Architecture

## 1. Design Goal & Domain Extensibility

`termchess` is a pure standard-library Rust multi-game terminal board-game suite uniting **Chess**, **Shogi**, and **Go** over four first-class object-oriented domain abstractions in `src/core/`:

1. **`Piece`** (`src/core/piece.rs`) — polymorphic piece contract (`side`, `kind_id`, Nerd Font v3 / Unicode / ASCII glyphs, optional `SpriteMask` embedded from `assets/`, display name, `is_promoted`, `material_value`) plus a stack-allocated `Copy` descriptor `PieceView` so generic renderers and panels query any game's pieces with zero heap allocation.
2. **`Board`** (`src/core/board.rs`) — polymorphic spatial grid contract (`BoardGeometry`, `in_bounds`, `piece_at_view`, `reserve_slots`, `zobrist_hash`, `col_label`, `row_label`, `format_coord`, `is_star_point`) backed by a reusable stack-allocated `GridBoard<P, MAX_CELLS>` container.
3. **`Game`** (`src/core/game.rs`) — polymorphic rules, metadata, and match-state contract (`title`, `board`, `side_to_move`, `side_label`, `status`, `legal_actions_into`, `legal_targets_from`, `promotion_choices`, `supports_drops`, `legal_drops_for`, `supports_pass`, `uses_reserve_panel`, `reserve_section_title`, `instructions`, `telemetry`, `apply_action`, `undo_last`, `export_state`, `clone_game`).
4. **`Player`** (`src/core/player.rs`) — polymorphic actor contract (`HumanPlayer`, `ChessAgent`, `ShogiAgent`, `GoAgent`, extensible for future MCP agents) orchestrated by `MatchSession` across `HvH`, `EvH` (human on either side), and `EvE`.

### Multi-Game Polymorphic Matrix

| Capability | Chess (`src/chess/`) | Shogi (`src/shogi/`) | Go (`src/go/`) |
|---|---|---|---|
| `BoardGeometry` | `8x8`, `Cells` | `9x9`, `Cells` | `9x9`/`13x13`/`19x19`, `Intersections` |
| `GridBoard<P, N>` | `GridBoard<ChessPiece, 64>` | `GridBoard<ShogiPiece, 81>` | `GridBoard<GoStone, 361>` |
| Coordinates | `a`–`h`, `8`–`1` | `9`–`1`, `a`–`i` | `A`–`T` (no `I`), `dim`–`1`, hoshi `╋` |
| Reserves / Panel | `CAPTURED` history | `IN HAND` live drops (`d`) | `PRISONERS` + live Tromp-Taylor telemetry |
| Actions | `Move`, `Resign` | `Move`, `Drop`, `Resign` | `Place`, `Pass` (`x`), `Resign` |
| Promotions | Q/R/B/N modal | Optional/mandatory promote/keep modal | None |
| Instructions | `CHESS_INSTRUCTIONS` | `SHOGI_INSTRUCTIONS` | `GO_INSTRUCTIONS` |

## 2. Subsystem Boundaries & Dependency Graph

Dependencies flow strictly downward (acyclic, enforced by `tests/hygiene_check.py`):

```text
src/main.rs, src/cli.rs, src/factory.rs  (thin composition root: CLI validation, MultiGameFactory, GAME_CATALOG)
   │
   ├──► src/tui/     (ScreenBuffer, Main Menu, tabbed Instructions, cell/intersection boards, panel, async worker)
   │       └──► depends ONLY on src/core/ traits + SessionFactory (zero crate::chess|engine|go|shogi imports)
   │
   ├──► src/engine/  (ChessAgent over alpha-beta/PVS/quiescence/TT) ──► src/core/ + src/chess/
   ├──► src/chess/   (ChessPiece, ChessBoard, ChessGame, FEN, SAN, Perft, CHESS_INSTRUCTIONS) ──► src/core/
   ├──► src/shogi/   (ShogiPiece, ShogiBoard, ShogiGame, SFEN, ShogiAgent, SHOGI_INSTRUCTIONS) ──► src/core/
   ├──► src/go/      (GoStone, GoBoard, GoGame, Tromp-Taylor scoring, SGF, GoAgent, GO_INSTRUCTIONS) ──► src/core/
   │
   └──► src/core/    (Coord, Side, Piece, Board, Action, Game, GameDescriptor, GameInstructions, GameTelemetry, Player)
           └──► zero internal dependencies; Rust std only
```

## 3. Multi-Screen Navigation & Terminal Controls

- **Startup:** Bare `termchess` opens the centered **Main Menu**; explicit `--game`, `--board-size`, `--mode`, `--fen`, or `--once` launches directly into the match; `--menu` opens Main Menu explicitly; `--instructions` opens the tabbed Instructions viewer on the `--game` tab.
- **Main Menu (`g`):** `j`/`k`/Arrows move across visible rows (`Game`, contextual `Board` size for Go, `Mode` with game-specific side names, `Start New Match`, contextual `Resume Match`, `Instructions`, `Quit`); `h`/`l`/Left/Right cycle options; `Space`/`Enter` confirms; `u`/`Esc` resumes an active match.
- **Instructions (`i`):** Tabbed, zero-allocation wrapped document viewer (`h`/`l` or `1`–`3` switches tabs resetting scroll; `j`/`k`/`Space` scrolls clamped to `[0, max_scroll]`; `u`/`Esc`/`i` restores the exact calling screen).
- **Match controls:** `hjkl`/Arrows move cursor (strictly restricted to deduplicated legal move/drop targets in screen space when selecting or dropping; scroll focused panel); `HJKL` focus board/panel sections; `Space` select/place/confirm/expand; `d` Shogi hand drop picker; `x` Go pass; `u`/`Esc` cancel/collapse/back; `m` mode switcher; `p`/`n`/`[`/`]` EvE controls; `f`/`r`/`?`/`q`/`Ctrl-C`.

## 4. Layout, Shading & Zero-Tofu Invariants

- Cell boards (Chess & Shogi) keep `grid_lines = true` across every supported viewport (`min_viewport_for(8, 8) == (30, 21)`) and shade dark squares with `Color::Indexed(236)` without bleeding onto borders or headers. Shogi distinguishes Sente (bold white), Gote (cyan), and promoted pieces (yellow/magenta bold + `+` prefix) with verified single-width zero-tofu glyphs.
- Intersection boards (Go `9x9`/`13x13`/`19x19`) draw clean box perimeters (`┌┬┐├┼┤└┴┘`), hoshi star points (`╋`) on empty intersections, high-contrast Black (`●` cyan) vs White (`○` white) stones, last-played stone highlights, and aligned multi-digit rank labels.
- Responsive right panels (`panel.rs`, `panel_views.rs`, `panel_expanded.rs`, `panel_format.rs`) appear when width leaves `>= 26` columns + 1-col gap beside the board and reset focus to `Board` when hidden.

## 5. Strict Memory Management & Resource Contract

- **Zero external crates:** Pure Rust `std` and POSIX libc FFI (`termios`, `ioctl`, `poll`, signal handlers).
- **Zero steady-state allocation:** Stack-allocated `ActionList<MAX_GAME_ACTIONS>` (`640`), `InlineText<N>`, `DropList`, pure zero-alloc `next_wrapped_slice` prose wrapper, and persistent `ScreenBuffer` (`<= 512x256`) diff rendering verified under release `GlobalAlloc` counting across Chess, Shogi, Go, Main Menu, and Instructions (`tests/zero_alloc_hotpath.rs`).
- **Single-flight lazy worker & deterministic teardown:** `MatchSession` owns `Box<dyn Player>` instances; `AgentWorker` checks out at most one player per turn gated by dual generations + `AtomicBool` cancellation; `TerminalGuard` RAII restores `termios`, cursor, and primary screen on exit, EOF/HUP, signals, and panics.

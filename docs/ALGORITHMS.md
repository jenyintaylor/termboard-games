# termchess — Algorithms & Verification Rationale

## 1. Chess Move Generation & Exact Rules (`src/chess/`)

- **Board Representation:** `ChessBoard` embeds `GridBoard<ChessPiece, 64>` alongside compact packed metadata (`castling_rights: u8`, `en_passant: Option<Coord>`, `halfmove_clock: u16`, `fullmove_number: u16`, cached king coordinates `[Coord; 2]`, and incremental `zobrist_hash: u64`).
- **Make / Unmake Stack:** Every move returns a compact `Copy` `UndoEntry` kept on the call stack during tree search (and pushed onto `ChessGame`'s `Vec<UndoEntry>` for match history/undo) rather than cloning heap state during search, restoring piece placement, castling rights, en passant target, halfmove clock, king squares, and Zobrist hash in $O(1)$.
- **Legality Enforcement:** Pseudo-legal moves are generated into a stack-allocated `ActionList<256>` (and exported through `Game::legal_actions_into` into `ActionList<MAX_GAME_ACTIONS>`, capacity 640 to fit Chess, Go, and Shogi) and filtered via `is_square_attacked` after make/unmake, eliminating subtle pin and en-passant horizontal discovered-check bugs by construction. Castling verifies king not in check, transit square not attacked, destination square not attacked, and unoccupied path.
- **Draw & Terminal Detection:**
  - Checkmate vs. stalemate distinguished when legal move count is 0 by king attack check.
  - 50-move rule triggers at `halfmove_clock >= 100`.
  - Threefold repetition counts matching `zobrist_hash` values in the reversible history window since the last irreversible move (pawn push or capture).
  - Insufficient material covers `K vs K`, `K+B vs K`, `K+N vs K`, and `K+B vs K+B` with same-colored bishops.
- **Perft Ground-Truth Verification:** Exact node counts are verified against canonical Chess Programming Wiki Perft suites:
  - Initial position: D1=20, D2=400, D3=8,902, D4=197,281, D5=4,865,609.
  - Kiwipete (`r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`): D1=48, D2=2,039, D3=97,862, D4=4,085,603.
  - Position 3 (en passant pin suite), Position 4 (promotions/castling), Position 5 (Edward's tricky position).

## 2. Chess AI Agent Engine (`src/engine/`)

- **Search Algorithm:** Iterative deepening negamax with Principal Variation Search (PVS) and aspiration stability:
  - **Quiescence search** at depth 0 over captures and promotions (plus full legal check evasions when in check, avoiding false stand-pat in mating nets) with standing-pat evaluation and MVV-LVA ordering to eliminate horizon blunders.
  - **Transposition Table (TT):** Fixed power-of-2 bucket table storing `(key_hash, best_move, score, depth, bound_flag)`. Mate scores are adjusted to/from root ply distance before storing and probing so checkmate distance remains invariant across transpositions.
  - **Null-Move Pruning:** Applied when depth `>= 3`, side is not in check, and side has non-pawn material (preventing zugzwang mis-evaluations in pawn endgames).
  - **Move Ordering:** TT move first, then captures scored by MVV-LVA, then two killer moves per ply, then bounded history heuristic table `[2][64][64]`, then remaining quiet moves.
  - **Cancellation & Time Budget:** Checks `AtomicBool` and wall-clock deadline every 2048 nodes so interactive abort latency stays bounded while preserving the best completed iteration's move.
- **Evaluation Function:** Tapered middlegame/endgame evaluation combining material values, PeSTO-inspired piece-square tables interpolated smoothly by game phase (0..=24), bishop-pair bonus, passed-pawn / doubled-pawn / isolated-pawn terms, and rook on open/semi-open file bonus.

## 3. Zero-Allocation Diffing Terminal Renderer (`src/tui/`)

- **Double Buffering:** Two flat cell buffers (`front` and `back`, size `width * height`) store compact `Copy` `Cell { ch: char, style: Style }` structs where `Style` holds `fg`, `bg`, `bold`, and `dim`.
- **Minimal ANSI Diff Emission:** Each frame renders declaratively into `back` using stack-formatted text (`std::fmt::Write` onto a stack scratch array, never `format!()` heap strings), then diffs `back[i] != front[i]`, emitting cursor positioning (`ESC[row;colH`) only on non-contiguous runs and SGR changes only when style changes, appending into a single persistent `Vec<u8>` output buffer flushed in one write.
- **Verification:** Steady-state frame repaint allocation count is asserted to be `0` using a custom counting `GlobalAlloc` test harness, alongside wall-clock microsecond benchmarks and live PTY tests.

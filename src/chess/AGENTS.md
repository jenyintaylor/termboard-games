# src/chess — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Algorithm & Perft rationale: [`../../docs/ALGORITHMS.md`](../../docs/ALGORITHMS.md).

## Layering & Ownership

- Depend only on `src/core/` and Rust `std`; never import `crate::engine` or `crate::tui`.
- Own all chess-specific rules, notation, Zobrist keys, and sprite embedding here so `src/core/` and `src/tui/` stay completely chess-agnostic.

## Rules & Hot-Path Invariants

- **Exact FIDE legality:** Filter pseudo-legal moves through `make`/`unmake` + `is_square_attacked` so pins, castling transit checks, and horizontal en-passant discovered checks cannot slip through.
- **Make/unmake & Zobrist parity:** Every move returns a `Copy` `UndoEntry` on the call stack (pushed onto `ChessGame`'s bounded history only for match undo). Unmaking must restore board squares, castling rights, en passant square, halfmove clock, cached king coordinates, and `zobrist_hash` bit-for-bit.
- **Draw & terminal state accuracy:** Preserve FIDE threefold repetition (ignoring unplayable en passant targets), 50-move clock (`halfmove_clock >= 100`), insufficient material, and checkmate-over-50-move priority when legal move count is 0.
- **Zero-alloc movegen & formatting:** Generate internal moves into stack-allocated `ActionList<256>` and format SAN/UCI without heap allocations inside hot paths.
- **Fail-closed parsing:** Reject malformed FENs, invalid en passant squares, phantom castling rights, and non-UTF-8/invalid UCI inputs with explicit errors rather than coercing.

## Sprite Assets (`sprites.rs`)

- Embed canonical masks from [`../../assets/chess/`](../../assets/chess/README.md) with `include_str!` and compile-time dimension/character assertions (`parse_mask<const N: usize>`). Keep `assets/AGENTS.md` rules in sync when updating masks.

## Verification Bar

- Any rule, movegen, `make`/`unmake`, or Zobrist change must pass full Perft suites in [`../../tests/chess_rules.rs`](../../tests/chess_rules.rs) (startpos d1–d5, Kiwipete d1–d4, Positions 3/4/5) and [`../../tests/zero_alloc_hotpath.rs`](../../tests/zero_alloc_hotpath.rs).

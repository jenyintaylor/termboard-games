# src/engine — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Search/evaluation rationale: [`../../docs/ALGORITHMS.md`](../../docs/ALGORITHMS.md).

## Layering & Ownership

- Depend only on `src/core/`, `src/chess/`, and Rust `std`; never import `crate::tui`.
- Expose `ChessAgent` as a `core::Player` implementation so engines remain swappable with humans or future MCP agents.

## Memory & Boundedness Invariants

- **Fixed transposition table (`tt.rs`):** One contiguous power-of-2 allocation of 16-byte `#[repr(C)]` `TtEntry` slots clamped strictly to `MIN_TT_MIB..=MAX_TT_MIB` (`1..=64` MiB, default `16`). Never resize or grow dynamically during search.
- **Zero allocation inside search:** Keep search, quiescence, move ordering, and evaluation completely free of heap allocations (stack `ActionList` + `UndoEntry`, bounded `[2][64][64]` history and per-ply killers).
- **Mate-score distance invariance:** Always adjust mate scores to/from root ply distance when storing and probing TT entries.

## Correctness & Cancellation

- **Cooperative cancellation:** Check the `AtomicBool` cancel flag and deadline every `2048` nodes so worker aborts return promptly without corrupting the best completed iteration's move.
- **No shortcuts that break tactics:** Quiescence search must expand legal check evasions when in check (never stand-pat in check). Null-move pruning stays disabled when in check or lacking non-pawn material.
- **Benchmark with parity:** Never claim speedups without passing [`../../tests/engine_tactics.rs`](../../tests/engine_tactics.rs), [`../../tests/zero_alloc_hotpath.rs`](../../tests/zero_alloc_hotpath.rs), and reporting `make bench` NPS alongside live RSS.

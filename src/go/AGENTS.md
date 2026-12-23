# src/go — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Core abstractions: [`../core/AGENTS.md`](../core/AGENTS.md).

## Layering & Ownership

- Depend only on `src/core/` and Rust `std`; never import `crate::chess`, `crate::engine`, or `crate::tui`.
- Keep `src/core/` and `src/tui/` completely decoupled from `crate::go`; expose `GoStone`, `GoBoard`, `GoGame`, and `GoAgent` exclusively through `core::{Piece, Board, Game, Player}`.

## Rules & Hot-Path Invariants

- **Supported sizes & topology:** Support `9x9` (default), `13x13`, and `19x19` boards over `GridBoard<GoStone, 361>` with `TopologyKind::Intersections`.
- **Exact Go legality:** Resolve multi-group captures before suicide validation, reject self-capture suicides, enforce positional superko via stone-only Zobrist hash history, and allow snapback recaptures whose stone layout is new.
- **Reversible undo & Zobrist parity:** Every move (place, capture, pass, resign) must revert cleanly via `undo_last` restoring board stones, prisoner counts, `Board::reserve_slots`, `captured_material_delta`, `stone_hash`, and `Board::zobrist_hash` bit-for-bit.
- **Tromp-Taylor scoring & notation:** Double consecutive pass terminates via exact integer half-point Tromp-Taylor area scoring (`stones + surrounded territory + 6.5 komi`, `EndReason::Territory`). Format/parse standard Go coordinates skipping `'I'` (`A..=H`, `J..=T`) fail-closed and export valid SGF FF[4].
- **Zero-alloc hot paths:** Legal move generation, liberty/capture resolution, Tromp-Taylor scoring, static evaluation, and `GoSearchEngine::search` must perform zero heap allocations.

## Bounded Engine & Cancellation

- **Bounded memory:** `GoTranspositionTable` is one fixed power-of-2 allocation clamped to `1..=16` MiB (`MIN_GO_TT_MIB..=MAX_GO_TT_MIB`), and `GoSearchEngine` reuses fixed pre-allocated scratch buffers without dynamic growth.
- **Cooperative cancellation & pass discipline:** Poll `AtomicBool` cancel, wall-clock deadline, and node caps every 256 nodes. Exclude own true eyes and hopeless self-ataris, and pass cleanly when no constructive move remains so `EvE` matches terminate naturally.

## Verification Bar

- Any Go rules, scoring, SGF, or `GoAgent` change must pass [`../../tests/go_rules.rs`](../../tests/go_rules.rs), [`../../tests/zero_alloc_hotpath.rs`](../../tests/zero_alloc_hotpath.rs), and `python3 tests/hygiene_check.py`.

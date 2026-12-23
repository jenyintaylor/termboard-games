# src/shogi — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Core abstractions: [`../core/AGENTS.md`](../core/AGENTS.md).

## Layering & Ownership

- Depend only on `src/core/` and Rust `std`; never import `crate::chess`, `crate::engine`, `crate::go`, or `crate::tui`.
- Keep `src/core/` and `src/tui/` completely decoupled from `crate::shogi`; expose `ShogiPiece`, `ShogiBoard`, `ShogiGame`, and `ShogiAgent` exclusively through `core::{Piece, Board, Game, Player}`.

## Rules & Hot-Path Invariants

- **Board & piece contracts:** Use `GridBoard<ShogiPiece, 81>` with `TopologyKind::Cells`, all 8 base pieces, and all 6 promoted forms. Sente (`Side::First`) advances toward row `0`; Gote (`Side::Second`) advances toward row `8`.
- **Zero-tofu piece glyphs:** Never emit CJK kanji in `PieceView::{nerd, unicode, ascii}` (unsupported by `DejaVuSansMono.ttf`); keep single-char universally renderable glyphs with clear base/promoted and directional distinction.
- **Exact promotions & drops:** Offer `[Promote, Keep]` via `Game::promotion_choices` for optional promotions in/out/within the 3-rank promotion zone, and `[Promote]` only when mandatory (Pawn/Lance on final rank, Knight on last 2 ranks). Enforce empty-square drops, Nifu, dead-rank drops, check evasion, and Uchifuzume (drop-pawn checkmate forbidden; non-mate pawn drop check and non-pawn drop mate allowed).
- **Reversible undo, Sennichite & SFEN:** Every `make_move`/`unmake_move` and `undo_last` must restore board squares, hands, `Board::reserve_slots`, king coordinates, pawn-file counts, and incremental Zobrist hash (covering board + hands + side to move) bit-for-bit. Trigger `DrawReason::Repetition` on 4-fold Sennichite. Parse SFEN fail-closed and export canonical SFEN.
- **Zero-alloc hot paths:** Legal move/drop generation, attack/check queries, `make_move`/`unmake_move`, notation formatting, static evaluation, and `ShogiSearchEngine::search` must perform zero heap allocations.

## Bounded Engine & Cancellation

- **Bounded memory:** `ShogiTranspositionTable` is one fixed power-of-2 allocation clamped to `1..=16` MiB (`MIN_SHOGI_TT_MIB..=MAX_SHOGI_TT_MIB`), and `ShogiSearchEngine` owns one pre-allocated `ShogiSearchScratch` without dynamic growth.
- **Cooperative cancellation:** Poll `AtomicBool` cancel, wall-clock deadline, and node caps every 256 nodes, preserving the best completed iteration's move.

## Verification Bar

- Any Shogi rules, SFEN, notation, or `ShogiAgent` change must pass [`../../tests/shogi_rules.rs`](../../tests/shogi_rules.rs), [`../../tests/zero_alloc_hotpath.rs`](../../tests/zero_alloc_hotpath.rs), and `python3 tests/hygiene_check.py`.

# Experience — 20261223211108_implement-complete--production-g

**Domain:** rust-boardgames
**Task:** Implement complete, production-grade Japanese Shogi (`src/shogi/`) and a capable bounded-memory Shogi engine (`ShogiAgent`) in `termchess`, conforming strictly to all standing rules in `AGENTS.md`, `src/core/AGENTS.md`, `assets/AGENTS.md`, and `tests/AGENTS.md`.

Outcome & Quality Bar (high expectations — zero toy shortcuts):
1. Complete 9x9 Shogi Rules (`src/shogi/` implementing `core::{Piece, Bo
**Components:** AGENTS.md (446c)

## Edits Relative to Base
Adopted harness `agg1` made no changes relative to `base_harness` (`KEEP_BASE`): `adopted_harness/AGENTS.md` (7 lines, 446 chars) is identical to `base_harness/AGENTS.md`, with zero added skills, subagents, scripts, or hooks. It was selected over heavier proposals (`dom1`: 2154-char `AGENTS.md` + 2 domain skills; `inv1`: 1379-char `AGENTS.md` + `spec-auditor` subagent + 1 script + 1 hook).

## Lesson
- **cue:** Implementing or evolving a harness for a `rust-boardgames` rules-and-engine task in a repository that already provides scoped `AGENTS.md` contracts and automated verification suites (formatting, clippy, zero-allocation, and hygiene checks).
- **lesson:** Prefer keeping the minimal base harness (`KEEP_BASE`) rather than adding heavy prompt wrappers, domain skills, subagents, or custom hooks when repo-local contracts already constrain architecture and hygiene. Where guidance or review focus is needed, prioritize verification depth and invariant rigor over boilerplate: (1) run Perft to the first depth that exercises real captures, promotions/special rules, and multi-ply `make_move`/`unmake_move` parity rather than stopping at quiet-only plies; (2) test fail-closed state/notation conservation invariants, TT size clamping boundaries, tighter cancellation polling intervals, and full game-to-checkmate conversion (`EvH`/`EvE`) rather than short fixed-ply smoke tests; and (3) maintain O(1) incremental board state for hot-path legality constraints.
- **evidence:** On the 9x9 Shogi + `ShogiAgent` task, `agg1` (`KEEP_BASE`, 446c `AGENTS.md`, no added components) beat the competing edited harness while both finalists produced 20-file, <=475-line, zero-dep implementations passing `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release`, zero-alloc, and hygiene checks. The winning `agg1` rollout (`cand_B`) edged ahead on Perft(3) (`25,470` nodes in 0.55s, exercising captures and optional promotions, vs `cand_A` stopping at quiet-only Perft(2)=`900`), fail-closed SFEN piece-conservation validation, tactical/engine boundary coverage (mate-in-1 drop & board move, mate-in-2, TT clamping `0`/`999`, 256-node vs 1024-node cancellation polling, and full `EvH`/`EvE` checkmate conversion vs a 12-ply `EvE` smoke test), and O(1) incremental per-file pawn tracking for Nifu checks.
- **confidence:** medium

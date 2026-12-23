# Harness2 Library — rust-boardgames

Reusable harnesses and distilled lessons adopted across prior tasks in this domain.
Browse `harnesses/<entry>/EXPERIENCE.md` and copy useful components into `context/harness/`.

## 20261223211108_implement-complete--production-g
- **components:** AGENTS.md (446c)
- **cue:** Implementing or evolving a harness for a `rust-boardgames` rules-and-engine task in a repository that already provides scoped `AGENTS.md` contracts and automated verification suites (formatting, clippy, zero-allocation, and hygiene checks).
- **lesson:** Prefer keeping the minimal base harness (`KEEP_BASE`) rather than adding heavy prompt wrappers, domain skills, subagents, or custom hooks when repo-local contracts already constrain architecture and hygiene. Where guidance or review focus is needed, prioritize verification depth and invariant rigor over boilerplate: (1) run Perft to the first depth that exercises real captures, promotions/special rules, and multi-ply `make_move`/`unmake_move` parity rather than stopping at quiet-only plies; (2) test fail-closed state/notation conservation invariants, TT size clamping boundaries, tighter cancellation polling intervals, and full game-to-checkmate conversion (`EvH`/`EvE`) rather than short fixed-ply smoke tests; and (3) maintain O(1) incremental board state for hot-path legality constraints.

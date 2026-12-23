# src/core — Standing Rules

Extends [`../../AGENTS.md`](../../AGENTS.md). Architecture overview: [`../../docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md).

## Dependency & Purity Boundary

- **Zero upward dependencies:** Never import `crate::chess`, `crate::engine`, or `crate::tui` (enforced by `tests/hygiene_check.py` for `crate::(chess|engine)`).
- **Pure Rust `std` only:** Keep domain traits game-agnostic so Chess, Shogi, Go, and future MCP/external players plug in without modifying `src/core/`.

## Polymorphic Contracts

- **`Piece` & `PieceView` (`piece.rs`):** Keep `PieceView` `Copy`, compact, and stack-allocated. Multi-resolution quadrant sprites go through `Piece::sprite_masks()` + `PieceView::sprite_for(draw_w, draw_h)` with fallback to `Piece::sprite()`. Never bake game-specific piece kinds or glyph tables into `core`.
- **`Board` & `GridBoard<P, MAX_CELLS>` (`board.rs`):** Support both `TopologyKind::Cells` (Chess, Shogi) and `TopologyKind::Intersections` (Go), plus `reserve_slots()` for drops/prisoners.
- **`Action` & `ActionList<MAX_GAME_ACTIONS>` (`action.rs`):** Keep `ActionList` and `InlineText` strictly stack-allocated and fixed-capacity; capacity `MAX_GAME_ACTIONS` (`640`) must cover Chess, Go (`19x19`), and Shogi without heap growth. Failing pushes return `false` rather than reallocating.
- **`Game` (`game.rs`):** Keep `legal_actions_into` and `legal_targets_from` writing into caller-provided `ActionList` buffers so UI and engine paths stay allocation-free.
- **`Player` & `MatchSession` (`player.rs`):** `MatchSession` is the single canonical owner of `Box<dyn Player>` instances; never duplicate player ownership across UI/worker state. Clamp `SearchLimits` explicitly via `.clamped()`.

## Extensibility & Verification

- Keep default trait methods conservative so minimal games (e.g., single-glyph stones or single-mask sprites) stay simple to implement.
- Changes to `src/core/` must preserve or expand [`../../tests/core_extensibility.rs`](../../tests/core_extensibility.rs) (Shogi `9x9` cells/promotion, Go `19x19` intersections, fixed capacities, UTF-8-safe `InlineText` truncation) and [`../../tests/zero_alloc_hotpath.rs`](../../tests/zero_alloc_hotpath.rs).

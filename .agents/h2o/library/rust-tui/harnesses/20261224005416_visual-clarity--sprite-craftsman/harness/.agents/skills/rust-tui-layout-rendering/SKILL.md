---
name: rust-tui-layout-rendering
description: Cell and intersection board geometry math, dynamic aspect-ratio-preserving scaling ladders, exact minimum viewport bounds, tight vertical chrome budgets without duplicate footer content, responsive side panels, centered cards, and full-cell dark-square shading for zero-dependency Rust TUIs.
---

# Rust TUI Layout & Rendering

Apply these invariants whenever modifying board layout, viewport scaling ladders, chrome row budgets, menus, document viewers, panels, or cell shading.

## 1. Exact Grid Geometry, Tight Chrome Budgets & Minimum Viewport Bounds
- Derive outer board dimensions and `min_viewport_for(rows, cols)` from the **exact** rendered chrome invariant (single source of truth). Never drop grid lines or borders silently just to squeeze `+1` row of cell height.
- For gridded cell boards (`rows x cols` with 1-cell grid dividers, outer borders, and label gutters):
  - `board_h = top_labels + 1 + rows * (cell_h + 1)` and `board_w = gutter_w + 1 + cols * (cell_w + 1)`.
  - Check concrete row budgets on taller grids (e.g., `9x9` needs `9 * cell_h + 11` rows: `20` at `ch=1`, `29` at `ch=2`, `38` at `ch=3`, `47` at `ch=4`). At `100x32` (`32` rows), `ch=2` leaves only `3` rows for header + footer; at `160x50`, `ch=4` leaves `3` rows. A single superfluous blank row or duplicated footer line collapses `9x9` from `ch=2` down to `ch=1`!
  - **Never duplicate side-panel content in the bottom footer:** When the right side panel is visible, omit redundant reserve/hand/history lines from the footer so the board captures those vertical rows and reaches the next sprite tier cleanly. Only render compact reserve/history footer rows when the side panel is hidden.
- Parameterize `min_viewport_for(rows, cols)` using the smallest legal cell/step size plus mandatory chrome. Verify boundary behavior on **every** screen (Match, Main Menu, Instructions):
  - `(min_w, min_h)` renders cleanly with full borders/grid lines and zero wrapping.
  - `(min_w - 1, min_h)` and `(min_w, min_h - 1)` render the shared `Too small` box reporting the exact minimum and exit cleanly on `q` / `Ctrl-C`.

## 2. Dynamic Aspect-Preserving Scaling Ladders for Intersection Boards
- Never cap intersection boards at a cramped hardcoded ceiling like `[(4, 2), (3, 1), (2, 1)]` — on `9x9` or `13x13` boards in `130x42`/`160x50` terminals, that leaves most of the viewport empty.
- Use a descending aspect-preserving `(col_step, row_step)` ladder matching terminal ~`1:2` cell geometry (`col_step = 2 * row_step` where height permits, e.g., `[(10, 5), (8, 4), (6, 3), (4, 2), (3, 1), (2, 1)]`):
  - Prefer the largest `(col_step, row_step)` that fits **with** the right side panel (`panel_w >= MIN_PANEL_W`) when terminal width comfortably supports a panel, then fall back to board-only fits on narrow/compact panes.
  - Account for multi-digit right-aligned rank gutters (`10`–`19`) and outer stone/cursor overhang padding (`>= 1` cell around outer edges when sprites/brackets extend past perimeter intersections) so double-digit coordinates or wide stone sprites never clip or shift the grid.

## 3. Responsive Side Panels & Centered Card Screens
- Reserve `total_w = board_w + gap + panel_w` (e.g., `gap = 1`) when the sidebar is visible; center using `total_w` when visible and `board_w` alone when hidden.
- Gate sidebar visibility on a real readability threshold (`panel_w >= MIN_PANEL_W`). If a resize hides the panel, **immediately** collapse any expanded section and reset focus back to the board so input never targets an invisible pane.
- For centered cards (Main Menu, Instructions, Modals), share compact rounded-border card, pill/tab strip, and horizontal-rule helpers so aesthetics stay consistent and files stay well under line caps.
- Compute inner text widths from column counts (minus border and padding), truncate strictly on UTF-8 char/display-cell boundaries (never byte offsets), and pad remaining columns to preserve straight right borders (`│`). Re-clamp scroll offsets whenever viewport height or expanded mode changes.

## 4. Full-Cell Dark-Square Shading & Zero Border Bleed
- In terminal cell buffers, a cell background written during empty-square fill does **not** persist when a sprite, glyph, or marker later overwrites the cell with `Color::Default` or omits `bg`.
- Thread the resolved square background `bg: Color` into **every** draw helper touching a cell-board square: empty fill, quadrant sprites, single-cell glyphs, carved badges, corner/selection markers, and overlays.
- For checkerboard cell boards (`Board::has_checkerboard() == true`), shade dark squares with a muted neutral charcoal/slate ramp (e.g., `Color::Indexed(236)`) and restore `Color::Default` on light squares, grid borders, gutters, and panel gaps so background color never bleeds outside dark squares.
- For uniform cell boards (`Board::has_checkerboard() == false`), keep all squares on `Color::Default` (highlighting only active selection, legal targets, last move, cursor, or check) so directional colored pieces leap off the grid cleanly.

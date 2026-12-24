---
name: rust-tui-layout-rendering
description: Cell and intersection board geometry math, exact minimum viewport bounds, responsive side panels, centered menu/viewer cards, full-cell dark/light shading, dark-theme piece/stone contrast, multi-resolution sprites, and zero-tofu single-cell glyph rendering for zero-dependency Rust TUIs.
---

# Rust TUI Layout & Rendering

Apply these invariants whenever modifying board layout, viewport thresholds, menus, document viewers, colors, sprites, glyphs, overlays, or side panels.

## 1. Exact Grid, Intersection & Minimum Viewport Math
- Derive outer board dimensions and `min_viewport_for(rows, cols)` from the **exact** rendered chrome invariant (single source of truth). Never keep a silent fallback that drops grid lines or borders just to squeeze `+1` row of cell height.
- For gridded cell boards (`rows x cols` with 1-cell grid dividers, outer borders, and label gutters), verify the formula against actual border/label placement:
  - Example shape: `board_h = top_labels + 1 + rows * (cell_h + 1)` and `board_w = gutter_w + 1 + cols * (cell_w + 1)` plus mandatory header/footer rows.
  - Parameterize `min_viewport_for(rows, cols)` using the smallest legal cell size (`cell_h = 1`, minimum readable `cell_w >= 2`) plus mandatory chrome.
- For intersection boards (`9x9`, `13x13`, `19x19`), account for multi-digit right-aligned rank gutters (`10`–`19`) and horizontal column step (`col_step >= 2` for square aspect ratio) so double-digit coordinates never shift the grid horizontally.
- Verify boundary behavior on **every** screen (Match, Main Menu, Instructions/Viewer):
  - `(min_w, min_h)` renders cleanly with full borders/grid lines and zero wrapping.
  - `(min_w - 1, min_h)` and `(min_w, min_h - 1)` show the shared `Too small` box reporting the exact minimum and exit cleanly on `q` / `Ctrl-C`.

## 2. Responsive Side Panels & Centered Card Screens
- When an optional sidebar shares the viewport with a board, reserve `total_w = board_w + gap + panel_w` (e.g., `gap = 1`). Center using `total_w` when visible, and `board_w` alone when hidden.
- Gate sidebar visibility on a real readability threshold (`panel_w >= MIN_PANEL_W`). If a resize hides the panel, **immediately** collapse any expanded section and reset focus back to the board so input never targets an invisible pane.
- For centered cards (Main Menu, Instructions, Modals), share compact rounded-border card, pill/tab strip, and horizontal-rule helpers so aesthetics (border palette, accent/focus/active colors) stay consistent and files stay well under line caps.
- Compute inner text widths from column counts (minus border and padding), truncate strictly on UTF-8 char/display-cell boundaries (never byte offsets), and pad remaining columns to preserve straight right borders (`│`). Re-clamp scroll offsets whenever viewport height or expanded mode changes.

## 3. Full-Cell Background Shading & Dark-Theme Contrast
- In terminal cell buffers, a cell background written during empty-square fill does **not** persist when a sprite, glyph, or marker later overwrites the cell with `Color::Default` or omits `bg`.
- Thread the resolved square background `bg: Color` into **every** draw helper touching a cell-board square: empty fill, half-block/pixel sprites, single-cell glyphs, corner/selection markers, and overlays.
- For shaded dark squares in 256-color terminals, use a muted neutral charcoal/slate ramp (e.g., `Color::Indexed(236)`) and keep light squares and grid borders on `Color::Default` with clean SGR resets so background color never bleeds into grid lines, gutters, or panel gaps.
- Verify foreground contrast for **both** sides against **both** square shades (and against dark terminal backgrounds for intersection boards):
  - Never draw "black" pieces/stones in pure black or dark gray on a dark-slate terminal where they vanish; use an unmistakable high-contrast hue (e.g., crisp cyan/slate-blue or bold distinct glyph) vs bright white for the opposing side.
  - Keep cursor, selected origin, legal move/drop targets, check/capture alerts, and last-move highlights unmistakable without obscuring piece/stone glyphs.

## 4. Intersection Perimeters, Multi-Resolution Sprites & Zero-Tofu Glyphs
- On intersection boards, draw clean perimeter corners and edges (`┌ ┬ ┐`, `├ ┼ ┤`, `└ ┴ ┘`) instead of raw `┼` along outer edges, connect columns with `─` when `col_step > 1`, and draw hoshi star points (`╋` or bold marker) **only** on empty intersections (stones replace them cleanly).
- Check every `cell_h` tier explicitly for cell boards: sprites built for `cell_h >= 3` look cramped at `cell_h = 2`; at small heights, render a crisp centered glyph respecting the active glyph mode while filling surrounding square cells with `bg`.
- Enforce the **single-cell zero-tofu glyph invariant** in fixed 1-column `ScreenBuffer` grids:
  - Never emit CJK fullwidth characters (2 columns wide), emoji, `\u{FE0F}` variation selectors, or unverified Unicode codepoints into 1-column cells — they either corrupt column alignment or render as tofu boxes (`□`) in headless monospace/Nerd fonts.
  - For games with side orientation and promotion (e.g., Shogi), distinguish sides and promoted pieces cleanly within `cell_w >= 2` using verified single-width glyphs/tokens, distinct side colors, and an explicit promotion indicator (such as `+` prefix + promoted accent color).

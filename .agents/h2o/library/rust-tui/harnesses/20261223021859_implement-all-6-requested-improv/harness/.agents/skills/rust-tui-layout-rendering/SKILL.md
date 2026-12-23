---
name: rust-tui-layout-rendering
description: Grid/board geometry math, exact minimum viewport bounds, responsive side panels, full-cell dark/light background shading, multi-resolution sprite/glyph rendering, contrast, and box-border clipping for zero-dependency Rust TUIs.
---

# Rust TUI Layout & Rendering

Apply these invariants whenever modifying board layout, viewport thresholds, colors, sprites, glyphs, overlays, or side panels.

## 1. Exact Grid & Minimum Viewport Math
- Derive outer board dimensions and `min_viewport_for(rows, cols)` from the **exact** rendered chrome invariant (single source of truth). Never keep a silent fallback that drops grid lines or borders just to squeeze `+1` row of cell height.
- For a gridded `rows x cols` board with 1-cell grid dividers, outer borders, and label gutters, verify the exact formula against the renderer's actual border/label placement:
  - Example shape: `board_h = top_labels + 1 + rows * (cell_h + 1)` and `board_w = gutter_w + 1 + cols * (cell_w + 1)` (adjust only for actual header/footer/status rows outside the board).
- Parameterize `min_viewport_for(rows, cols)` by board dimensions using the smallest legal cell size (`cell_h = 1` and minimum readable `cell_w`, typically `2` for square aspect compensation) plus mandatory outer chrome.
- Verify boundary behavior explicitly:
  - `(min_w, min_h)` renders cleanly with full grid lines and no slicing/wrapping.
  - `(min_w - 1, min_h)` and `(min_w, min_h - 1)` show the "Too small" screen with the exact minimum reported and exit cleanly on `q` / `Ctrl-C`.
  - Check each target viewport size (e.g., compact `80x24` and wider tiers) using exact integer division so `cell_h` and `cell_w` match the expected grid tier.

## 2. Responsive Side-by-Side Panel Layout
- When an optional sidebar shares the viewport with a board, reserve `total_w = board_w + gap + panel_w` (e.g., `gap = 1`).
- Center using `total_w` when the panel is visible, and using `board_w` alone when hidden.
- Keep panel height aligned within the board/content budget so top headers, section borders, and bottom status bars never collide or clip.
- Gate visibility on a real readability threshold (`panel_w >= MIN_PANEL_W`). If a resize hides the panel, **immediately** collapse any expanded section and reset focus back to the main board so keyboard input never targets an invisible pane.
- Re-clamp panel scroll offsets whenever viewport height or expanded mode changes.

## 3. Full-Cell Background Shading & Contrast
- In terminal cell buffers, a cell background written during empty-square fill does **not** persist when a sprite, glyph, or corner marker later overwrites the cell with `Color::Default` or omits `bg`.
- Thread the resolved square background `bg: Color` into **every** draw helper touching that square: empty fill, half-block/pixel sprites, single-cell glyphs, corner/selection markers, and overlays.
- For shaded dark squares in 256-color terminals, use a muted neutral charcoal/slate ramp value (avoid saturated slabs) and keep light squares on `Color::Default` (resetting SGR cleanly at square edges so background color never bleeds into grid lines, gutters, or panel gaps).
- Verify foreground contrast for **both** light/outlined and dark/solid pieces against **both** light and dark square backgrounds, and across all glyph modes (Nerd Font / Unicode / ASCII).
- Keep semantic highlights (cursor, selected origin, check/capture alert, last-move accent) unmistakable on both square colors without obscuring the piece glyph or leaving stray color bleed.

## 4. Multi-Resolution Sprites, Glyphs & Borders
- Sprites designed for tall cells (`cell_h >= 3`) often look cramped or unreadable at `cell_h = 2`. Check every `cell_h` tier explicitly: at `cell_h = 2` (and `cell_h = 1`), either render a well-proportioned sprite or center a crisp single-cell glyph respecting the active glyph mode, filling every surrounding cell of the square with the square's `bg`.
- Account for terminal glyph cell widths carefully: Nerd Font Mono PUA glyphs are single-cell, whereas emoji or fullwidth symbols can occupy 2 cells and corrupt column alignment. Avoid `\u{FE0F}` variation selectors in fixed-cell grids.
- For bordered panel text, compute inner width from column counts (minus border and padding), truncate strictly on UTF-8 char/display-cell boundaries (never byte offsets), and pad remaining columns to preserve straight right borders (`│`).

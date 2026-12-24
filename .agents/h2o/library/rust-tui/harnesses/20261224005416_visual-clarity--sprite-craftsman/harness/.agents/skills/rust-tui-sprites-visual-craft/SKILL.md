---
name: rust-tui-sprites-visual-craft
description: Quadrant-block 2x2 sprite masks via include_str! and const fn validation, single-source directional vertical flip and recoloring, two-pass transparent intersection overlays, carved sprite identity badges, multi-tier ch>=3/ch=2/ch=1 legibility, dark-terminal figure-ground contrast, quiet landmarks, and spatially decoupled cursor/last-move overlays.
---

# Rust TUI Sprites & Visual Craft

Apply these practitioner rules whenever creating or upgrading terminal sprites, board styling, piece palettes, landmarks, or multi-tier compact renderers.

## 1. Single-Source Quadrant-Block Sprite Pipeline
- Terminal cells have roughly `1:2` width-to-height aspect ratio; encoding each cell as a `2x2` sub-pixel block using the 16 Unicode Block Elements quadrant glyphs (` `, `▗`, `▖`, `▄`, `▝`, `▐`, `▞`, `▟`, `▘`, `▚`, `▌`, `▙`, `▀`, `▜`, `▛`, `█`) yields crisp, zero-tofu single-width silhouettes in `DejaVuSansMono.ttf`:
  - `8x4` sub-pixels -> `4x2` cells (ideal for `ch=2` or intersection step `(6, 3)`).
  - `12x6` sub-pixels -> `6x3` cells (exact 1:1 for `ch=3` or intersection step `(8, 4)`).
  - `16x8` sub-pixels -> `8x4` cells (exact 1:1 for `ch=4`, intersection step `(10, 5)`, and integer-filtered fallback for larger cells).
- Store `.txt` silhouette masks (`.` = empty, `#` = solid) under `assets/<game>/<WxH>/`, embed via `include_str!`, and parse with a `const fn` that asserts exact width, height, and valid characters at compile time (zero runtime allocation, zero silent malformed masks).
- **Single-source rule:** Never duplicate mask files for opposing sides or promoted states.
  - Recolor at render time from a semantic side/state palette.
  - For directional pieces (e.g., Shogi koma pointing toward the opponent), store ONE canonical upward-pointing silhouette per base rank and mirror vertically inside the generic TUI sprite rasterizer: `faces_up = (piece.side == Side::First) ^ board_flipped`, `flip_y = !faces_up`.

## 2. Opaque Cell-Board vs Two-Pass Transparent Intersection Rasterization
- **Cell boards (Chess, Shogi):** Thread the resolved square background `sq_bg: Color` into every sprite cell so empty sub-pixels inherit `sq_bg` cleanly with zero background dropouts or border bleed.
- **Intersection boards (Go):** Render in **two passes** so grid lines connect unbroken right up to round stone edges:
  1. Pass 1 draws the complete outer box perimeter (`┌┬┐`, `├┼┤`, `└┴┘`), connecting horizontal (`─`) and vertical (`│`) grid segments across `col_step`/`row_step`, and quiet neutral hoshi star points on empty intersections.
  2. Pass 2 centers each stone sprite over its intersection with `transparent_empty = true` (skipping completely empty `0b0000` quadrant cells so existing grid lines remain untouched, while non-empty boundary quadrant cells overwrite only the covered area cleanly).

## 3. Multi-Tier Legibility & Carved Identity (Never Mysterious Blobs)
- Design every visual tier deliberately so pieces/stones stay unmistakable from `160x50` down to `80x24` multiplexed panes:
  - **Large sprite tiers (`ch >= 3`):** Combine distinct rank silhouette proportions (e.g., King broadest -> Pawn slimmest) with an unmistakable high-contrast **carved identity badge** on directional/wedge silhouettes where shapes alone are too similar. Render the badge (`K`, `R`, `+R`, etc.) centered inside the solid interior core (shifted slightly toward the broad base, never clipping the narrow apex) using inverted contrast (`fg = dark background`, `bg = piece color`) so it reads immediately at a glance.
  - **Medium tier (`ch == 2`):** Do not drop straight to a tiny 1-char glyph when 2 rows are available:
    - For directional cell pieces, draw a 2-row micro-koma tile: tapered directional wedge cap on the facing row (e.g., `▗█▖` up / `▝█▘` down) paired with a bold unambiguous letter/promoted token (`K`, `+R`) on the body row.
    - For intersection stones (`ch == 2, cw >= 4`), draw a bold multi-column rounded block stone (e.g., `▐█▌`) rather than a 1-cell dot.
  - **Compact tier (`ch == 1`, e.g. `80x24` or `19x19` Go):**
    - For directional pieces, pair a crisp directional caret with a bold letter token (`▲K`/`▼K`, `▲+R`/`▼+B`) — never cryptic dingbats (`★`, `◆`, `✧`, or cross-game Chess symbols like `+♕`).
    - For intersection stones on dark terminals, render solid `●` for **both** sides in high-contrast hues (e.g., luminous bold white `Color::Ansi(15)` vs vivid cyan `Color::Ansi(6)`). Avoid thin hollow `○` on dark terminals where bright hairlines dissolve into box-drawing intersections.
- **Zero-tofu single-width rule:** Every emitted character must have display width `1` and exist in the verified monospace/Nerd font stack — zero CJK kanji, zero emoji, zero `\u{FE0F}` variation selectors.

## 4. Figure-Ground Hierarchy, Semantic Color Lanes & Decoupled Overlays
- **Board shading belongs to the game's visual grammar:** Expose `Board::has_checkerboard() -> bool` (default `true` for Chess `Color::Indexed(236)` alternating squares; `false` for calm uniform Shogiban grids) and optional `Board::is_grid_marker(row, col)` for subtle zone-corner dots (`•`).
- **Demote static board landmarks below pieces:** Hoshi star points, promotion-zone dots, grid lines, and coordinate labels MUST use quiet muted neutral tones (e.g., `Color::Indexed(244..246)` with subtle `•`/`·`), NEVER bold weight and NEVER sharing a player's piece hue (like bold cyan `╋`, which visually masquerades as a stone).
- **Non-colliding semantic color lanes on dark slate:** Keep side colors (cyan / bright white), promoted state (vermilion/coral `shu-iro`, e.g., `Color::Indexed(203)` — distinct from yellow cursor and muddy magenta), cursor (crisp yellow), legal targets (green), and check/alert (red border/marker) visually disjoint.
- **Decouple simultaneous overlays (`is_cursor` + `is_last` + `in_check`):** Never write `if is_cursor { ... } else if is_last { ... }` — immediately after placing a stone or moving a piece, the cursor sits on the last-played coordinate and would erase the last-move indicator. Assign separate spatial channels: cursor owns outer brackets/corner frames around the cell/stone, while last-move owns an inner contrasting marker (`◉`/`○` or inner corner badge) so both remain legible simultaneously.

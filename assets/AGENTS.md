# assets — Standing Rules

Extends [`../AGENTS.md`](../AGENTS.md). Chess-specific asset table: [`chess/README.md`](chess/README.md).

## Layout & Format Conventions

- Organize sprite assets by game and exact sub-pixel dimensions: `assets/<game>/<W>x<H>/<piece>.txt` (for example, `assets/chess/12x6/king.txt`, `assets/chess/16x8/king.txt`). Future games (`assets/shogi/`, `assets/go/`) follow the same layout.
- Each `.txt` mask contains exact `H` rows of `W` ASCII coverage chars: `.` (`0`), `1`–`9` (`10%`–`90%`), `#` (`100%`). No comments, headers, or trailing blank rows.

## Design & Single-Source Rules

- **Shared silhouettes, palette colors:** Where sides differ only by color in the terminal palette, store one canonical silhouette set rather than duplicating side folders.
- **Exact quadrant alignment:** Prefer hand-aligned symmetric silhouettes at low sub-pixel counts (`12x6` for `ch=3`, `16x8` for `ch=4`) over downsampling thin/hollow font outlines, which collapse into illegible artifacts.
- **One source of truth:** Never keep duplicate asset-generator scripts or stale unused mask directories in the tree.
- **Compile-time validation:** Every committed mask must be embedded with `include_str!` and validated for exact dimensions and valid characters at compile time (`src/<game>/sprites.rs`).
- **Visual verification required:** After editing any mask, run `make shot` and visually inspect every affected viewport PNG (`ch=3`, `ch=4`, and compact glyph tiers) alongside `tests/tui_sprites.rs` (or the game's equivalent).

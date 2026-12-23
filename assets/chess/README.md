# Chess Sprite Assets

Canonical symmetric silhouette masks rendered as `2x2` Unicode quadrant sprites (`▗▖▄▝▐▞▟▘▚▌▙▀▜▛█`):

| Directory | Dimensions | Terminal Square | Role |
|---|---|---|---|
| `assets/chess/12x6/` | `12x6` sub-pixels | `6x3` cells (`ch=3`) | Exact 1:1 quadrant silhouettes |
| `assets/chess/16x8/` | `16x8` sub-pixels | `8x4` cells (`ch=4`, fallback `ch >= 5`) | Exact 1:1 quadrant silhouettes and integer-filtered fallback |

Both sides share the same crisp solid silhouettes; White and Black remain distinguished by terminal foreground color (bold default foreground vs cyan). At compact cell heights (`ch <= 2`), the renderer switches directly to single-cell Nerd Font v3 glyphs (`nf-fa-chess_*` outlined White, `nf-md-chess_*` solid Black).

## Format

Each `.txt` file contains exact ASCII coverage rows matching its directory dimensions (`.` = `0`, `1`–`9` = `10%`–`90%`, `#` = `100%`). `src/chess/sprites.rs` embeds and validates every mask at compile time (`include_str!`), `PieceView::sprite_for` selects exact dimension matches before falling back to `16x8`, and `src/tui/sprites.rs` rasterizes masks into `ScreenBuffer` with zero heap allocations.

Future games (`assets/shogi/`, `assets/go/`) follow the same layout and implement `Piece::sprite` / `Piece::sprite_masks` to reuse the generic renderer.

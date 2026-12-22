# Chess Sprite Assets

Canonical `32x32` normalized grayscale coverage masks sampled directly from Nerd Font v3 chess glyphs (`SymbolsNerdFontMono-Regular.ttf`, v3.4.0):

| Directory | Source Set | Codepoints | Style |
|---|---|---|---|
| `assets/chess/white/` | Font Awesome (`nf-fa-chess_*`) | `K: U+ED62`, `Q: U+ED65`, `R: U+ED66`, `B: U+ED60`, `N: U+ED63`, `P: U+ED64` | Outlined silhouettes |
| `assets/chess/black/` | Material Design (`nf-md-chess_*`) | `K: U+F0857`, `Q: U+F085A`, `R: U+F085B`, `B: U+F085C`, `N: U+F0858`, `P: U+F0859` | Solid silhouettes |

## Format

Each `.txt` file contains 32 lines of 32 ASCII coverage levels (`.` = `0`, `1`–`9` = `10%`–`90%`, `#` = `100%`). `src/chess/sprites.rs` embeds and validates every mask at compile time (`include_str!`), and `src/tui/sprites.rs` box-filters the masks into `2x2` Unicode quadrant sprites scaled dynamically to the live terminal square size with zero heap allocations.

## Regenerating

```bash
make assets
```

Future games (`assets/shogi/`, `assets/go/`) follow the same layout and implement `Piece::sprite` to reuse the generic renderer.

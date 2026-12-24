# termchess

Zero-dependency multi-game terminal board game suite featuring **Chess**, **Shogi**, and **Go** (`HvH`, `EvH`, and `EvE` modes), a centered Main Menu, and dedicated per-game scrollable Instructions pages. Built with Rust `std` only; the compiled binary runs standalone with no Docker or runtime dependencies.

## Build with Docker

Docker is used for building and verification so the host toolchain stays clean:

```bash
make build    # Compile release binary to target/release/termchess
make install  # Build and install to $BINDIR (default: $HOME/.local/bin; override PREFIX/BINDIR)
make check    # cargo fmt --check, clippy -D warnings, cargo test --release
make pty      # Real-PTY end-to-end test suite
make bench    # Perft, search, and TUI repaint benchmarks + RSS/CPU check
make shot     # Render terminal frames to screenshots/*.png
make audit    # Repository hygiene and layering checks
```

## Run

Once built, run the binary directly — Docker is not required:

```bash
./target/release/termchess                                      # Launch Main Menu
./target/release/termchess --game chess --mode hvh              # Direct Chess HvH
./target/release/termchess --game shogi --mode evh              # Direct Shogi EvH
./target/release/termchess --game go --board-size 13 --mode hvh # Direct Go 13x13 HvH
./target/release/termchess --instructions --game shogi          # Open Shogi Instructions
./target/release/termchess --menu --once --width 100 --height 32
./target/release/termchess --help
```

Common flags: `--game <chess|shogi|go>`, `--board-size <9|13|19>` (Go only), `--mode <hvh|evh|eve>`, `--side <white|black|sente|gote|first|second>`, `--menu`, `--instructions`, `--depth <1..64>`, `--time-ms <10..30000>`, `--tt-mb <1..64>`, `--eve-delay-ms <ms>`, `--fen <FEN|SFEN>`, `--nerd | --unicode | --ascii`, `--flip`, `--once`, `--width <1..=512>`, `--height <1..=256>`, `--bench`.

## Controls

| Key | Action |
|---|---|
| `h` `j` `k` `l` / Arrows | Move cursor (legal targets/drops only when active; scroll panel, menu, or instructions) |
| `H` `J` `K` `L` | Switch focus between board (`H`) and right panel (`L`, `J`, `K`) |
| `Space` / `Enter` | Select piece / place stone / confirm move or drop / expand panel section / confirm menu item |
| `u` / `Esc` | Unselect / cancel drop / collapse panel / return to board or menu / close modal |
| `d` | Shogi: open Hand drop picker (`1`–`7` or `j`/`k`+`Space`, then `hjkl`+`Space` on legal drop squares) |
| `x` | Go: pass turn (two consecutive passes trigger Tromp-Taylor `+6.5` komi scoring) |
| `1`–`4` / `q` `r` `b` `n` / `p` `k` | Choose promotion option (Chess or Shogi) or switch Instructions tabs (`1`–`3`) |
| `g` / `i` | Open Main Menu (with Resume Match mid-game) / Open per-game Instructions |
| `m` | Open mode switcher (`HvH`, `EvH`, `EvE`) |
| `p` / `n` / `[` / `]` | Pause or resume `EvE`, single-step, adjust cadence (`0`–`2000ms`) |
| `f` / `r` / `?` / `q` / `Ctrl-C` | Flip board / restart / dynamic help overlay / quit |

## Documentation

- Contributor & agent rules: [`AGENTS.md`](AGENTS.md)
- Architecture & contracts: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Algorithms & rationale: [`docs/ALGORITHMS.md`](docs/ALGORITHMS.md)

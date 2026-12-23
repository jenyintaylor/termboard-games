# termchess

Zero-dependency terminal board game starting with Chess (`HvH`, `EvH`, and `EvE` modes). Built with Rust `std` only; the compiled binary runs standalone with no Docker or runtime dependencies.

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
./target/release/termchess
./target/release/termchess --mode hvh
./target/release/termchess --mode evh --side black
./target/release/termchess --mode eve --eve-delay-ms 350
./target/release/termchess --help
```

Common flags: `--mode <hvh|evh|eve>`, `--side <white|black>`, `--depth <1..64>`, `--time-ms <10..30000>`, `--tt-mb <1..64>`, `--eve-delay-ms <ms>`, `--fen <FEN>`, `--nerd | --unicode | --ascii`, `--flip`, `--once`, `--width <1..=512>`, `--height <1..=256>`, `--bench`.

## Controls

| Key | Action |
|---|---|
| `h` `j` `k` `l` / Arrows | Move cursor (legal targets only when selected; scroll focused panel) |
| `H` `J` `K` `L` | Switch focus between board (`H`) and right panel (`L`, `J`, `K`) |
| `Space` | Select piece / confirm target / expand focused panel section |
| `u` / `Esc` | Unselect / collapse panel / return to board / close modal |
| `1`–`4` / `q` `r` `b` `n` | Choose promotion piece |
| `m` | Open mode switcher (`HvH`, `EvH`, `EvE`) |
| `p` / `n` / `[` / `]` | Pause or resume `EvE`, single-step, adjust cadence (`0`–`2000ms`) |
| `f` / `r` / `?` / `q` / `Ctrl-C` | Flip board / restart / help overlay / quit |

## Documentation

- Contributor & agent rules: [`AGENTS.md`](AGENTS.md)
- Architecture & contracts: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Algorithms & rationale: [`docs/ALGORITHMS.md`](docs/ALGORITHMS.md)

//! Fail-closed CLI flag parser, validator, and help text for multi-game `termchess`.

use crate::chess::{parse_uci, ChessGame};
use crate::core::{Game, GameMode, SearchLimits, Side};
use crate::engine::DEFAULT_TT_MIB;
use crate::factory::GameKind;
use crate::go::{parse_go_action, GoGame, GoSize};
use crate::shogi::{parse_usi, ShogiGame};
use crate::tui::{GlyphMode, StartConfig, StartScreen, MAX_SURFACE_COLS, MAX_SURFACE_ROWS};

/// Parsed and validated CLI startup options.
#[derive(Clone, Debug)]
pub struct CliOptions {
    /// Selected game (`Chess`, `Shogi`, or `Go`).
    pub game: GameKind,
    /// True when `--game` was explicitly provided on the command line.
    pub game_explicit: bool,
    /// Optional Go board dimension (`9`, `13`, or `19`).
    pub board_size: Option<u8>,
    /// Match player mode (`HvH`, `EvH`, `EvE`).
    pub mode: GameMode,
    /// True when `--mode` was explicitly provided on the command line.
    pub mode_explicit: bool,
    /// Engine search limits.
    pub limits: SearchLimits,
    /// Fixed transposition table size in MiB.
    pub tt_mib: usize,
    /// Optional custom Chess FEN or Shogi SFEN position string.
    pub fen: Option<String>,
    /// Optional validated opening/midgame move sequence replayed at match start.
    pub moves: Vec<String>,
    /// Glyph rendering mode.
    pub glyphs: GlyphMode,
    /// Flip board orientation.
    pub flipped: bool,
    /// Inter-move delay in ms for `EvE`.
    pub eve_delay_ms: u64,
    /// Render one snapshot to stdout and exit.
    pub once: bool,
    /// Launch explicitly into the Main Menu.
    pub menu: bool,
    /// Launch explicitly into the Instructions viewer.
    pub instructions: bool,
    /// Optional explicit viewport width.
    pub width: Option<u16>,
    /// Optional explicit viewport height.
    pub height: Option<u16>,
    /// Run performance benchmarks and exit.
    pub bench: bool,
    /// Show CLI usage help and exit.
    pub show_help: bool,
    /// Show version and exit.
    pub show_version: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            game: GameKind::Chess,
            game_explicit: false,
            board_size: None,
            mode: GameMode::EvH {
                human_side: Side::First,
            },
            mode_explicit: false,
            limits: SearchLimits::default(),
            tt_mib: DEFAULT_TT_MIB,
            fen: None,
            moves: Vec::new(),
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 350,
            once: false,
            menu: false,
            instructions: false,
            width: None,
            height: None,
            bench: false,
            show_help: false,
            show_version: false,
        }
    }
}

impl CliOptions {
    /// Resolves the initial `StartConfig` honoring bare-invocation Main Menu vs explicit direct launch.
    pub fn start_config(&self) -> StartConfig {
        let screen = if self.menu {
            StartScreen::MainMenu
        } else if self.instructions {
            StartScreen::Instructions {
                tab: self.game.index(),
            }
        } else if self.game_explicit
            || self.board_size.is_some()
            || self.mode_explicit
            || self.fen.is_some()
            || !self.moves.is_empty()
            || self.once
        {
            StartScreen::Match
        } else {
            StartScreen::MainMenu
        };
        StartConfig {
            screen,
            game_index: self.game.index(),
            board_size: self.board_size.unwrap_or(0),
        }
    }
}

/// Parses and validates CLI arguments fail-closed.
pub fn parse_args<I: IntoIterator<Item = String>>(iter: I) -> Result<CliOptions, String> {
    let mut opts = CliOptions::default();
    let mut mode_str: Option<String> = None;
    let mut side_str: Option<String> = None;
    let mut args = iter.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => opts.show_help = true,
            "-V" | "--version" => opts.show_version = true,
            "--nerd" => opts.glyphs = GlyphMode::Nerd,
            "--unicode" => opts.glyphs = GlyphMode::Unicode,
            "--ascii" => opts.glyphs = GlyphMode::Ascii,
            "--flip" => opts.flipped = true,
            "--once" => opts.once = true,
            "--menu" => opts.menu = true,
            "--instructions" => opts.instructions = true,
            "--bench" => opts.bench = true,
            "--game" => {
                let val = next_val(&mut args, "--game")?;
                opts.game = GameKind::from_cli(&val)
                    .ok_or_else(|| format!("invalid --game `{val}` (expected chess|shogi|go)"))?;
                opts.game_explicit = true;
            }
            "--board-size" => {
                let val = next_val(&mut args, "--board-size")?;
                let dim: u8 = val
                    .parse()
                    .map_err(|_| format!("invalid --board-size `{val}` (expected 9|13|19)"))?;
                if GoSize::from_dim(dim).is_none() {
                    return Err(format!("invalid --board-size `{val}` (expected 9|13|19)"));
                }
                opts.board_size = Some(dim);
            }
            "--mode" => {
                let val = next_val(&mut args, "--mode")?;
                mode_str = Some(val.to_ascii_lowercase());
                opts.mode_explicit = true;
            }
            "--side" => {
                let val = next_val(&mut args, "--side")?.to_ascii_lowercase();
                side_str = Some(val);
            }
            "--depth" => {
                let val = next_val(&mut args, "--depth")?;
                let d: u8 = val
                    .parse()
                    .map_err(|_| format!("invalid --depth `{val}`"))?;
                opts.limits.max_depth = d;
            }
            "--time-ms" => {
                let val = next_val(&mut args, "--time-ms")?;
                let ms: u64 = val
                    .parse()
                    .map_err(|_| format!("invalid --time-ms `{val}`"))?;
                opts.limits.max_time_ms = ms;
            }
            "--tt-mb" => {
                let val = next_val(&mut args, "--tt-mb")?;
                let mb: usize = val
                    .parse()
                    .map_err(|_| format!("invalid --tt-mb `{val}`"))?;
                opts.tt_mib = mb;
            }
            "--eve-delay-ms" => {
                let val = next_val(&mut args, "--eve-delay-ms")?;
                let ms: u64 = val
                    .parse()
                    .map_err(|_| format!("invalid --eve-delay-ms `{val}`"))?;
                opts.eve_delay_ms = ms;
            }
            "--fen" | "--sfen" => {
                opts.fen = Some(next_val(&mut args, &arg)?);
            }
            "--moves" => {
                let raw = next_val(&mut args, "--moves")?;
                let parsed: Vec<String> = raw
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                if parsed.is_empty() {
                    return Err("invalid --moves: expected at least one move token".to_string());
                }
                opts.moves = parsed;
            }
            "--width" => {
                let val = next_val(&mut args, "--width")?;
                let w: u16 = val
                    .parse()
                    .map_err(|_| format!("invalid --width `{val}`"))?;
                if w == 0 || w > MAX_SURFACE_COLS {
                    return Err(format!(
                        "invalid --width `{val}` (expected 1..={MAX_SURFACE_COLS})"
                    ));
                }
                opts.width = Some(w);
            }
            "--height" => {
                let val = next_val(&mut args, "--height")?;
                let h: u16 = val
                    .parse()
                    .map_err(|_| format!("invalid --height `{val}`"))?;
                if h == 0 || h > MAX_SURFACE_ROWS {
                    return Err(format!(
                        "invalid --height `{val}` (expected 1..={MAX_SURFACE_ROWS})"
                    ));
                }
                opts.height = Some(h);
            }
            unknown => return Err(format!("unknown argument `{unknown}`")),
        }
    }

    if opts.menu && opts.instructions {
        return Err("cannot combine --menu and --instructions".to_string());
    }
    if opts.board_size.is_some() && opts.game != GameKind::Go {
        return Err("--board-size is only supported with --game go".to_string());
    }

    let human_side = parse_side(side_str.as_deref(), opts.game)?;
    opts.limits = opts.limits.clamped();
    opts.mode = match mode_str.as_deref() {
        None | Some("evh") => GameMode::EvH { human_side },
        Some("hvh") => GameMode::HvH,
        Some("eve") => GameMode::EvE,
        Some(other) => {
            return Err(format!("invalid --mode `{other}` (expected hvh|evh|eve)"));
        }
    };

    if let Some(ref pos) = opts.fen {
        validate_position(opts.game, pos)?;
    }
    if !opts.moves.is_empty() {
        validate_moves(opts.game, opts.board_size, opts.fen.as_deref(), &opts.moves)?;
    }

    Ok(opts)
}

fn parse_side(raw: Option<&str>, game: GameKind) -> Result<Side, String> {
    let Some(val) = raw else {
        return Ok(Side::First);
    };
    match (game, val) {
        (_, "first" | "1" | "sente") => Ok(Side::First),
        (_, "second" | "2" | "gote") => Ok(Side::Second),
        (GameKind::Go, "black" | "b") => Ok(Side::First),
        (GameKind::Go, "white" | "w") => Ok(Side::Second),
        (_, "white" | "w") => Ok(Side::First),
        (_, "black" | "b") => Ok(Side::Second),
        _ => Err(format!(
            "invalid --side `{val}` (expected white|black|sente|gote|first|second)"
        )),
    }
}

fn validate_position(game: GameKind, pos: &str) -> Result<(), String> {
    match game {
        GameKind::Chess => ChessGame::from_fen(pos)
            .map(|_| ())
            .map_err(|err| format!("invalid --fen ({err}): {pos}")),
        GameKind::Shogi => ShogiGame::from_sfen(pos)
            .map(|_| ())
            .map_err(|err| format!("invalid --fen/--sfen ({err}): {pos}")),
        GameKind::Go => Err("--fen is not supported for --game go".to_string()),
    }
}

fn validate_moves(
    game: GameKind,
    board_size: Option<u8>,
    fen: Option<&str>,
    moves: &[String],
) -> Result<(), String> {
    match game {
        GameKind::Chess => {
            let mut g = match fen {
                Some(f) => ChessGame::from_fen(f).map_err(|e| format!("invalid --fen: {e}"))?,
                None => ChessGame::new(),
            };
            for mv in moves {
                let act =
                    parse_uci(mv).ok_or_else(|| format!("invalid --moves UCI token `{mv}`"))?;
                g.apply_action(act)
                    .map_err(|e| format!("illegal --moves `{mv}` ({e})"))?;
            }
        }
        GameKind::Shogi => {
            let mut g = match fen {
                Some(s) => ShogiGame::from_sfen(s).map_err(|e| format!("invalid --sfen: {e}"))?,
                None => ShogiGame::new(),
            };
            for mv in moves {
                let act = parse_usi(mv, g.board_ref())
                    .ok_or_else(|| format!("invalid --moves USI token `{mv}`"))?;
                g.apply_action(act)
                    .map_err(|e| format!("illegal --moves `{mv}` ({e})"))?;
            }
        }
        GameKind::Go => {
            let size = board_size.and_then(GoSize::from_dim).unwrap_or_default();
            let mut g = GoGame::with_size(size);
            for mv in moves {
                let act = parse_go_action(mv, size)
                    .ok_or_else(|| format!("invalid --moves Go token `{mv}`"))?;
                g.apply_action(act)
                    .map_err(|e| format!("illegal --moves `{mv}` ({e})"))?;
            }
        }
    }
    Ok(())
}

fn next_val<I: Iterator<Item = String>>(args: &mut I, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("missing value for `{flag}`"))
}

/// Prints the synchronized multi-game CLI usage and keyboard controls reference.
pub fn print_help() {
    println!(
        "termchess {} - Zero-dependency multi-game terminal Chess, Shogi, and Go

USAGE:
  termchess [OPTIONS]    (bare invocation opens the Main Menu)

OPTIONS:
  --game <chess|shogi|go>
                         Launch directly into Chess, Shogi, or Go
  --board-size <9|13|19> Go board size (only with --game go; default: 9)
  --mode <hvh|evh|eve>   Match mode (default: evh)
  --side <white|black|sente|gote|first|second>
                         Human side in EvH mode (default: first side)
  --menu                 Open the Main Menu explicitly (works with --once)
  --instructions         Open the per-game Instructions page (uses --game tab)
  --depth <1..64>        Engine max search depth (default: 8)
  --time-ms <10..30000>  Engine max search time in ms (default: 450)
  --tt-mb <1..64>        Fixed transposition table size in MiB (default: {})
  --eve-delay-ms <ms>    Delay between EvE engine moves in ms (default: 350)
  --fen <FEN|SFEN>       Start from a validated Chess FEN or Shogi SFEN
  --moves <m1,m2,...>    Replay validated UCI/USI/Go moves at match start
  --nerd | --unicode | --ascii
                         Piece glyphs: Nerd Font (default), Unicode, or ASCII
  --flip                 Flip board orientation
  --once                 Render one ANSI snapshot to stdout and exit
  --width <1..={}>     Override viewport width (useful with --once)
  --height <1..={}>    Override viewport height (useful with --once)
  --bench                Run Perft, Search, and TUI diff benchmarks
  -h, --help             Print this help message
  -V, --version          Print version

CONTROLS:
  h j k l / Arrows       Move cursor / legal targets / scroll panel or menu
  H J K L                Focus board <-> right panel sections
  Space / Enter          Select / confirm move or stone / expand section
  u / Esc                Unselect / cancel drop / collapse / back / close
  d / x                  Shogi: drop piece from hand  |  Go: pass turn
  g / i                  Main Menu / Per-game Instructions (1-3 switch tab)
  m                      Open mode switcher (HvH / EvH / EvE)
  p / n / [ / ]          EvE pause-resume / single-step / slower / faster
  f / r / ? / q / C-c    Flip board / restart / help / quit",
        env!("CARGO_PKG_VERSION"),
        DEFAULT_TT_MIB,
        MAX_SURFACE_COLS,
        MAX_SURFACE_ROWS
    );
}

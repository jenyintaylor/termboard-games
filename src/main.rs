//! CLI entry point, `ChessSessionFactory`, single-frame `--once` dump, and `--bench` suite.

use std::env;
use std::io::{self, Write};
use std::process;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use termchess::chess::{parse_fen, perft, ChessGame, START_FEN};
use termchess::core::{GameMode, HumanPlayer, MatchSession, Player, SearchLimits, Side};
use termchess::engine::{ChessAgent, SearchEngine, DEFAULT_TT_MIB};
use termchess::tui::{
    terminal_size, GlyphMode, SessionFactory, TuiApp, TuiConfig, MAX_SURFACE_COLS, MAX_SURFACE_ROWS,
};

struct CliOptions {
    mode: GameMode,
    limits: SearchLimits,
    tt_mib: usize,
    fen: Option<String>,
    glyphs: GlyphMode,
    flipped: bool,
    eve_delay_ms: u64,
    once: bool,
    width: Option<u16>,
    height: Option<u16>,
    bench: bool,
    show_help: bool,
    show_version: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            mode: GameMode::EvH {
                human_side: Side::First,
            },
            limits: SearchLimits::default(),
            tt_mib: DEFAULT_TT_MIB,
            fen: None,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 350,
            once: false,
            width: None,
            height: None,
            bench: false,
            show_help: false,
            show_version: false,
        }
    }
}

struct ChessSessionFactory {
    fen: Option<String>,
    limits: SearchLimits,
    tt_mib: usize,
}

impl SessionFactory for ChessSessionFactory {
    fn create_session(&self, mode: GameMode) -> MatchSession {
        let game = match &self.fen {
            Some(f) => ChessGame::from_fen(f).expect("validated FEN"),
            None => ChessGame::new(),
        };
        let (first, second): (Box<dyn Player>, Box<dyn Player>) = match mode {
            GameMode::HvH => (
                Box::new(HumanPlayer::new("Human (White)", Side::First)),
                Box::new(HumanPlayer::new("Human (Black)", Side::Second)),
            ),
            GameMode::EvH {
                human_side: Side::First,
            } => (
                Box::new(HumanPlayer::new("You", Side::First)),
                Box::new(ChessAgent::new(
                    "Engine",
                    Side::Second,
                    self.limits,
                    self.tt_mib,
                )),
            ),
            GameMode::EvH {
                human_side: Side::Second,
            } => (
                Box::new(ChessAgent::new(
                    "Engine",
                    Side::First,
                    self.limits,
                    self.tt_mib,
                )),
                Box::new(HumanPlayer::new("You", Side::Second)),
            ),
            GameMode::EvE => (
                Box::new(ChessAgent::new(
                    "Engine-W",
                    Side::First,
                    self.limits,
                    self.tt_mib,
                )),
                Box::new(ChessAgent::new(
                    "Engine-B",
                    Side::Second,
                    self.limits,
                    self.tt_mib,
                )),
            ),
        };
        MatchSession::new(Box::new(game), first, second, mode)
    }
}

fn main() {
    let opts = match parse_args(env::args().skip(1)) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("termchess: {msg}");
            eprintln!("Run `termchess --help` for usage.");
            process::exit(2);
        }
    };

    if opts.show_help {
        print_help();
        return;
    }
    if opts.show_version {
        println!("termchess {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if opts.bench {
        run_benchmarks(opts.tt_mib);
        return;
    }

    if let Some(ref fen) = opts.fen {
        if let Err(err) = ChessGame::from_fen(fen) {
            eprintln!("termchess: invalid --fen ({err}): {fen}");
            process::exit(2);
        }
    }

    let factory = ChessSessionFactory {
        fen: opts.fen,
        limits: opts.limits,
        tt_mib: opts.tt_mib,
    };
    let config = TuiConfig {
        mode: opts.mode,
        glyphs: opts.glyphs,
        flipped: opts.flipped,
        eve_delay_ms: opts.eve_delay_ms,
    };

    let (det_w, det_h) = terminal_size();
    let w = opts.width.unwrap_or(det_w);
    let h = opts.height.unwrap_or(det_h);

    let mut app = TuiApp::new(factory, config, w, h);

    if opts.once {
        let snap = app.render_snapshot(w, h);
        let mut out = io::stdout().lock();
        if let Err(err) = out.write_all(snap).and_then(|_| out.flush()) {
            eprintln!("termchess: write error: {err}");
            process::exit(1);
        }
        return;
    }

    if let Err(err) = app.run_interactive() {
        eprintln!("termchess: {err}");
        process::exit(1);
    }
}

fn parse_args<I: IntoIterator<Item = String>>(iter: I) -> Result<CliOptions, String> {
    let mut opts = CliOptions::default();
    let mut mode_str: Option<String> = None;
    let mut human_side = Side::First;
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
            "--bench" => opts.bench = true,
            "--mode" => {
                let val = next_val(&mut args, "--mode")?;
                mode_str = Some(val.to_ascii_lowercase());
            }
            "--side" => {
                let val = next_val(&mut args, "--side")?.to_ascii_lowercase();
                human_side = match val.as_str() {
                    "white" | "w" | "first" => Side::First,
                    "black" | "b" | "second" => Side::Second,
                    _ => return Err(format!("invalid --side `{val}` (expected white|black)")),
                };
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
            "--fen" => {
                opts.fen = Some(next_val(&mut args, "--fen")?);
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

    opts.limits = opts.limits.clamped();
    opts.mode = match mode_str.as_deref() {
        None | Some("evh") => GameMode::EvH { human_side },
        Some("hvh") => GameMode::HvH,
        Some("eve") => GameMode::EvE,
        Some(other) => {
            return Err(format!("invalid --mode `{other}` (expected hvh|evh|eve)"));
        }
    };

    Ok(opts)
}

fn next_val<I: Iterator<Item = String>>(args: &mut I, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("missing value for `{flag}`"))
}

fn run_benchmarks(tt_mib: usize) {
    let mut board = parse_fen(START_FEN).expect("valid start FEN");
    let t0 = Instant::now();
    let perft_nodes = perft(&mut board, 5);
    let perft_dt = t0.elapsed();
    let perft_nps = (perft_nodes as f64) / perft_dt.as_secs_f64().max(1e-9);

    let mut engine = SearchEngine::new(tt_mib);
    let cancel = AtomicBool::new(false);
    let limits = SearchLimits {
        max_depth: 7,
        max_time_ms: 2_000,
        max_nodes: 0,
    };
    let kiwipete =
        parse_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1")
            .expect("valid kiwipete");
    let t1 = Instant::now();
    let decision = engine
        .search(&kiwipete, &[], limits, &cancel)
        .expect("search decision");
    let search_dt = t1.elapsed();
    let search_nps = (decision.stats.nodes as f64) / search_dt.as_secs_f64().max(1e-9);

    let factory = ChessSessionFactory {
        fen: None,
        limits: SearchLimits::default(),
        tt_mib: 1,
    };
    let mut app = TuiApp::new(
        factory,
        TuiConfig {
            mode: GameMode::HvH,
            glyphs: GlyphMode::Nerd,
            flipped: false,
            eve_delay_ms: 0,
        },
        100,
        32,
    );
    let _ = app.render_diff_frame(100, 32);
    let frames = 2_000u64;
    let t2 = Instant::now();
    let mut total_bytes = 0usize;
    for _ in 0..frames {
        total_bytes += app.render_diff_frame(100, 32).len();
    }
    let render_dt = t2.elapsed();
    let us_per_frame = (render_dt.as_secs_f64() * 1_000_000.0) / (frames as f64);

    println!("=== termchess release benchmark ===");
    println!(
        "perft(start, d5): nodes={} elapsed_ms={:.2} nps={:.0}",
        perft_nodes,
        perft_dt.as_secs_f64() * 1000.0,
        perft_nps
    );
    println!(
        "search(kiwipete, d{}): nodes={} tt_hits={} tt_bytes={} elapsed_ms={:.2} nps={:.0}",
        decision.stats.depth,
        decision.stats.nodes,
        decision.stats.tt_hits,
        engine.tt_byte_size(),
        search_dt.as_secs_f64() * 1000.0,
        search_nps
    );
    println!(
        "tui_diff(100x32, {} steady frames): avg_us={:.2} emitted_bytes={}",
        frames, us_per_frame, total_bytes
    );
}

fn print_help() {
    println!(
        "termchess {} - Zero-dependency object-oriented terminal Chess

USAGE:
  termchess [OPTIONS]

OPTIONS:
  --mode <hvh|evh|eve>   Match mode (default: evh)
  --side <white|black>   Human side in EvH mode (default: white)
  --depth <1..64>        Engine max search depth (default: 8)
  --time-ms <10..30000>  Engine max search time in ms (default: 450)
  --tt-mb <1..64>        Fixed transposition table size in MiB (default: {})
  --eve-delay-ms <ms>    Delay between EvE engine moves in ms (default: 350)
  --fen <FEN>            Start from a custom validated FEN position
  --nerd | --unicode | --ascii
                         Piece sprites: Nerd Font (default), Unicode, or ASCII
  --flip                 Flip board orientation
  --once                 Render one ANSI snapshot to stdout and exit
  --width <1..={}>     Override viewport width (useful with --once)
  --height <1..={}>    Override viewport height (useful with --once)
  --bench                Run Perft, Search, and TUI diff benchmarks
  -h, --help             Print this help message
  -V, --version          Print version

CONTROLS:
  h j k l / Arrows       Move cursor / legal targets / scroll panel
  H J K L                Focus board <-> right panel sections
  Space                  Select / confirm move / expand section
  u / Esc                Unselect / collapse / back / close dialog
  m                      Open mode switcher (HvH / EvH / EvE)
  p / n / [ / ]          EvE pause-resume / single-step / slower / faster
  f / r / ? / q / C-c    Flip board / restart / help / quit",
        env!("CARGO_PKG_VERSION"),
        DEFAULT_TT_MIB,
        MAX_SURFACE_COLS,
        MAX_SURFACE_ROWS
    );
}

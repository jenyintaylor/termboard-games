//! CLI entry point, multi-game dispatch, single-frame `--once` dump, and `--bench` suite.

use std::env;
use std::io::{self, Write};
use std::process;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use termchess::chess::{parse_fen, perft, START_FEN};
use termchess::cli::{parse_args, print_help};
use termchess::core::{GameMode, SearchLimits};
use termchess::engine::SearchEngine;
use termchess::factory::{GameKind, MultiGameFactory};
use termchess::go::GoSize;
use termchess::tui::{terminal_size, GlyphMode, TuiApp, TuiConfig};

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

    let mut factory = MultiGameFactory::new(opts.limits, opts.tt_mib);
    factory.default_game = opts.game;
    if let Some(dim) = opts.board_size {
        factory.default_go_size = GoSize::from_dim(dim).unwrap_or_default();
    }
    match opts.game {
        GameKind::Chess => factory.chess_fen = opts.fen.clone(),
        GameKind::Shogi => factory.shogi_sfen = opts.fen.clone(),
        GameKind::Go => {}
    }
    factory.initial_moves = opts.moves.clone();

    let config = TuiConfig {
        mode: opts.mode,
        glyphs: opts.glyphs,
        flipped: opts.flipped,
        eve_delay_ms: opts.eve_delay_ms,
    };
    let start = opts.start_config();
    let (det_w, det_h) = terminal_size();
    let w = opts.width.unwrap_or(det_w);
    let h = opts.height.unwrap_or(det_h);

    let mut app = TuiApp::new_with_start(factory, config, start, w, h);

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

    let factory = MultiGameFactory::new(SearchLimits::default(), 1);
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

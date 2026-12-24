# Harness2 Library — rust-tui

Reusable harnesses and distilled lessons adopted across prior tasks in this domain.
Browse `harnesses/<entry>/EXPERIENCE.md` and copy useful components into `context/harness/`.

## 20261223021859_implement-all-6-requested-improv
- **components:** AGENTS.md (3546c); 4 skill(s): rust-tui-input-navigation, rust-tui-layout-rendering, rust-tui-verification, rust-tui-zero-alloc-architecture; 1 script(s); 1 hook(s)
- **cue:** Working on a zero-dependency Rust TUI task in a sealed OpenShell sandbox where `ctx_*` tools are routed through `call_mcp_tool`, especially with repo hygiene rules (line-count caps, doc-only comments, layer decoupling) and PTY-dependent tests or screenshot scripts.
- **lesson:** Put an explicit MCP bootstrap at the top of `AGENTS.md` naming `ServerName: "sandbox-ctx"`, `ToolName: "ctx_<name>"`, `slot_id`, and `"command"` for `ctx_shell` (instructing turn-1 direct calls with no server-name probing). Pair it with (1) a reusable hygiene script that checks both tracked and untracked non-ignored files (`git ls-files --cached --others --exclude-standard`) for line limits and non-doc comments, re-run *after* final `cargo fmt` and refactor edits (since formatting can push a file over the cap); (2) declarative `before_bash`/`after_edit`/`before_finish` hooks covering `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release`, and repo hygiene; and (3) a `pty.openpty()` capability probe before PTY scripts so sealed sandboxes without PTY devices trigger non-PTY render verification and honest disclosure of the exact OS error instead of mocked/skipped tests. Keep layout math, case-sensitive input/focus routing, zero-alloc decoupling, and TUI verification guidance in compact on-demand skills to keep always-on context lean.

## 20261223222752_wire-chess--shogi--src-shogi--an
- **components:** AGENTS.md (4407c); 4 skill(s): rust-tui-input-navigation, rust-tui-layout-rendering, rust-tui-verification, rust-tui-zero-alloc-architecture; 1 script(s); 1 hook(s)
- **cue:** Extending a multi-screen or multi-game Rust TUI under strict layering, zero-allocation, line-count hygiene, and sealed-sandbox (potentially PTY-less) verification constraints.
- **lesson:** Combine modular architecture rules with automated fast-first hygiene and PTY-aware verification gates: (1) keep `src/core/` and `src/tui/` strictly domain-agnostic in both imports and module names (e.g., naming renderers by topology/role such as `intersection_board.rs`, `screen_state.rs`, `menu_render.rs`) and isolate concrete game wiring and CLI parsing in thin composition-root modules (`cli.rs`/`factory.rs`/`main.rs`); (2) separate state transitions from rendering and share card/pill/wrap helpers to target `<= 400` lines per new file (enforced with `--warn-within 15` tracked+untracked hygiene checks so `cargo fmt` never triggers cap churn); and (3) use `python3 -B` + in-memory `compile(...)` hooks (never `py_compile`) to avoid `__pycache__`, probe `pty.openpty()` upfront, and when PTYs are unavailable execute the repository's real verification scripts via a non-PTY path (e.g., `--once-only` render + zero-tofu glyph/continuity audits and fail-closed CLI checks) rather than ad-hoc inline snippets while reporting PTY-backed paths as unverified with the exact OS error.

## 20261223235933_director-audit-polish-pass-after
- **components:** AGENTS.md (446c)
- **cue:** (none)
- **lesson:** (none)

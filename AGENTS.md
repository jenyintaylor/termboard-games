# termchess — Standing Project Rules

Read this before touching anything. These rules are law, not suggestions. Live source and measured output always take precedence over stale docs or prior summaries.

---

## Documentation & Scoped Rules

Follow every doc and directory-level `AGENTS.md` relevant to the paths you touch (all paths relative to repo root):

| Path | Scope & Purpose |
|---|---|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Subsystem boundaries, dependency graph, coordinates, controls, layout/shading invariants, memory contract |
| [`docs/ALGORITHMS.md`](docs/ALGORITHMS.md) | Chess movegen/rules rationale, Perft ground truth, engine search/eval design, diff-renderer mechanics |
| [`src/core/AGENTS.md`](src/core/AGENTS.md) | Polymorphic `Piece`/`Board`/`Game`/`Player` contracts, zero upward deps, fixed-capacity stack types, Shogi/Go readiness |
| [`src/chess/AGENTS.md`](src/chess/AGENTS.md) | FIDE rules invariants, `make`/`unmake` + Zobrist parity, fail-closed parsing, Perft & sprite embedding rules |
| [`src/go/AGENTS.md`](src/go/AGENTS.md) | Go 9x9/13x13/19x19 rules, positional superko, Tromp-Taylor scoring, SGF export, zero-alloc bounded `GoAgent` |
| [`src/shogi/AGENTS.md`](src/shogi/AGENTS.md) | Shogi 9x9 rules, promotions, drops/Nifu/Uchifuzume, Sennichite, SFEN, zero-tofu visuals, zero-alloc bounded `ShogiAgent` |
| [`src/engine/AGENTS.md`](src/engine/AGENTS.md) | Bounded TT, zero-alloc search, cooperative cancellation, tactical correctness parity |
| [`src/tui/AGENTS.md`](src/tui/AGENTS.md) | `core`-only layering, zero steady-state allocs, grid/shading/viewport contracts, controls, RAII teardown, PTY/PNG checks |
| [`assets/AGENTS.md`](assets/AGENTS.md) | Silhouette mask format, compile-time validation, shared-silhouette palette rule, future game asset layout |
| [`tests/AGENTS.md`](tests/AGENTS.md) | Docker-only verification, real-boundary testing, `zero_alloc_hotpath`, `hygiene_check.py` gates |

Additional repo landmarks:
- [`Makefile`](Makefile) & [`Dockerfile`](Dockerfile) — containerized build, check, PTY, benchmark, screenshot, and audit entrypoints (compiled binary runs standalone without Docker).
- [`.agents/h2o/library/`](.agents/h2o/library/) — project-scoped `h2o` evolved harness library; never silently promote entries to shared global libraries.

---

## 1. Environment, Docker & Workspace Hygiene

- **Docker-first execution:** All package installs, compilation, tests, benchmarks, and stateful runs happen inside Docker (`Dockerfile`, `compose.yml`, or containerized `Makefile` targets). Never install packages or run dev/test workloads raw on the host. Standard read-only host inspection tools (`ls`, `find`, `git`, `wc`, `grep`) are permitted.
- **Zero host config mutation:** Never modify host user configuration files (editor, shell, terminal, or tool configs) during development or testing.
- **Keep host ownership clean:** Run containers with matching non-root UID/GID when writing to bind-mounted workspace paths so generated files remain cleanly owned.
- **Local-only artifacts & images:** Never `git push`, publish packages, or push container images to external registries unless explicitly ordered.
- **Keep runtime and build outputs out of Git:** Maintain `.gitignore` early for build artifacts, binaries, logs, caches, screenshots, and runtime state. If host-mounted runtime state exists outside Git (e.g., `.runtime/`), keep transient scratch strictly in container-local `/tmp` or `/dev/shm` — never create host `.runtime/tmp/`.
- **Portable paths only:** Never hardcode machine-specific, user-specific, or home-directory paths inside repository code or documentation.

---

## 2. Architecture & Design Philosophy

- **Smallest complete product, minimal dependencies:** Prefer standard-library / zero-dependency implementations that build cleanly and transfer across machines with minimal friction. Add external dependencies only when clearly justified.
- **One canonical path per concern:** Fix defects at the root in the owning layer. Never stack legacy fallbacks, compatibility shims, duplicate helpers, parallel implementations, or unrequested extras (no unrequested CI workflows, wrapper launchers, or speculative abstractions). When replacing a subsystem, remove the obsolete code, configs, docs, and tests in the same change.
- **Follow ecosystem conventions:** Respect native language, build, and platform layouts (clean `Makefile` targets including `install`/`uninstall` where applicable, idiomatic module boundaries).
- **Terminal ergonomics (CLI/TUI):** Keyboard-first by default; no unsolicited mouse hijacking; respect the user's terminal palette, cursor, and resize events cleanly; degrade gracefully on small viewports.
- **Fail closed & degrade honestly:** Reject malformed inputs and invariant breaches with explicit errors instead of silently coercing, clipping, or faking success. Optional capabilities degrade visibly with clear status rather than hiding failure.

---

## 3. Strict Memory Management & Efficiency

- **Design for low footprint from the start:** Treat memory, allocation rate, CPU, latency, and binary/image size as first-class design constraints — not post-hoc cleanup.
- **Pool and reuse hot-path allocations:** Reuse persistent buffers, render surfaces, scratch arenas, and row/cell diffing rather than allocating per frame, per tick, or per move/search node. Write only changed regions to output.
- **Explicit bounds everywhere:** Cap memory, caches, transposition/history tables, queues, thread/worker pools, and retry/iteration loops explicitly. Zero unbounded growth, leaks, or runaway allocations.
- **Non-blocking interactive paths:** Keep expensive I/O, search, or subprocess work off the render/input hot path with explicit budgets and cancellation so the UI never stalls.
- **Deterministic teardown:** Release memory, file descriptors, terminal raw-mode state, child processes, and device allocations cleanly on normal exit, signals, and error paths.
- **Container resource ceilings:** Enforce explicit CPU, RAM, and swap limits in container definitions and keep disk usage lean.
- **Benchmark-backed optimization with parity:** Speedups must come from better algorithms, data structures, cache-friendly layouts, and eliminating redundant work — never by weakening correctness, rules, or numerical/logical invariants. Back every performance claim with measured latency, allocations/op, RSS, and CPU% alongside correctness parity.

---

## 4. Code Craftsmanship

- **File-size ceiling (`<= 475` lines):** Never condense an active project into one file. Split modules along real domain boundaries and keep every hand-written source, script, config, and container file at or below 475 lines (excluding generated lockfiles or vendored third-party data).
- **Zero inline code comments:** Express *what* code does through clear naming, strong types, and clean structure. Public API docstrings and syntax required by tooling (`#!` shebangs, preprocessor directives, compiler/linter attributes) are permitted. Record *why* non-obvious algorithms, math, and tradeoffs exist in project docs rather than scattering comments through source files.
- **Generalizable by construction, zero hardcoding:** Never patch around missing logic with magic allowlists, single-case hacks, or authored cheat-governors. Keep one source of truth per schema, protocol, and state transition.
- **Pure language per file:** Keep scripts and modules pure to their language (`set -euo pipefail` for Bash) with clean, explicit boundaries across interfaces.

---

## 5. Planning, Proof-First Rigor & Proportional Meta-Cost

- **Align before coding, zero premature bloat:** Lock concept, architecture, data contracts, and runtime boundaries before writing production code. Keep starter files minimal until decisions are settled.
- **Proof-first when the domain demands it:** For non-trivial algorithms, search/AI, concurrency, math, or state machines, decompose into orthogonal governing axes, state explicit preconditions and failure boundaries, falsify naive/broken designs first, and report continuous operating limits (latency, memory, depth, error bounds) rather than bare pass/fail.
- **Proportional rigor:** Rigor costing more than the result is worth is an execution failure. Match documentation and proof ceremony to actual project complexity without dropping core contracts, bounds, or real-boundary tests.
- **Adversarial review before calling it done:** Audit code against every stated claim and edge case (via independent review passes or low-reasoning scout/critic passes where helpful) to eliminate hidden defects and doc drift.

---

## 6. Verification & Evidence Honesty

- **No artifact, no claim:** Verification is the work. Run the check and cite exact commands and observed output. Separate observed facts from inferences; list everything not actually executed under `Unverified:`.
- **Real-boundary testing, worst-case first:** Unit tests alone never prove a system. Test through real boundaries: real PTY tests for terminal/TUI behavior (keystrokes, raw mode, resize, clean terminal restore), visual frame inspection where UI matters, and live benchmarks for latency/allocations/RSS. Always cover adversarial inputs, small terminals, mid-operation aborts, and invalid states.
- **No fake or weakened checks:** Never mock away the subject under test, assert on source text instead of behavior, loosen failing tolerances, or leave skipped/flaky tests behind. A test must fail when the guarded behavior breaks.

---

## 7. Git & Commit Law

**Progress is not made until it is recorded in Git.** Commit each coherent, verified increment as you go rather than accumulating multi-concern blob commits.

### Commit Format (`commit-law` v3.2)

```text
[nature]component: short imperative summary

[<Model> - <Thinking> (<effort>)] <harness> · thread:<id> · risk:<area>

Before: <previous behavior, bug, or state>
After:  <new behavior, design, or state>

Invariant:  <contract or bound that must remain true if edited later>
Verified:   <exact command/check + observed output, or "static only" / "by reading only">
Unverified: <what was not run or not proved>
```

- `nature`: `feat`, `fix`, `exp`, `refactor`, `perf`, `test`, `docs`, `chore`, `build`, `ci`, `style` (append `!` for breaking or safety-critical changes).
- `component`: short plain subsystem name (no awkward hyphenated slugs).
- Attribution line: read live from the active session metadata — never copy `<Model>` or `<Thinking>` from `git log`.
- `thread:` is optional; `risk:` indicates blast radius (`ui`, `core`, `engine`, `infra`, `docs`, etc.).

### Hard Git Rules

1. **One concern per commit.** Split unrelated changes cleanly; never create an intermediate commit that fails to build.
2. **Inspect before staging.** Run `git status` and review the full diff before staging; stage explicit paths only (never `git add -A`) and verify `git diff --cached --name-only`.
3. **Never commit secrets, build outputs, or stray scratch artifacts.**
4. **Never rewrite history.** No `--amend`, `rebase`, `reset`, or `--force`. Fix mistakes forward in the next commit.
5. **Never commit known-red code.** Disclose any unrun check explicitly under `Unverified:`.
6. **Commit authority is not push authority.** Report commit hashes; never push unless explicitly instructed.

---

## 8. Communication & Execution Discipline

- **Understand deeply before acting:** Inspect live source, configs, and conventions thoroughly before editing or asking questions.
- **Concise, high-signal output:** Bullets over prose walls. Skip filler, hedging, prompt restatements, and play-by-play tool narration. State the answer/action, necessary cause, and evidence, then stop.
- **Ask only blocking questions:** Own execution end-to-end; avoid unnecessary back-and-forth or unsolicited scope changes.
- **Use the best available tools proactively:** Prefer workspace-configured context/build/transfer tools without needing reminders.

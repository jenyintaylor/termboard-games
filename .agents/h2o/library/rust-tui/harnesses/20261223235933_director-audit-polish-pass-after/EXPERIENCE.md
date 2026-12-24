# Experience — 20261223235933_director-audit-polish-pass-after

**Domain:** rust-tui
**Task:** Director audit polish pass after real-boundary Docker PTY & screenshot verification of the multi-game UI.

Observed defects to fix cleanly at the root:
1. Real-PTY suite (`tests/pty_e2e.py`): fails with `NameError: name 're' is not defined` inside `test_eve_autonomous_pause_step_and_cancel`, blocking execution of the remaining PTY E2E tests. Audit `tests/pty_e2e.py` and `tests/pty_harness.py` so e
**Components:** AGENTS.md (446c)

## Edits Relative to Base
(none recorded)

## Lesson
- **cue:** (none)
- **lesson:** (none)
- **evidence:** Single isolated OpenShell experiment
- **confidence:** medium

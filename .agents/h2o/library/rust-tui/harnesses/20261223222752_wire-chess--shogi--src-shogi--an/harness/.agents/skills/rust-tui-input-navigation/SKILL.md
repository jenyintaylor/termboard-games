---
name: rust-tui-input-navigation
description: Raw terminal key decoding (H/J/K/L vs h/j/k/l, CSI/SS3 arrows, Esc), multi-screen and modal/focus routing precedence, Menu/Instructions return targets, polymorphic action workflows (selection, direct placement, reserve drops, pass), screen-space legal-target navigation, and clamped scrolling.
---

# Rust TUI Input & Navigation

Apply these invariants whenever changing raw key decoding, multi-screen transitions, focus movement, cursor/target selection, drop/pass workflows, or scrollable views.

## 1. Raw Terminal Key Decoding
- Decode uppercase ASCII `b'H'`, `b'J'`, `b'K'`, `b'L'` into dedicated focus events **distinct** from lowercase `b'h'`, `b'j'`, `b'k'`, `b'l'` before any generic character fallback or case folding.
- Parse ANSI arrow/function prefixes (`ESC [` / `0x1B 0x5B` CSI and `ESC O` / `0x1B 0x4F` SS3) before treating a lone `0x1B` as `Esc`, so arrow keys never trigger cancel/close.
- Keep key bindings context-scoped and collision-free across screens and modals (e.g., `1`–`3` tab switching in Instructions vs `1`–`4` variant choice in promotion modals; `d` reserve drop and `x` pass active only in Match when supported by the current game).

## 2. Multi-Screen, Modal & Focus Routing Precedence
Route keys in strict priority order:
1. Global exits (`Ctrl-C`, and `q` when not in a text-entry mode).
2. Active screen `Too small` viewport gate: suppress gameplay/menu/panel actions while allowing clean exit (`q` / `Ctrl-C`).
3. Non-Match screens (`MainMenu`, tabbed `Instructions`):
   - **Main Menu:** `j`/`k`/Up/Down step focus across active rows; `h`/`l`/Left/Right cycle inline options (Game, game-specific options like board size, Mode); `Space`/`Enter` confirms actions (`Start`, `Resume`, `Instructions`, `Quit`). Hide or skip contextual rows (e.g., board size when the selected game has a fixed board) and immediately clamp focus if switching games hides a row.
   - **Return-target preservation:** Track where `Instructions` was opened from so `u`/`Esc`/`i` returns to `MainMenu` if opened from the menu, or back to the active `Match` without disturbing cursor/selection if opened mid-game. Opening `MainMenu` mid-game (`g`) exposes `Resume Match` and restores the active match on `Resume`/`u`/`Esc`.
   - **Tabbed Instructions:** `h`/`l`/Left/Right and `1`–`N` switch tabs (resetting `scroll_offset = 0`); `j`/`k`/Up/Down/`Space` scroll vertically within `[0, max_scroll]`.
4. Active in-match modals (help `?`, mode switcher `m`, promotion/variant picker, reserve drop picker `d`): consume modal keys; `u`/`Esc` closes the modal without corrupting underlying board state or focus.
5. Focused side panel (valid only while panel is visible):
   - `H` returns focus to the board; `J`/`K` step focus across panel sections; `Space` toggles expanded mode; `j`/`k`/Arrows scroll; `u`/`Esc` collapses expanded section first, otherwise returns focus to board.
6. Board focus:
   - `L` enters the side panel only if currently visible (otherwise no-op).
   - `h`/`j`/`k`/`l` and Arrows move cursor (or hop among deduplicated legal move/drop targets when selecting or dropping).
   - `u`/`Esc` cancels active drop mode or selection and restores the cursor to the origin/prior square.

Always force focus back to the board and collapse expanded state whenever layout hides the side panel.

## 3. Polymorphic Action Workflows & Restricted Screen-Space Targeting
- Support all three board interaction models cleanly via `core` capabilities (never hardcode game names in `src/tui/`):
  - **Two-step piece move** (e.g., Chess, Shogi): `Space` selects an owned piece with >= 1 legal target, saves origin, and snaps cursor to the first unique target; second `Space` confirms (opening promotion/variant modal if multiple legal actions share origin + destination).
  - **Direct intersection placement** (e.g., Go): `Space` on an intersection board directly applies `Action::Place { at }` if legal, with clear status feedback on illegal/suicide/ko attempts.
  - **Two-stage reserve drop** (when `game.supports_drops()`): `d` opens a picker filtered to active-side reserve piece kinds with count > 0 and >= 1 legal drop target; choosing a piece caches deduplicated legal drop coordinates from `game.legal_drops_for(kind)` (respecting game legality rules such as Nifu/dead-rank/Uchifuzume), snaps cursor to the first legal drop target, restricts cursor stepping strictly to those targets, confirms on `Space`, and cancels cleanly on `u`/`Esc`.
  - **Pass action** (when `game.supports_pass()`): `x` submits `Action::Pass` with clear turn/scoring feedback.
- For restricted target navigation (moves or drops):
  - Deduplicate destination coordinates in a fixed-capacity stack buffer so multi-variant destinations never cause dead keypresses. Handle zero targets safely.
  - Step in **screen space** (inverting deltas when the board is flipped) so `k`/Up always moves visually up and `l`/Right always moves visually right.
  - Keep only candidates strictly in the requested half-plane (`primary = dx * dir_x + dy * dir_y > 0`), rank by small perpendicular drift then short primary distance with a deterministic tie-breaker, and **stay put** if none exist.
- Invalidate stale selection, drop mode, cached targets, and transient modals whenever game state advances (move/drop/pass applied, engine reply, undo, restart, mode/game switch).

## 4. Scrollable Panel & Viewer State
- For live logs (move history), maintain `scroll_offset: usize` and `auto_follow: bool` (default `true`): pin to `max_scroll` on new entries when `auto_follow` is true; scrolling up disables `auto_follow`; scrolling back to `max_scroll` re-enables it; reset on restart or game/mode switch.
- For top-down documents (Instructions), default `scroll_offset = 0` and reset to `0` on tab switch.
- Compute `max_scroll = total_rows.saturating_sub(visible_rows)` and clamp `scroll_offset = scroll_offset.min(max_scroll)` during **both** input handling and rendering, since resize and expand/collapse change `visible_rows`.

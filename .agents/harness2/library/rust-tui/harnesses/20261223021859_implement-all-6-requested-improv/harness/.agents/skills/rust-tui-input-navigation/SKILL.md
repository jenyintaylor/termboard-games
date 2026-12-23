---
name: rust-tui-input-navigation
description: Raw terminal key decoding (uppercase H/J/K/L vs lowercase h/j/k/l, CSI/SS3 arrows, Esc), modal/focus routing precedence, deduplicated legal-target screen-space navigation with board flip, cancel/restore semantics, and clamped auto-follow scrolling.
---

# Rust TUI Input & Navigation

Apply these invariants whenever changing raw key decoding, focus movement, cursor/target selection, or scrollable/expandable views.

## 1. Raw Terminal Key Decoding
- Decode uppercase ASCII `b'H'`, `b'J'`, `b'K'`, `b'L'` into dedicated focus events **distinct** from lowercase `b'h'`, `b'j'`, `b'k'`, `b'l'` before any generic character fallback or case folding.
- Parse ANSI arrow/function prefixes (`ESC [` / `0x1B 0x5B` CSI and `ESC O` / `0x1B 0x4F` SS3) before treating a lone `0x1B` as `Esc`, so arrow keys never trigger cancel/close.
- Verify no collision among `Ctrl-C` (`0x03`), `Space`, `?`, `[` / `]`, `u`, `Esc`, and letters in any active mode or modal.

## 2. Modal & Focus Routing Precedence
Route keys in strict priority order:
1. Global exits (`Ctrl-C`, and `q` when not typing text).
2. "Too small" viewport gate: suppress gameplay/panel actions while allowing clean exit (`q` / `Ctrl-C`).
3. Active modals (help, mode selector, promotion/choice picker): consume modal keys; `u`/`Esc` closes the modal without corrupting underlying board selection or focus.
4. Focused side panel (valid only while panel is visible):
   - `H` returns focus to the board.
   - `J` / `K` step focus down / up across panel sections (clamped or consistently wrapped per spec), visually highlighting the focused section border distinctly.
   - `Space` toggles expanded mode for the focused section.
   - `j` / `k` and Up/Down arrows scroll the focused scrollable or expanded view.
   - `u` / `Esc` collapses an expanded section first; otherwise returns focus to the board.
5. Board focus:
   - `L` enters the side panel only if currently visible (otherwise no-op).
   - `h` / `j` / `k` / `l` and Arrow keys move the cursor (or hop among legal targets when a piece is selected).
   - `u` / `Esc` clears selection + cached targets and restores the cursor to the origin square.

Always force focus back to the board and collapse expanded state whenever layout hides the side panel.

## 3. Restricted Legal-Target Navigation (Screen Space)
- When a piece is selected, collect legal moves into a fixed-capacity stack buffer and **deduplicate destination coordinates** (e.g., multiple promotion variants sharing one destination square). Duplicate destinations make directional presses appear dead while cycling invisible variants.
- Handle zero legal targets safely (never index `[0]` unconditionally or trap selection with no valid target).
- On selection, save the origin square and snap the cursor to the first unique legal target.
- Perform directional stepping in **screen space**, not raw model coordinates: invert row/col deltas when the view is flipped so `k`/Up always moves visually upward and `l`/Right always moves visually rightward.
- For sparse targets (knights, diagonals, sliders):
  - Keep only candidates strictly in the requested half-plane (`primary = dx * dir_x + dy * dir_y > 0`).
  - Rank candidates by small perpendicular drift and short primary distance (e.g., minimizing `(perp.abs(), primary)` or a clear directional cone weight) with a deterministic coordinate tie-breaker so behavior never depends on iteration order.
  - If no candidate lies in that direction, **stay put** rather than wrapping or jumping backward.
- Confirming (`Space`) resolves the hovered target (opening the promotion/variant modal if multiple legal moves share origin + destination).
- Invalidate stale selection/targets whenever game state advances (move applied, opponent/engine move, undo, restart, mode change).

## 4. Scrollable & Expandable Panel State
- Maintain `scroll_offset: usize` and `auto_follow: bool` (default `true` for live logs like move history):
  - When new entries arrive and `auto_follow` is `true`, pin to the bottom (`max_scroll`).
  - Scrolling up manually sets `auto_follow = false`; scrolling back down to `max_scroll` re-enables `auto_follow = true`.
  - Reset scroll and `auto_follow` on restart or mode switch.
- Compute `max_scroll = total_rows.saturating_sub(visible_rows)` and clamp `scroll_offset = scroll_offset.min(max_scroll)` during **both** input handling and rendering, since resize and expand/collapse change `visible_rows`.
- Render a compact range/scroll indicator when `total_rows > visible_rows` using stack-formatted integers.

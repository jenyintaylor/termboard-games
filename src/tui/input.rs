//! Zero-allocation raw byte decoder translating Vim and ANSI terminal keys into `KeyEvent`.

/// High-level keyboard command decoded from raw terminal input.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum KeyEvent {
    /// Move cursor left (`h` or Left Arrow).
    Left,
    /// Move cursor down (`j` or Down Arrow).
    Down,
    /// Move cursor up (`k` or Up Arrow).
    Up,
    /// Move cursor right (`l` or Right Arrow).
    Right,
    /// Select piece under cursor or confirm target action (`Space`).
    SelectConfirm,
    /// Clear current piece selection (`u`).
    Unselect,
    /// Cancel modal overlay or clear selection (`Esc`).
    Escape,
    /// Confirm modal default (`Enter`).
    Enter,
    /// Open the 3-mode selector (`m`).
    ModeMenu,
    /// Pause or resume autonomous agent play (`p`).
    TogglePause,
    /// Single-step one agent move while paused (`n`).
    StepAgent,
    /// Increase AvA delay (`[`).
    Slower,
    /// Decrease AvA delay (`]`).
    Faster,
    /// Flip board orientation (`f`).
    FlipBoard,
    /// Restart current match (`r`).
    Restart,
    /// Toggle help overlay (`?`).
    ToggleHelp,
    /// Quit application (`q` outside promotion picker).
    Quit,
    /// Hard interrupt (`Ctrl-C`).
    CtrlC,
    /// Numeric selection key (`1`..`9`).
    Digit(u8),
    /// Letter key needed for context-sensitive overlays such as promotions (`b`, `n`, `q`, `r`).
    Char(char),
}

/// Decodes raw terminal bytes into stack-allocated `KeyEvent`s, returning the count written.
pub fn decode_bytes(bytes: &[u8], out: &mut [KeyEvent]) -> usize {
    let mut i = 0usize;
    let mut written = 0usize;

    while i < bytes.len() && written < out.len() {
        let b = bytes[i];
        if b == 0x1b {
            if i + 2 < bytes.len() && (bytes[i + 1] == b'[' || bytes[i + 1] == b'O') {
                let code = bytes[i + 2];
                let ev = match code {
                    b'A' => Some(KeyEvent::Up),
                    b'B' => Some(KeyEvent::Down),
                    b'C' => Some(KeyEvent::Right),
                    b'D' => Some(KeyEvent::Left),
                    _ => None,
                };
                if let Some(key) = ev {
                    out[written] = key;
                    written += 1;
                    i += 3;
                    continue;
                }
                i += 3;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                continue;
            }
            out[written] = KeyEvent::Escape;
            written += 1;
            i += 1;
            continue;
        }

        let ev = match b {
            0x03 => Some(KeyEvent::CtrlC),
            b'\r' | b'\n' => Some(KeyEvent::Enter),
            b' ' => Some(KeyEvent::SelectConfirm),
            b'h' | b'H' => Some(KeyEvent::Left),
            b'j' | b'J' => Some(KeyEvent::Down),
            b'k' | b'K' => Some(KeyEvent::Up),
            b'l' | b'L' => Some(KeyEvent::Right),
            b'u' | b'U' => Some(KeyEvent::Unselect),
            b'm' | b'M' => Some(KeyEvent::ModeMenu),
            b'p' | b'P' => Some(KeyEvent::TogglePause),
            b'n' | b'N' => Some(KeyEvent::StepAgent),
            b'[' => Some(KeyEvent::Slower),
            b']' => Some(KeyEvent::Faster),
            b'f' | b'F' => Some(KeyEvent::FlipBoard),
            b'r' | b'R' => Some(KeyEvent::Restart),
            b'?' => Some(KeyEvent::ToggleHelp),
            b'q' | b'Q' => Some(KeyEvent::Quit),
            b'1'..=b'9' => Some(KeyEvent::Digit(b - b'0')),
            b'b' | b'B' => Some(KeyEvent::Char('b')),
            _ => None,
        };

        if let Some(key) = ev {
            out[written] = key;
            written += 1;
        }
        i += 1;
    }

    written
}

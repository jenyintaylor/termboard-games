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
    /// Move focus left (`H`).
    FocusLeft,
    /// Move focus down (`J`).
    FocusDown,
    /// Move focus up (`K`).
    FocusUp,
    /// Move focus right (`L`).
    FocusRight,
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
    /// Open or return to the flagship Main Menu (`g`).
    MainMenu,
    /// Open or toggle the per-game Instructions viewer (`i`).
    Instructions,
    /// Open the reserve hand drop picker (`d`, when supported by game).
    DropPiece,
    /// Pass the current turn (`x`, when supported by game).
    PassTurn,
    /// Pause or resume autonomous engine play (`p`).
    TogglePause,
    /// Single-step one engine move while paused (`n`).
    StepAgent,
    /// Increase EvE delay (`[`).
    Slower,
    /// Decrease EvE delay (`]`).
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
    /// Context-sensitive lowercase ASCII letter key for game-defined dialogs.
    Char(char),
}

/// Decodes raw terminal bytes into stack-allocated `KeyEvent`s, returning the count written.
pub fn decode_bytes(bytes: &[u8], out: &mut [KeyEvent]) -> usize {
    let mut i = 0usize;
    let mut written = 0usize;

    while i < bytes.len() && written < out.len() {
        let b = bytes[i];
        if b == 0x1b {
            if i + 1 < bytes.len() && bytes[i + 1] == b'[' {
                let mut end = i + 2;
                while end < bytes.len() && (0x20..=0x3f).contains(&bytes[end]) {
                    end += 1;
                }
                if end < bytes.len() && (0x40..=0x7e).contains(&bytes[end]) {
                    if end == i + 2 {
                        if let Some(key) = map_arrow(bytes[end]) {
                            out[written] = key;
                            written += 1;
                        }
                    }
                    i = end + 1;
                    continue;
                }
                i = end;
                continue;
            }
            if i + 2 < bytes.len() && bytes[i + 1] == b'O' {
                if let Some(key) = map_arrow(bytes[i + 2]) {
                    out[written] = key;
                    written += 1;
                }
                i += 3;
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
            b'h' => Some(KeyEvent::Left),
            b'j' => Some(KeyEvent::Down),
            b'k' => Some(KeyEvent::Up),
            b'l' => Some(KeyEvent::Right),
            b'H' => Some(KeyEvent::FocusLeft),
            b'J' => Some(KeyEvent::FocusDown),
            b'K' => Some(KeyEvent::FocusUp),
            b'L' => Some(KeyEvent::FocusRight),
            b'u' | b'U' => Some(KeyEvent::Unselect),
            b'm' | b'M' => Some(KeyEvent::ModeMenu),
            b'g' | b'G' => Some(KeyEvent::MainMenu),
            b'i' | b'I' => Some(KeyEvent::Instructions),
            b'd' | b'D' => Some(KeyEvent::DropPiece),
            b'x' | b'X' => Some(KeyEvent::PassTurn),
            b'p' | b'P' => Some(KeyEvent::TogglePause),
            b'n' | b'N' => Some(KeyEvent::StepAgent),
            b'[' => Some(KeyEvent::Slower),
            b']' => Some(KeyEvent::Faster),
            b'f' | b'F' => Some(KeyEvent::FlipBoard),
            b'r' | b'R' => Some(KeyEvent::Restart),
            b'?' => Some(KeyEvent::ToggleHelp),
            b'q' | b'Q' => Some(KeyEvent::Quit),
            b'1'..=b'9' => Some(KeyEvent::Digit(b - b'0')),
            b'a'..=b'z' => Some(KeyEvent::Char(b as char)),
            b'A'..=b'Z' => Some(KeyEvent::Char((b + 32) as char)),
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

#[inline]
const fn map_arrow(code: u8) -> Option<KeyEvent> {
    match code {
        b'A' => Some(KeyEvent::Up),
        b'B' => Some(KeyEvent::Down),
        b'C' => Some(KeyEvent::Right),
        b'D' => Some(KeyEvent::Left),
        _ => None,
    }
}

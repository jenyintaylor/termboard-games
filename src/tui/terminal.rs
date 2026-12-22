//! Linux POSIX raw-mode terminal driver with deterministic RAII, EOF, and signal teardown.

use std::ffi::c_void;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use super::surface::{MAX_SURFACE_COLS, MAX_SURFACE_ROWS};

const STDIN_FILENO: i32 = 0;
const STDOUT_FILENO: i32 = 1;
const TCSANOW: i32 = 0;
const TIOCGWINSZ: usize = 0x5413;
const POLLIN: i16 = 0x0001;
const POLLERR: i16 = 0x0008;
const POLLHUP: i16 = 0x0010;
const POLLNVAL: i16 = 0x0020;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
const SIGWINCH: i32 = 28;
const SIG_ERR: usize = usize::MAX;

const BRKINT: u32 = 0x0002;
const INPCK: u32 = 0x0010;
const ISTRIP: u32 = 0x0020;
const ICRNL: u32 = 0x0100;
const IXON: u32 = 0x0400;
const OPOST: u32 = 0x0001;
const CS8: u32 = 0x0030;
const ISIG: u32 = 0x0001;
const ICANON: u32 = 0x0002;
const ECHO: u32 = 0x0008;
const IEXTEN: u32 = 0x8000;
const VTIME: usize = 5;
const VMIN: usize = 6;
const NCCS: usize = 32;

const ENTER_TUI_SEQ: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H";
const LEAVE_TUI_SEQ: &[u8] = b"\x1b[0m\x1b[?25h\x1b[?1049l";

/// Outcome of polling and reading raw input from stdin.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PollRead {
    /// Poll timed out or was interrupted by a signal with no bytes ready.
    Timeout,
    /// Read `n` raw input bytes into the caller's stack buffer.
    Bytes(usize),
    /// Stdin reached EOF or the controlling PTY hung up (`POLLHUP`/`POLLERR`).
    Eof,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: u8,
    c_cc: [u8; NCCS],
    c_ispeed: u32,
    c_ospeed: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct Winsize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

extern "C" {
    fn isatty(fd: i32) -> i32;
    fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    fn ioctl(fd: i32, request: usize, ...) -> i32;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn signal(signum: i32, handler: usize) -> usize;
}

static SAVED_TERMIOS: Mutex<Option<Termios>> = Mutex::new(None);
static PREV_SIGWINCH: AtomicUsize = AtomicUsize::new(SIG_ERR);
static PREV_SIGINT: AtomicUsize = AtomicUsize::new(SIG_ERR);
static PREV_SIGTERM: AtomicUsize = AtomicUsize::new(SIG_ERR);
static RAW_ACTIVE: AtomicBool = AtomicBool::new(false);
static RESIZE_PENDING: AtomicBool = AtomicBool::new(false);
static INTERRUPT_PENDING: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigwinch(_sig: i32) {
    RESIZE_PENDING.store(true, Ordering::SeqCst);
}

extern "C" fn handle_terminate(_sig: i32) {
    INTERRUPT_PENDING.store(true, Ordering::SeqCst);
}

/// Returns true if both stdin and stdout are attached to an interactive TTY.
pub fn is_interactive_tty() -> bool {
    unsafe { isatty(STDIN_FILENO) == 1 && isatty(STDOUT_FILENO) == 1 }
}

/// Queries active terminal dimensions `(cols, rows)` clamped to bounded surface ceilings.
pub fn terminal_size() -> (u16, u16) {
    let mut ws = Winsize::default();
    let ok = unsafe { ioctl(STDOUT_FILENO, TIOCGWINSZ, &mut ws) == 0 };
    if ok && ws.ws_col > 0 && ws.ws_row > 0 {
        (
            ws.ws_col.min(MAX_SURFACE_COLS),
            ws.ws_row.min(MAX_SURFACE_ROWS),
        )
    } else {
        (80, 24)
    }
}

/// Consumes and returns whether a `SIGWINCH` resize signal arrived since the last check.
pub fn take_resize_flag() -> bool {
    RESIZE_PENDING.swap(false, Ordering::SeqCst)
}

/// Returns true if `SIGINT` or `SIGTERM` has been received.
pub fn interrupt_requested() -> bool {
    INTERRUPT_PENDING.load(Ordering::SeqCst)
}

/// Polls stdin for up to `timeout_ms` and reads available bytes, distinguishing EOF/HUP cleanly.
pub fn poll_read_bytes(buf: &mut [u8], timeout_ms: i32) -> io::Result<PollRead> {
    let mut pfd = PollFd {
        fd: STDIN_FILENO,
        events: POLLIN,
        revents: 0,
    };
    let ready = unsafe { poll(&mut pfd, 1, timeout_ms) };
    if ready < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            return Ok(PollRead::Timeout);
        }
        return Err(err);
    }
    if ready == 0 {
        return Ok(PollRead::Timeout);
    }
    if (pfd.revents & POLLIN) == 0 {
        if (pfd.revents & (POLLHUP | POLLERR | POLLNVAL)) != 0 {
            return Ok(PollRead::Eof);
        }
        return Ok(PollRead::Timeout);
    }
    let n = unsafe { read(STDIN_FILENO, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
    if n < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            return Ok(PollRead::Timeout);
        }
        return Err(err);
    }
    if n == 0 {
        return Ok(PollRead::Eof);
    }
    Ok(PollRead::Bytes(n as usize))
}

/// Restores saved terminal attributes, prior signal handlers, and alternate screen cleanly.
pub fn restore_terminal_state() {
    if !RAW_ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
    restore_signal(SIGWINCH, &PREV_SIGWINCH);
    restore_signal(SIGINT, &PREV_SIGINT);
    restore_signal(SIGTERM, &PREV_SIGTERM);

    if let Ok(guard) = SAVED_TERMIOS.lock() {
        if let Some(orig) = *guard {
            unsafe {
                let _ = tcsetattr(STDIN_FILENO, TCSANOW, &orig);
            }
        }
    }
    let mut out = io::stdout().lock();
    let _ = out.write_all(LEAVE_TUI_SEQ);
    let _ = out.flush();
}

fn restore_signal(sig: i32, slot: &AtomicUsize) {
    let prev = slot.swap(SIG_ERR, Ordering::SeqCst);
    if prev != SIG_ERR {
        unsafe {
            let _ = signal(sig, prev);
        }
    }
}

/// RAII guard that enters POSIX raw mode and guarantees terminal restoration on drop.
pub struct TerminalGuard {
    active: bool,
}

impl TerminalGuard {
    /// Enables raw mode, enters the alternate screen, hides the cursor, and installs signals.
    pub fn enter() -> io::Result<Self> {
        if !is_interactive_tty() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "interactive mode requires a TTY (use --once or --bench for non-TTY output)",
            ));
        }

        let mut orig = Termios {
            c_iflag: 0,
            c_oflag: 0,
            c_cflag: 0,
            c_lflag: 0,
            c_line: 0,
            c_cc: [0; NCCS],
            c_ispeed: 0,
            c_ospeed: 0,
        };
        if unsafe { tcgetattr(STDIN_FILENO, &mut orig) } != 0 {
            return Err(io::Error::last_os_error());
        }

        if let Ok(mut slot) = SAVED_TERMIOS.lock() {
            *slot = Some(orig);
        }

        if !PANIC_HOOK_INSTALLED.swap(true, Ordering::SeqCst) {
            let prev_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                restore_terminal_state();
                prev_hook(info);
            }));
        }

        let mut raw = orig;
        raw.c_iflag &= !(BRKINT | ICRNL | INPCK | ISTRIP | IXON);
        raw.c_oflag &= !OPOST;
        raw.c_cflag |= CS8;
        raw.c_lflag &= !(ECHO | ICANON | IEXTEN | ISIG);
        raw.c_cc[VMIN] = 0;
        raw.c_cc[VTIME] = 0;

        if unsafe { tcsetattr(STDIN_FILENO, TCSANOW, &raw) } != 0 {
            return Err(io::Error::last_os_error());
        }

        RESIZE_PENDING.store(false, Ordering::SeqCst);
        INTERRUPT_PENDING.store(false, Ordering::SeqCst);
        RAW_ACTIVE.store(true, Ordering::SeqCst);

        let guard = Self { active: true };
        unsafe {
            PREV_SIGWINCH.store(
                signal(SIGWINCH, handle_sigwinch as *const () as usize),
                Ordering::SeqCst,
            );
            PREV_SIGINT.store(
                signal(SIGINT, handle_terminate as *const () as usize),
                Ordering::SeqCst,
            );
            PREV_SIGTERM.store(
                signal(SIGTERM, handle_terminate as *const () as usize),
                Ordering::SeqCst,
            );
        }

        let mut out = io::stdout().lock();
        out.write_all(ENTER_TUI_SEQ)?;
        out.flush()?;

        Ok(guard)
    }

    /// Writes a rendered byte slice to stdout and flushes immediately.
    pub fn write_frame(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let mut out = io::stdout().lock();
        out.write_all(bytes)?;
        out.flush()
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.active {
            self.active = false;
            restore_terminal_state();
        }
    }
}

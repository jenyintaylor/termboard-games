//! Linux POSIX raw-mode terminal driver with deterministic RAII and signal teardown.

use std::ffi::c_void;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const STDIN_FILENO: i32 = 0;
const STDOUT_FILENO: i32 = 1;
const TCSANOW: i32 = 0;
const TIOCGWINSZ: usize = 0x5413;
const POLLIN: i16 = 0x0001;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
const SIGWINCH: i32 = 28;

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
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
}

static SAVED_TERMIOS: Mutex<Option<Termios>> = Mutex::new(None);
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

/// Queries the active terminal dimensions `(cols, rows)`, falling back to `(80, 24)`.
pub fn terminal_size() -> (u16, u16) {
    let mut ws = Winsize::default();
    let ok = unsafe { ioctl(STDOUT_FILENO, TIOCGWINSZ, &mut ws) == 0 };
    if ok && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col, ws.ws_row)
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

/// Polls stdin for up to `timeout_ms` and reads available bytes into `buf` without allocating.
pub fn poll_read_bytes(buf: &mut [u8], timeout_ms: i32) -> io::Result<usize> {
    let mut pfd = PollFd {
        fd: STDIN_FILENO,
        events: POLLIN,
        revents: 0,
    };
    let ready = unsafe { poll(&mut pfd, 1, timeout_ms) };
    if ready <= 0 {
        return Ok(0);
    }
    if (pfd.revents & POLLIN) == 0 {
        return Ok(0);
    }
    let n = unsafe { read(STDIN_FILENO, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
    if n < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            return Ok(0);
        }
        return Err(err);
    }
    Ok(n as usize)
}

/// Restores saved terminal attributes and exits the alternate screen buffer safely.
pub fn restore_terminal_state() {
    if !RAW_ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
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

        unsafe {
            signal(SIGWINCH, handle_sigwinch);
            signal(SIGINT, handle_terminate);
            signal(SIGTERM, handle_terminate);
        }

        let mut out = io::stdout().lock();
        out.write_all(ENTER_TUI_SEQ)?;
        out.flush()?;

        Ok(Self { active: true })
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

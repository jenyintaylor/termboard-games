"""Shared virtual terminal screen and real-PTY process harness for E2E tests."""

import codecs
import fcntl
import os
import pty
import re
import select
import signal
import struct
import subprocess
import termios
import time

BIN = "./target/release/termchess"
CSI_RE = re.compile(r"\x1b\[([0-9;?]*)([A-Za-z])")


class VtScreen:
    """Minimal ANSI screen buffer tracking cursor placement and cell text for PTY assertions."""

    def __init__(self, cols: int, rows: int) -> None:
        self.cols = cols
        self.rows = rows
        self.cx = 0
        self.cy = 0
        self.grid = [[" "] * cols for _ in range(rows)]
        self.pending = ""

    def resize(self, cols: int, rows: int) -> None:
        """Reset screen dimensions to match a SIGWINCH resize."""
        self.cols = cols
        self.rows = rows
        self.cx = 0
        self.cy = 0
        self.grid = [[" "] * cols for _ in range(rows)]

    def feed(self, chunk: str) -> None:
        """Apply ANSI escape sequences and text onto the virtual screen grid."""
        data = self.pending + chunk
        self.pending = ""
        i = 0
        n = len(data)
        while i < n:
            if data[i] == "\x1b":
                if i + 1 >= n:
                    self.pending = data[i:]
                    break
                if data[i + 1] == "[":
                    match = CSI_RE.match(data, i)
                    if not match:
                        if n - i < 24:
                            self.pending = data[i:]
                            break
                        i += 1
                        continue
                    params, cmd = match.group(1), match.group(2)
                    self._apply_csi(params, cmd)
                    i = match.end()
                    continue
                i += 2
                continue
            ch = data[i]
            i += 1
            if ch == "\r":
                self.cx = 0
            elif ch == "\n":
                self.cy = min(self.rows - 1, self.cy + 1)
                self.cx = 0
            elif ord(ch) >= 32:
                if 0 <= self.cy < self.rows and 0 <= self.cx < self.cols:
                    self.grid[self.cy][self.cx] = ch
                    self.cx += 1

    def _apply_csi(self, params: str, cmd: str) -> None:
        if cmd in ("H", "f"):
            parts = params.split(";") if params else []
            r = int(parts[0]) - 1 if len(parts) >= 1 and parts[0].isdigit() else 0
            c = int(parts[1]) - 1 if len(parts) >= 2 and parts[1].isdigit() else 0
            self.cy = max(0, min(self.rows - 1, r))
            self.cx = max(0, min(self.cols - 1, c))
        elif cmd == "J" and params in ("2", ""):
            self.grid = [[" "] * self.cols for _ in range(self.rows)]

    def text(self) -> str:
        """Return the full visible screen contents as newline-joined rows."""
        return "\n".join("".join(row) for row in self.grid)


class PtySession:
    """Manages a live child process attached to a real Linux PTY with window size control."""

    def __init__(self, args: list[str], cols: int = 100, rows: int = 32) -> None:
        self.master, self.slave = pty.openpty()
        self.orig_attrs = termios.tcgetattr(self.slave)
        self.set_size(cols, rows)
        self.screen = VtScreen(cols, rows)
        self.raw_log = bytearray()
        self.decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")
        self.proc = subprocess.Popen(
            [BIN, *args],
            stdin=self.slave,
            stdout=self.slave,
            stderr=self.slave,
            close_fds=True,
        )

    def set_size(self, cols: int, rows: int) -> None:
        """Set PTY window dimensions via TIOCSWINSZ."""
        winsz = struct.pack("HHHH", rows, cols, 0, 0)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, winsz)

    def resize(self, cols: int, rows: int) -> None:
        """Update PTY dimensions and notify the child with SIGWINCH."""
        self.set_size(cols, rows)
        self.screen.resize(cols, rows)
        os.kill(self.proc.pid, signal.SIGWINCH)

    def send(self, payload: bytes) -> None:
        """Write raw keystrokes to the PTY master."""
        os.write(self.master, payload)

    def pump(self, seconds: float) -> None:
        """Drain PTY output into the virtual screen for up to `seconds`."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            timeout = max(0.01, min(0.05, end - time.monotonic()))
            rlist, _, _ = select.select([self.master], [], [], timeout)
            if not rlist:
                if self.proc.poll() is not None:
                    break
                continue
            try:
                data = os.read(self.master, 8192)
            except OSError:
                break
            if not data:
                break
            self.raw_log.extend(data)
            self.screen.feed(self.decoder.decode(data, final=False))

    def wait_for(self, needle: str, timeout: float = 3.0) -> str:
        """Wait until `needle` appears on the rendered virtual terminal screen."""
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            txt = self.screen.text()
            if needle in txt:
                return txt
            self.pump(0.05)
        raise AssertionError(f"Timed out waiting for {needle!r}; screen was:\n{self.screen.text()}")

    def close_and_verify(self, quit_key: bytes = b"q", max_exit_s: float = 1.5) -> None:
        """Quit cleanly, assert exit code 0, alt-screen teardown, and termios restoration."""
        try:
            t0 = time.monotonic()
            self.send(quit_key)
            while self.proc.poll() is None and (time.monotonic() - t0) < max_exit_s:
                self.pump(0.05)
            self.pump(0.05)
            rc = self.proc.poll()
            if rc is None:
                self.proc.kill()
                self.proc.wait()
                raise AssertionError("Process failed to exit cleanly after quit command")
            if rc != 0:
                raise AssertionError(f"Expected exit code 0, got {rc}")

            raw_bytes = bytes(self.raw_log)
            if b"\x1b[?25h" not in raw_bytes or b"\x1b[?1049l" not in raw_bytes:
                raise AssertionError("Missing cursor-show or alternate-screen restore escape sequence")

            final_attrs = termios.tcgetattr(self.slave)
            lflag = final_attrs[3]
            if not (lflag & termios.ECHO) or not (lflag & termios.ICANON):
                raise AssertionError("PTY termios ECHO/ICANON flags were not restored on exit")
        finally:
            os.close(self.master)
            os.close(self.slave)

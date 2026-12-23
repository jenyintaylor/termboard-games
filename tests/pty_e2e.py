#!/usr/bin/env python3
"""Real-PTY end-to-end verification of Vim controls, modes, promotions, resize, and teardown."""

import codecs
import fcntl
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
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

        os.close(self.master)
        os.close(self.slave)


def test_hvh_vim_controls_and_teardown() -> None:
    """Verify hjkl navigation, restricted targets, u origin restore, and e4 move."""
    sess = PtySession(["--mode", "hvh"], 100, 32)
    sess.wait_for("termchess | Chess | HvH")
    sess.wait_for("Cursor: e2 (White Pawn)")
    sess.wait_for("STATS & SCORE")
    sess.wait_for("HISTORY")

    sess.send(b" ")
    sess.wait_for("Selected e2 (2 legal)")

    sess.send(b"u")
    sess.wait_for("Selection cleared")
    sess.wait_for("Cursor: e2 (White Pawn)")

    sess.send(b" kkk ")
    sess.wait_for("1. e4")
    sess.wait_for("Black to move")

    sess.send(b"LKKK ")
    sess.wait_for("STATS & SCORE [-]")
    sess.send(b"uH")
    sess.send(b"?")
    sess.wait_for("H J K L")
    sess.wait_for("HvH/EvH/EvE")
    sess.send(b"\x1b")

    sess.send(b"r")
    sess.wait_for("Match restarted")
    sess.wait_for("White to move")

    sess.close_and_verify()


def test_promotion_over_pty() -> None:
    """Verify keyboard promotion modal and Rook underpromotion giving check over PTY."""
    fen = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1"
    sess = PtySession(["--mode", "hvh", "--fen", fen], 100, 32)
    sess.wait_for("termchess | Chess | HvH")

    sess.send(b"hhhhkkkkk ")
    sess.wait_for("Selected a7 (1 legal)")

    sess.send(b" ")
    sess.wait_for("PROMOTE PIECE")

    sess.send(b"r")
    sess.wait_for("a8=R+")
    sess.wait_for("CHECK: Black to move")
    sess.close_and_verify()


def test_evh_human_move_and_engine_reply() -> None:
    """Verify EvH plays human opening move and receives non-blocking Engine response."""
    sess = PtySession(
        ["--mode", "evh", "--side", "white", "--depth", "4", "--time-ms", "150", "--tt-mb", "2"],
        100,
        32,
    )
    sess.wait_for("EvH (You: White)")
    sess.send(b" k ")
    sess.wait_for("1. e4")
    sess.wait_for("Engine d", timeout=4.0)
    sess.wait_for("White to move", timeout=4.0)
    sess.close_and_verify()


def test_eve_autonomous_pause_step_and_cancel() -> None:
    """Verify EvE plays autonomously, pauses with p, steps with n, and exits promptly."""
    sess = PtySession(
        [
            "--mode",
            "eve",
            "--depth",
            "3",
            "--time-ms",
            "80",
            "--eve-delay-ms",
            "20",
            "--tt-mb",
            "2",
        ],
        100,
        32,
    )
    sess.wait_for("termchess | Chess | EvE")
    sess.wait_for("2.", timeout=5.0)

    sess.send(b"p")
    sess.wait_for("EvE PAUSED")
    sess.pump(0.2)
    paused_screen = sess.screen.text()
    match_before = re.search(r"Ply:\s*(\d+)", paused_screen)
    if not match_before:
        raise AssertionError(f"Missing Ply counter while paused:\n{paused_screen}")
    ply_before = int(match_before.group(1))

    sess.send(b"n")
    sess.wait_for(f"Ply: {ply_before + 1}", timeout=3.0)
    sess.pump(0.25)
    after_screen = sess.screen.text()
    if "EvE PAUSED" not in after_screen:
        raise AssertionError(f"Expected EvE to remain paused after single step:\n{after_screen}")
    sess.close_and_verify(quit_key=b"\x03", max_exit_s=1.0)


def test_live_resize_and_small_viewport() -> None:
    """Verify SIGWINCH live resizing across wide, compact, minimum, and too-small tiers."""
    sess = PtySession(["--mode", "hvh"], 160, 50)
    sess.wait_for("termchess | Chess | HvH")
    sess.wait_for("STATS & SCORE")

    sess.resize(130, 42)
    sess.wait_for("STATS & SCORE")

    sess.resize(100, 32)
    sess.wait_for("STATS & SCORE")
    sess.send(b"LK ")
    sess.wait_for("LAST EVENT [-]")

    sess.resize(80, 24)
    sess.wait_for("termchess | Chess | HvH")
    sess.wait_for("Cursor: e2 (White Pawn)")
    if "STATS & SCORE" in sess.screen.text():
        raise AssertionError("Expected right panel hidden at 80x24")

    sess.resize(30, 21)
    sess.wait_for("Chess | HvH")

    sess.resize(44, 14)
    sess.wait_for("Too small: 44x14")
    sess.wait_for("Min 30x21")

    sess.resize(24, 12)
    sess.wait_for("Too small: 24x12")

    sess.resize(20, 8)
    sess.wait_for("Too small: 20x8")
    sess.close_and_verify()


def test_fail_closed_cli() -> None:
    """Verify malformed FEN and non-TTY interactive invocation fail closed with non-zero status."""
    bad_fen = subprocess.run(
        [BIN, "--fen", "not-a-valid-fen", "--once"],
        capture_output=True,
        text=True,
        check=False,
    )
    if bad_fen.returncode == 0 or "invalid --fen" not in bad_fen.stderr:
        raise AssertionError(f"Expected fail-closed FEN rejection, got {bad_fen}")

    no_tty = subprocess.run(
        [BIN, "--mode", "hvh"],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=False,
    )
    if no_tty.returncode == 0 or "TTY" not in no_tty.stderr:
        raise AssertionError(f"Expected fail-closed non-TTY error, got {no_tty}")

    for flag in ("--nerd", "--unicode", "--ascii"):
        snap = subprocess.run(
            [BIN, "--mode", "hvh", flag, "--once", "--width", "80", "--height", "24"],
            capture_output=True,
            text=True,
            check=False,
        )
        if snap.returncode != 0 or "termchess" not in snap.stdout:
            raise AssertionError(f"Expected {flag} --once success, got {snap}")
        if flag == "--nerd" and "\uF0857" not in snap.stdout and "\uED62" not in snap.stdout:
            raise AssertionError("Expected Nerd Font king glyph in --nerd output")
        if flag == "--unicode" and "♔" not in snap.stdout:
            raise AssertionError("Expected Unicode king glyph in --unicode output")
        if flag == "--ascii" and "K" not in snap.stdout:
            raise AssertionError("Expected ASCII king glyph in --ascii output")

    for flag, val in (
        ("--width", "65535"),
        ("--width", "0"),
        ("--height", "999"),
        ("--mode", "avh"),
        ("--mode", "ava"),
        ("--ava-delay-ms", "10"),
    ):
        bad_arg = subprocess.run(
            [BIN, flag, val, "--once"],
            capture_output=True,
            text=True,
            check=False,
        )
        if bad_arg.returncode != 2:
            raise AssertionError(f"Expected fail-closed {flag} {val}, got {bad_arg}")


def test_pty_hangup_eof_exits_cleanly() -> None:
    """Verify closing the PTY master (EOF/POLLHUP) exits promptly with restored termios."""
    sess = PtySession(["--mode", "hvh"], 100, 32)
    sess.wait_for("termchess | Chess | HvH")

    t0 = time.monotonic()
    os.close(sess.master)
    try:
        rc = sess.proc.wait(timeout=0.5)
    except subprocess.TimeoutExpired as exc:
        sess.proc.kill()
        sess.proc.wait()
        os.close(sess.slave)
        raise AssertionError("Process spun instead of exiting promptly on PTY EOF/HUP") from exc

    elapsed = time.monotonic() - t0
    os.close(sess.slave)
    if rc != 0:
        raise AssertionError(f"Expected exit code 0 on PTY EOF, got {rc} (in {elapsed:.3f}s)")


def main() -> int:
    """Execute all real-PTY end-to-end verification tests."""
    tests = [
        test_hvh_vim_controls_and_teardown,
        test_promotion_over_pty,
        test_evh_human_move_and_engine_reply,
        test_eve_autonomous_pause_step_and_cancel,
        test_live_resize_and_small_viewport,
        test_pty_hangup_eof_exits_cleanly,
        test_fail_closed_cli,
    ]
    for fn in tests:
        fn()
        print(f"PTY PASS: {fn.__name__}")
    print(f"ALL {len(tests)} REAL-PTY E2E TESTS PASSED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

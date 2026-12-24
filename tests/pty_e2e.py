#!/usr/bin/env python3
"""Real-PTY end-to-end verification of Vim controls, multi-game menu, instructions, and teardown."""

import os
import re
import subprocess
import time

from pty_harness import BIN, PtySession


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
        if flag == "--nerd" and "\U000F0857" not in snap.stdout and "\uED62" not in snap.stdout:
            raise AssertionError("Expected Nerd Font king glyph in --nerd output")
        if flag == "--unicode" and "♔" not in snap.stdout:
            raise AssertionError("Expected Unicode king glyph in --unicode output")
        if flag == "--ascii" and "K" not in snap.stdout:
            raise AssertionError("Expected ASCII king glyph in --ascii output")

    for bad_args in (
        ["--width", "65535", "--once"],
        ["--width", "0", "--once"],
        ["--height", "999", "--once"],
        ["--mode", "avh", "--once"],
        ["--mode", "ava", "--once"],
        ["--ava-delay-ms", "10", "--once"],
        ["--game", "checkers", "--once"],
        ["--game", "go", "--board-size", "11", "--once"],
        ["--game", "chess", "--board-size", "9", "--once"],
        ["--game", "shogi", "--board-size", "9", "--once"],
        ["--board-size", "13", "--once"],
        ["--game", "go", "--fen", "invalid", "--once"],
        ["--menu", "--instructions", "--once"],
    ):
        bad_arg = subprocess.run(
            [BIN, *bad_args],
            capture_output=True,
            text=True,
            check=False,
        )
        if bad_arg.returncode != 2:
            raise AssertionError(f"Expected fail-closed {bad_args}, got {bad_arg}")

    for ok_args, expected in (
        (["--menu", "--once", "--width", "100", "--height", "32"], "TERMCHESS"),
        (["--instructions", "--game", "chess", "--once", "--width", "100", "--height", "32"], "Checkmate"),
        (["--instructions", "--game", "shogi", "--once", "--width", "100", "--height", "32"], "Sennichite"),
        (["--instructions", "--game", "go", "--once", "--width", "100", "--height", "32"], "6.5 komi"),
        (["--game", "shogi", "--mode", "hvh", "--once", "--width", "100", "--height", "32"], "IN HAND"),
        (["--game", "go", "--board-size", "13", "--mode", "hvh", "--once", "--width", "100", "--height", "32"], "PRISONERS"),
    ):
        ok_res = subprocess.run(
            [BIN, *ok_args],
            capture_output=True,
            text=True,
            check=False,
        )
        if ok_res.returncode != 0 or expected not in ok_res.stdout:
            raise AssertionError(f"Expected {expected!r} in {ok_args}, got {ok_res}")


def test_main_menu_and_instructions_over_pty() -> None:
    """Verify bare launch Main Menu, Go board-size row, tabbed Instructions, and game launch."""
    sess = PtySession([], 100, 32)
    sess.wait_for("TERMCHESS")
    sess.send(b"ll")
    sess.wait_for("13x13")
    sess.send(b"i")
    sess.wait_for("INSTRUCTIONS: Go")
    sess.send(b"2")
    sess.wait_for("INSTRUCTIONS: Shogi")
    sess.send(b"jjj")
    sess.send(b"u")
    sess.wait_for("TERMCHESS")
    sess.send(b"hjj ")
    sess.wait_for("termchess | Shogi |")
    sess.send(b"g")
    sess.wait_for("Resume Match (Shogi")
    sess.close_and_verify()


def test_shogi_interactive_drop_over_pty() -> None:
    """Verify Shogi hand drop picker, legal target stepping, and drop confirmation over PTY."""
    sfen = "4k4/9/9/9/9/9/1PPPPPPPP/9/4K4 b PG 1"
    sess = PtySession(["--game", "shogi", "--mode", "hvh", "--fen", sfen], 100, 32)
    sess.wait_for("IN HAND")
    sess.send(b"d")
    sess.wait_for("DROP FROM HAND")
    sess.send(b"2")
    sess.wait_for("Drop Pawn")
    sess.send(b" ")
    sess.wait_for("Gote to move")
    sess.close_and_verify()


def test_go_placement_and_double_pass_over_pty() -> None:
    """Verify Go stone placement, live telemetry, and double-pass Tromp-Taylor scoring over PTY."""
    sess = PtySession(["--game", "go", "--board-size", "9", "--mode", "hvh"], 100, 32)
    sess.wait_for("PRISONERS")
    sess.send(b" ")
    sess.wait_for("White to move")
    sess.send(b"x")
    sess.wait_for("passed")
    sess.send(b"x")
    sess.wait_for("Final: B+")
    sess.close_and_verify()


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
        test_main_menu_and_instructions_over_pty,
        test_shogi_interactive_drop_over_pty,
        test_go_placement_and_double_pass_over_pty,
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

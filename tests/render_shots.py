#!/usr/bin/env python3
"""Render real ANSI terminal frames of termchess into crisp PNG screenshots for visual audit."""

import codecs
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import struct
import subprocess
import sys
import termios
import time
import unicodedata

from PIL import Image, ImageDraw, ImageFont

BIN = "./target/release/termchess"
OUT_DIR = Path("screenshots")
FONT_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
FONT_BOLD_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
NF_FONT_PATH = "/usr/share/fonts/truetype/nerd-fonts/SymbolsNerdFontMono-Regular.ttf"
CSI_RE = re.compile(r"\x1b\[([0-9;?]*)([A-Za-z])")

DEFAULT_FG = (232, 236, 242)
DEFAULT_BG = (18, 21, 26)

BASE16 = [
    (0, 0, 0),
    (205, 49, 49),
    (13, 188, 121),
    (229, 229, 16),
    (36, 114, 200),
    (188, 63, 188),
    (17, 168, 205),
    (229, 229, 229),
    (102, 102, 102),
    (241, 76, 76),
    (35, 209, 139),
    (245, 245, 67),
    (59, 142, 234),
    (214, 112, 214),
    (41, 184, 219),
    (255, 255, 255),
]


def xterm256_rgb(code: int) -> tuple[int, int, int]:
    """Convert an ANSI 256-color palette index into an RGB tuple."""
    if code < 16:
        return BASE16[code]
    if code < 232:
        idx = code - 16
        r = idx // 36
        g = (idx % 36) // 6
        b = idx % 6
        steps = [0, 95, 135, 175, 215, 255]
        return (steps[r], steps[g], steps[b])
    gray = 8 + (code - 232) * 10
    return (gray, gray, gray)


class ColorVt:
    """Color-aware ANSI cell grid capable of rendering to a PNG image."""

    def __init__(self, cols: int, rows: int) -> None:
        self.cols = cols
        self.rows = rows
        self.cx = 0
        self.cy = 0
        self.fg = DEFAULT_FG
        self.bg = DEFAULT_BG
        self.bold = False
        self.dim = False
        self.reverse = False
        self.pending = ""
        self.grid = [[(" ", DEFAULT_FG, DEFAULT_BG, False) for _ in range(cols)] for _ in range(rows)]

    def feed(self, chunk: str) -> None:
        """Parse ANSI CSI cursor/SGR codes and characters into the styled cell matrix."""
        text = self.pending + chunk
        self.pending = ""
        i = 0
        n = len(text)
        while i < n:
            if text[i] == "\x1b":
                if i + 1 >= n:
                    self.pending = text[i:]
                    break
                if text[i + 1] == "[":
                    match = CSI_RE.match(text, i)
                    if not match:
                        if n - i < 32:
                            self.pending = text[i:]
                            break
                        i += 1
                        continue
                    self._apply_csi(match.group(1), match.group(2))
                    i = match.end()
                    continue
                i += 2
                continue
            ch = text[i]
            i += 1
            if ch == "\r":
                self.cx = 0
            elif ch == "\n":
                self.cy = min(self.rows - 1, self.cy + 1)
                self.cx = 0
            elif ord(ch) >= 32:
                if 0 <= self.cy < self.rows and 0 <= self.cx < self.cols:
                    eff_fg, eff_bg = (self.bg, self.fg) if self.reverse else (self.fg, self.bg)
                    fg = tuple(int(c * 0.65) for c in eff_fg) if self.dim else eff_fg
                    self.grid[self.cy][self.cx] = (ch, fg, eff_bg, self.bold)
                    self.cx += 1

    def _apply_csi(self, params: str, cmd: str) -> None:
        if cmd in ("H", "f"):
            parts = params.split(";") if params else []
            r = int(parts[0]) - 1 if len(parts) >= 1 and parts[0].isdigit() else 0
            c = int(parts[1]) - 1 if len(parts) >= 2 and parts[1].isdigit() else 0
            self.cy = max(0, min(self.rows - 1, r))
            self.cx = max(0, min(self.cols - 1, c))
        elif cmd == "J" and params in ("2", ""):
            self.grid = [
                [(" ", DEFAULT_FG, DEFAULT_BG, False) for _ in range(self.cols)]
                for _ in range(self.rows)
            ]
        elif cmd == "m":
            nums = [int(x) for x in params.split(";") if x.isdigit()] if params else [0]
            j = 0
            while j < len(nums):
                code = nums[j]
                if code == 0:
                    self.fg = DEFAULT_FG
                    self.bg = DEFAULT_BG
                    self.bold = False
                    self.dim = False
                    self.reverse = False
                elif code == 1:
                    self.bold = True
                elif code == 2:
                    self.dim = True
                elif code == 7:
                    self.reverse = True
                elif 30 <= code <= 37:
                    self.fg = BASE16[code - 30]
                elif 90 <= code <= 97:
                    self.fg = BASE16[code - 90 + 8]
                elif 40 <= code <= 47:
                    self.bg = BASE16[code - 40]
                elif 100 <= code <= 107:
                    self.bg = BASE16[code - 100 + 8]
                elif code == 39:
                    self.fg = DEFAULT_FG
                elif code == 49:
                    self.bg = DEFAULT_BG
                elif code == 38 and j + 2 < len(nums) and nums[j + 1] == 5:
                    self.fg = xterm256_rgb(nums[j + 2])
                    j += 2
                elif code == 48 and j + 2 < len(nums) and nums[j + 1] == 5:
                    self.bg = xterm256_rgb(nums[j + 2])
                    j += 2
                j += 1

    def save_png(self, path: Path) -> None:
        """Persist this virtual terminal grid as a PNG screenshot."""
        save_grid_png(self.grid, self.cols, self.rows, path)


def is_nerd_glyph(ch: str) -> bool:
    """Return true when `ch` resides in a Nerd Font Private Use Area block."""
    cp = ord(ch)
    return (0xE000 <= cp <= 0xF8FF) or (0xF0000 <= cp <= 0xFFFFF)


def save_grid_png(grid: list[list[tuple[str, tuple[int, int, int], tuple[int, int, int], bool]]], cols: int, rows: int, path: Path) -> None:
    """Render the styled grid using DejaVu Sans Mono with Symbols Nerd Font Mono fallback."""
    font_reg = ImageFont.truetype(FONT_PATH, 16)
    font_bold = ImageFont.truetype(FONT_BOLD_PATH, 16)
    font_nf = ImageFont.truetype(NF_FONT_PATH, 18) if Path(NF_FONT_PATH).exists() else font_reg
    cw = 10
    ch = 20
    pad = 12
    img = Image.new("RGB", (cols * cw + pad * 2, rows * ch + pad * 2), DEFAULT_BG)
    draw = ImageDraw.Draw(img)

    for r in range(rows):
        y = pad + r * ch
        for c in range(cols):
            glyph, fg, bg, bold = grid[r][c]
            x = pad + c * cw
            if bg != DEFAULT_BG:
                draw.rectangle([x, y, x + cw - 1, y + ch - 1], fill=bg)
            if glyph == " ":
                continue
            if is_nerd_glyph(glyph):
                bbox = draw.textbbox((0, 0), glyph, font=font_nf)
                gw = bbox[2] - bbox[0]
                gh = bbox[3] - bbox[1]
                gx = x + (cw - gw) // 2 - bbox[0]
                gy = y + (ch - gh) // 2 - bbox[1]
                draw.text((gx, gy), glyph, fill=fg, font=font_nf)
            else:
                draw.text((x, y), glyph, fill=fg, font=font_bold if bold else font_reg)

    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path)


def verify_bg_continuity(vt: ColorVt, cols: int, rows: int, label: str) -> None:
    """Assert shaded dark-square background appears without bleeding onto outer borders."""
    dark_rgb = xterm256_rgb(236)
    dark_cells = 0
    for r in range(rows):
        for c in range(cols):
            ch, _fg, bg, _bold = vt.grid[r][c]
            if bg == dark_rgb:
                dark_cells += 1
                if ch in ("┌", "┬", "┐", "├", "┼", "┤", "└", "┴", "┘", "─", "│"):
                    raise AssertionError(f"{label}: dark bg leaked onto border char {ch!r} at ({c},{r})")
            if r == 0 and bg != DEFAULT_BG:
                raise AssertionError(f"{label}: unexpected bg bleed on header row at col {c}")
    if dark_cells == 0:
        raise AssertionError(f"{label}: expected shaded dark square cells (xterm 236)")


def verify_zero_tofu_glyphs(vt: ColorVt, cols: int, rows: int, label: str) -> None:
    """Assert every emitted non-space glyph is single-width and present in the font stack."""
    font_reg = ImageFont.truetype(FONT_PATH, 16)
    font_nf = ImageFont.truetype(NF_FONT_PATH, 18) if Path(NF_FONT_PATH).exists() else font_reg
    checked: set[str] = set()
    for r in range(rows):
        for c in range(cols):
            ch, _fg, _bg, _bold = vt.grid[r][c]
            if ch == " " or ch in checked:
                continue
            checked.add(ch)
            ea = unicodedata.east_asian_width(ch)
            if ea in ("W", "F"):
                raise AssertionError(f"{label}: wide glyph {ch!r} (U+{ord(ch):04X}) at ({c},{r})")
            font = font_nf if is_nerd_glyph(ch) else font_reg
            if font.getmask(ch).getbbox() is None:
                raise AssertionError(f"{label}: tofu/missing glyph {ch!r} (U+{ord(ch):04X})")


def capture_once(args: list[str], cols: int, rows: int, out_path: Path, check_bg: bool = True) -> None:
    """Capture a single --once frame from termchess and save it as PNG."""
    raw = subprocess.check_output(
        [BIN, *args, "--once", "--width", str(cols), "--height", str(rows)],
        text=True,
    )
    vt = ColorVt(cols, rows)
    vt.feed(raw)
    verify_zero_tofu_glyphs(vt, cols, rows, out_path.name)
    if check_bg:
        verify_bg_continuity(vt, cols, rows, out_path.name)
    vt.save_png(out_path)


def capture_pty_interaction(args: list[str], keys: bytes, cols: int, rows: int, out_path: Path, check_bg: bool = True) -> None:
    """Drive termchess over a real PTY, feed keystrokes, and render the live terminal frame."""
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    proc = subprocess.Popen([BIN, *args], stdin=slave, stdout=slave, stderr=slave, close_fds=True)
    vt = ColorVt(cols, rows)
    decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")

    def drain(dur: float) -> None:
        end = time.monotonic() + dur
        while time.monotonic() < end:
            rlist, _, _ = select.select([master], [], [], 0.03)
            if not rlist:
                continue
            try:
                chunk = os.read(master, 8192)
            except OSError:
                break
            if not chunk:
                break
            vt.feed(decoder.decode(chunk, final=False))

    drain(0.25)
    os.write(master, keys)
    drain(0.65)
    verify_zero_tofu_glyphs(vt, cols, rows, out_path.name)
    if check_bg:
        verify_bg_continuity(vt, cols, rows, out_path.name)
    vt.save_png(out_path)
    os.write(master, b"q")
    proc.wait(timeout=2.0)
    os.close(master)
    os.close(slave)


def main() -> int:
    """Generate visual verification screenshots across games, menus, instructions, and viewports."""
    once_only = "--once-only" in sys.argv[1:]
    for old_name in ("04_ava_check_80x24.png", "06_avh_live_moves_100x32.png", "07_min_viewport_24x12.png"):
        old_path = OUT_DIR / old_name
        if old_path.exists():
            old_path.unlink()

    capture_once(["--mode", "hvh"], 160, 50, OUT_DIR / "00_hvh_xxl_160x50.png")
    capture_once(["--mode", "hvh"], 130, 42, OUT_DIR / "01_hvh_xl_130x42.png")
    capture_once(["--mode", "hvh"], 100, 32, OUT_DIR / "02_hvh_start_100x32.png")
    capture_once(
        [
            "--mode",
            "eve",
            "--fen",
            "rnbqkbnr/ppp2ppp/3p4/1B2p3/4P3/8/PPPP1PPP/RNBQK1NR b KQkq - 1 3",
        ],
        80,
        24,
        OUT_DIR / "04_eve_check_80x24.png",
    )
    capture_once(["--mode", "hvh"], 44, 14, OUT_DIR / "05_small_viewport_44x14.png", check_bg=False)
    capture_once(["--mode", "hvh"], 30, 21, OUT_DIR / "07_min_viewport_30x21.png")
    capture_once(["--mode", "hvh"], 24, 12, OUT_DIR / "10_too_small_24x12.png", check_bg=False)

    capture_once(["--menu"], 100, 32, OUT_DIR / "11_main_menu_100x32.png", check_bg=False)
    capture_once(
        ["--menu", "--game", "go", "--board-size", "13"],
        100,
        32,
        OUT_DIR / "12_main_menu_go_100x32.png",
        check_bg=False,
    )
    capture_once(
        ["--instructions", "--game", "chess"],
        100,
        32,
        OUT_DIR / "13_instructions_chess_100x32.png",
        check_bg=False,
    )
    capture_once(
        ["--instructions", "--game", "shogi"],
        100,
        32,
        OUT_DIR / "14_instructions_shogi_100x32.png",
        check_bg=False,
    )
    capture_once(
        ["--instructions", "--game", "go"],
        100,
        32,
        OUT_DIR / "15_instructions_go_100x32.png",
        check_bg=False,
    )
    capture_once(
        ["--game", "shogi", "--mode", "hvh"],
        100,
        32,
        OUT_DIR / "16_shogi_start_100x32.png",
    )
    capture_once(
        [
            "--game",
            "shogi",
            "--mode",
            "hvh",
            "--fen",
            "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15",
        ],
        100,
        32,
        OUT_DIR / "17_shogi_midgame_hand_100x32.png",
    )
    capture_once(
        ["--game", "go", "--board-size", "9", "--mode", "hvh"],
        100,
        32,
        OUT_DIR / "18_go_9x9_100x32.png",
        check_bg=False,
    )
    capture_once(
        ["--game", "go", "--board-size", "13", "--mode", "hvh"],
        100,
        32,
        OUT_DIR / "19_go_13x13_100x32.png",
        check_bg=False,
    )

    if not once_only:
        capture_pty_interaction(
            ["--mode", "hvh"],
            b" ",
            100,
            32,
            OUT_DIR / "03_hvh_selected_pty_100x32.png",
        )
        capture_pty_interaction(
            ["--mode", "evh", "--side", "white", "--depth", "4", "--time-ms", "120", "--tt-mb", "2"],
            b" k ",
            100,
            32,
            OUT_DIR / "06_evh_live_moves_100x32.png",
        )
        capture_pty_interaction(
            ["--mode", "evh", "--side", "white", "--depth", "4", "--time-ms", "120", "--tt-mb", "2"],
            b" k LKKK ",
            100,
            32,
            OUT_DIR / "08_panel_expanded_100x32.png",
        )
        capture_pty_interaction(
            ["--mode", "hvh"],
            b"?",
            100,
            32,
            OUT_DIR / "09_help_modal_100x32.png",
        )
        capture_pty_interaction(
            ["--game", "go", "--board-size", "9", "--mode", "hvh"],
            b"  h j ",
            100,
            32,
            OUT_DIR / "20_go_9x9_live_pty_100x32.png",
            check_bg=False,
        )
        capture_pty_interaction(
            [
                "--game",
                "shogi",
                "--mode",
                "hvh",
                "--fen",
                "lnsgk2nl/1r4gs1/p1ppp2pp/1p4p2/7P1/2P6/PP1PP+b2P/1+R5S1/LNSGK1GNL b BP2p 15",
            ],
            b"d",
            100,
            32,
            OUT_DIR / "21_shogi_drop_modal_pty_100x32.png",
        )

    for p in sorted(OUT_DIR.glob("*.png")):
        print(f"SHOT: {p} ({p.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

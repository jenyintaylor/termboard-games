#!/usr/bin/env python3
"""Generate 32x32 canonical grayscale sprite masks from Nerd Font v3 chess glyphs."""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

FONT_PATH = "/usr/share/fonts/truetype/nerd-fonts/SymbolsNerdFontMono-Regular.ttf"
SPRITE_SIZE = 32
TOP_PAD = 0
BOTTOM_PAD = 0
SIDE_PAD = 1
OUT_ROOT = Path("assets/chess")
GLYPH_SETS = {
    "white": {
        "king": 0xED62,
        "queen": 0xED65,
        "rook": 0xED66,
        "bishop": 0xED60,
        "knight": 0xED63,
        "pawn": 0xED64,
    },
    "black": {
        "king": 0xF0857,
        "queen": 0xF085A,
        "rook": 0xF085B,
        "bishop": 0xF085C,
        "knight": 0xF0858,
        "pawn": 0xF0859,
    },
}
RAMP = ".123456789#"


def measure_glyph(
    font: ImageFont.FreeTypeFont, codepoint: int
) -> tuple[Image.Image, int, int]:
    """Render one glyph trimmed to non-zero coverage pixels and return its image and bounds."""
    canvas = Image.new("L", (360, 360), 0)
    draw = ImageDraw.Draw(canvas)
    ch = chr(codepoint)
    bbox = draw.textbbox((0, 0), ch, font=font)
    draw.text((24 - bbox[0], 24 - bbox[1]), ch, fill=255, font=font)
    nz = canvas.getbbox()
    if nz is None:
        return Image.new("L", (1, 1), 0), 1, 1
    crop = canvas.crop(nz)
    return crop, crop.width, crop.height


def rasterize_shared(
    crop: Image.Image, gw: int, gh: int, shared_side: int, size: int
) -> list[str]:
    """Place a cropped glyph on a shared bottom-aligned baseline with vertical breathing room."""
    inner_w = size - SIDE_PAD * 2
    inner_h = size - TOP_PAD - BOTTOM_PAD
    scale = min(inner_w / shared_side, inner_h / shared_side)
    target_w = max(1, int(round(gw * scale)))
    target_h = max(1, int(round(gh * scale)))
    resized = crop.resize((target_w, target_h), Image.Resampling.BOX)
    frame = Image.new("L", (size, size), 0)
    ox = (size - target_w) // 2
    oy = size - BOTTOM_PAD - target_h
    frame.paste(resized, (ox, oy))
    px = frame.load()
    rows: list[str] = []
    for y in range(size):
        line = []
        for x in range(size):
            level = int(round(px[x, y] * (len(RAMP) - 1) / 255.0))
            line.append(RAMP[max(0, min(len(RAMP) - 1, level))])
        rows.append("".join(line))
    return rows


def main() -> int:
    """Write proportional chess sprite mask assets under assets/chess/{white,black}."""
    font = ImageFont.truetype(FONT_PATH, 240)
    for side, pieces in GLYPH_SETS.items():
        measured = {name: measure_glyph(font, cp) for name, cp in pieces.items()}
        shared_side = max(max(gw, gh) for _, gw, gh in measured.values())
        out_dir = OUT_ROOT / side
        out_dir.mkdir(parents=True, exist_ok=True)
        for name, (crop, gw, gh) in measured.items():
            rows = rasterize_shared(crop, gw, gh, shared_side, SPRITE_SIZE)
            dest = out_dir / f"{name}.txt"
            dest.write_text("\n".join(rows) + "\n", encoding="utf-8")
            cp = pieces[name]
            print(
                f"ASSET: {dest} ({SPRITE_SIZE}x{SPRITE_SIZE}, raw={gw}x{gh}, ref={shared_side}, U+{cp:X})"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

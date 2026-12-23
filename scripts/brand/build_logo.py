"""Builds the Screeners logo files.

The mark is a lens with three rising candles; the tallest one breaks out
through a gap in the rim. The wordmark is "screeners" in Space Grotesk Bold
(SIL Open Font License), turned into outlines so it looks the same
everywhere without loading a font.

Usage:
    pip install fonttools uharfbuzz
    python scripts/brand/build_logo.py path/to/SpaceGrotesk[wght].ttf

Get the font from https://github.com/google/fonts/tree/main/ofl/spacegrotesk
"""

import io
import math
import sys
from pathlib import Path

import uharfbuzz as hb
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "docs" / "assets" / "brand"
PUBLIC = ROOT / "web" / "public"
COMPONENT = ROOT / "web" / "src" / "components" / "logoPaths.ts"

INK_DARK_BG = "#e6edf3"
INK_LIGHT_BG = "#0f1720"
TILE = "#0b1016"
GREEN_TOP = "#45e0a0"
GREEN_BOTTOM = "#1fa971"

WORD = "screeners"
TRACKING = -14  # font units per glyph

# --- mark geometry, 48 x 48 box -------------------------------------------
CX, CY, R, RING = 21.0, 21.0, 15.0, 4.5
GAP_FROM, GAP_TO = -20.0, -75.0  # degrees; the breakout candle exits here


def polar(deg: float) -> tuple[float, float]:
    rad = math.radians(deg)
    return CX + R * math.cos(rad), CY + R * math.sin(rad)


def mark(ink: str, gid: str, bold: bool = False) -> str:
    """`bold` is the small-size cut: thicker rim, wider candles, fewer wicks."""
    x1, y1 = polar(GAP_FROM)
    x2, y2 = polar(GAP_TO)
    ring = f"M{x1:.3f} {y1:.3f}A{R} {R} 0 1 1 {x2:.3f} {y2:.3f}"
    width = 5.6 if bold else 4.4
    candles = [
        # center x, wick top, wick bottom, body top, body bottom, opacity
        (14.0 if bold else 14.5, 19.0, 29.0, 21.0, 27.5 if bold else 27.0, 0.55 if bold else 0.5),
        (21.2 if bold else 21.5, 12.5, 26.0, 14.5 if bold else 15.0, 23.0, 0.8 if bold else 0.75),
        (28.6 if bold else 28.5, 1.5, 21.5, 6.0 if bold else 6.5, 19.5 if bold else 19.0, 1.0),
    ]
    parts = [
        f'<path d="{ring}" fill="none" stroke="{ink}" stroke-width="{6 if bold else RING}"/>',
        f'<path d="M32.6 32.6L42.5 42.5" stroke="{ink}" stroke-width="{7 if bold else 6}" stroke-linecap="round"/>',
    ]
    for i, (x, wt, wb, bt, bb, op) in enumerate(candles):
        fill = f"url(#{gid})"
        wick = (
            f'<path d="M{x} {wt}V{wb}" stroke="{fill}" stroke-width="{2.4 if bold else 1.8}" stroke-linecap="round"/>'
            if not bold or i == 2
            else ""
        )
        parts.append(
            f'<g opacity="{op}">{wick}'
            f'<rect x="{x - width / 2}" y="{bt}" width="{width}" height="{bb - bt}" rx="1" fill="{fill}"/></g>'
        )
    return "".join(parts)


def gradient(gid: str) -> str:
    return (
        f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="48" gradientUnits="userSpaceOnUse">'
        f'<stop offset="0" stop-color="{GREEN_TOP}"/><stop offset="1" stop-color="{GREEN_BOTTOM}"/>'
        "</linearGradient>"
    )


# --- wordmark ---------------------------------------------------------------
def wordmark_path(font_path: str) -> tuple[str, tuple[float, float, float, float], int]:
    font = TTFont(font_path)
    static = instancer.instantiateVariableFont(font, {"wght": 700})
    buf = io.BytesIO()
    static.save(buf)
    face = hb.Face(buf.getvalue())
    shaper = hb.Font(face)
    hb_buf = hb.Buffer()
    hb_buf.add_str(WORD)
    hb_buf.guess_segment_properties()
    hb.shape(shaper, hb_buf, {"kern": True, "liga": False})

    glyphs = static.getGlyphSet()
    order = static.getGlyphOrder()
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.0f}")
    bounds = BoundsPen(glyphs)
    x = 0
    for info, pos in zip(hb_buf.glyph_infos, hb_buf.glyph_positions):
        name = order[info.codepoint]
        t = (1, 0, 0, -1, x + pos.x_offset, -pos.y_offset)
        glyphs[name].draw(TransformPen(pen, t))
        glyphs[name].draw(TransformPen(bounds, t))
        x += pos.x_advance + TRACKING
    return pen.getCommands(), bounds.bounds, static["OS/2"].sxHeight


def svg(width: float, height: float, body: str, label: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height:.0f}" '
        f'width="{width:.0f}" height="{height:.0f}" role="img" aria-label="{label}">'
        f"<title>{label}</title>{body}</svg>\n"
    )


def main() -> None:
    font_path = sys.argv[1] if len(sys.argv) > 1 else "SpaceGrotesk[wght].ttf"
    d, (bx0, by0, bx1, by1), x_height = wordmark_path(font_path)

    # Lockup: 48px mark, wordmark x-height 22px, baseline at y=36.
    scale = 22 / x_height
    word_x = 60 - bx0 * scale
    width = 60 + (bx1 - bx0) * scale + 4
    word = f'<path transform="translate({word_x:.2f} 36) scale({scale:.5f})" d="{d}"/>'

    for name, ink in (("logo-dark.svg", INK_DARK_BG), ("logo-light.svg", INK_LIGHT_BG)):
        body = f"<defs>{gradient('g')}</defs>{mark(ink, 'g')}<g fill=\"{ink}\">{word}</g>"
        (BRAND / name).write_text(svg(width, 48, body, "Screeners"))

    for name, ink in (("mark-dark.svg", INK_DARK_BG), ("mark-light.svg", INK_LIGHT_BG)):
        (BRAND / name).write_text(svg(48, 48, f"<defs>{gradient('g')}</defs>{mark(ink, 'g')}", "Screeners"))

    # App icon: the mark on a dark tile, used for the favicon and touch icon.
    tile = (
        f"<defs>{gradient('g')}</defs>"
        f'<rect width="48" height="48" rx="11" fill="{TILE}"/>'
        f'<g transform="translate(2.3 3.4) scale(0.86)">{mark(INK_DARK_BG, "g", bold=True)}</g>'
    )
    tile_svg = svg(48, 48, tile, "Screeners")
    (BRAND / "app-icon.svg").write_text(tile_svg)
    (PUBLIC / "favicon.svg").write_text(tile_svg)

    COMPONENT.write_text(
        "// Generated by scripts/brand/build_logo.py. Do not edit by hand.\n"
        f"export const WORDMARK_D = {d!r}\n"
        f"export const WORDMARK_TRANSFORM = 'translate({word_x:.2f} 36) scale({scale:.5f})'\n"
        f"export const LOGO_WIDTH = {width:.0f}\n"
    )
    print(f"logo {width:.0f}x48, wordmark scale {scale:.5f}")


if __name__ == "__main__":
    main()

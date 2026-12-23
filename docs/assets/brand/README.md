# Brand

## The logo

A lens over three rising candles; the tallest breaks out through a gap in
the rim. It says what the app does: screen the market and catch the move.
Next to it, the wordmark "screeners" in lowercase.

| File | Use |
|---|---|
| `logo-dark.svg` | Full logo on dark backgrounds |
| `logo-light.svg` | Full logo on light backgrounds |
| `mark-dark.svg`, `mark-light.svg` | The mark alone |
| `app-icon.svg` | Mark on a dark tile, bold cut for small sizes (favicon, app icon) |
| `social-preview.png` | 1200 x 630 card for link previews |

In the web app the logo is the `Logo` component, which draws the same
geometry and uses the current text color for the ink.

## Colors

| Role | Value |
|---|---|
| Breakout green (gradient) | `#45e0a0` to `#1fa971` |
| Ink on dark | `#e6edf3` |
| Ink on light | `#0f1720` |
| Tile | `#0b1016` |

## Usage

- Keep clear space around the logo of at least the lens radius.
- Use `app-icon.svg` below 40 px; the full mark loses its wicks when small.
- Do not recolor the candles red, stretch the logo or add effects.

## Rebuilding

The files are generated so the wordmark is exact outlines, not live text:

```bash
pip install fonttools uharfbuzz
# Space Grotesk variable font from github.com/google/fonts (ofl/spacegrotesk)
python scripts/brand/build_logo.py path/to/SpaceGrotesk[wght].ttf
```

The script writes the SVGs here, `web/public/favicon.svg` and
`web/src/components/logoPaths.ts`. PNGs (touch icon, social card) are
rendered from the SVGs with headless Chrome.

The wordmark uses Space Grotesk under the SIL Open Font License 1.1.

#!/usr/bin/env python3
"""Generate the Backup Agent brand kit masters (direction D: M + database badge).

Family: My Vehicles M-tornante. Palette ink/cream/amber. Symbols, lockups and
app/web icons are emitted as flat SVG (no live <text>, no gradients).
Run with the parent brand venv (fonttools): see README.
"""
import os
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.recordingPen import DecomposingRecordingPen

HERE = os.path.dirname(__file__)
KIT = os.path.join(HERE, "..", "kit")
FONT = os.path.join(HERE, "fonts", "SpaceGrotesk-var.ttf")
INK, CREAM, AMBER = "#1E2A30", "#F1EEE8", "#F2A93B"
NAME = "My Vehicles Backup Agent"

M_FULL = (
    "M76,194 L76,62 A18,18 0 0 0 40,62 L40,194 A18,18 0 0 0 76,194 Z "
    "M44.04,73.36 L114.04,159.36 A18,18 0 0 0 141.96,136.64 L71.96,50.64 A18,18 0 0 0 44.04,73.36 Z "
    "M141.96,159.36 L211.96,73.36 A18,18 0 0 0 184.04,50.64 L114.04,136.64 A18,18 0 0 0 141.96,159.36 Z "
    "M180,62 L180,194 A18,18 0 0 0 216,194 L216,62 A18,18 0 0 0 180,62 Z "
    "M63,158 L53,158 L53,136 L63,136 Z M63,120 L53,120 L53,98 L63,98 Z "
    "M70.18,84.89 L77.94,78.58 L91.83,95.64 L84.07,101.95 Z "
    "M94.17,114.36 L101.93,108.05 L115.82,125.11 L108.06,131.42 Z "
    "M147.94,131.42 L140.18,125.11 L154.07,108.05 L161.83,114.36 Z "
    "M171.93,101.95 L164.17,95.64 L178.06,78.58 L185.82,84.89 Z "
    "M193,98 L203,98 L203,120 L193,120 Z M193,136 L203,136 L203,158 L193,158 Z"
)
M_SMALL = (
    "M79,194 L79,62 A21,21 0 0 0 37,62 L37,194 A21,21 0 0 0 79,194 Z "
    "M41.71,75.26 L111.71,161.26 A21,21 0 0 0 144.29,134.74 L74.29,48.74 A21,21 0 0 0 41.71,75.26 Z "
    "M144.29,161.26 L214.29,75.26 A21,21 0 0 0 181.71,48.74 L111.71,134.74 A21,21 0 0 0 144.29,161.26 Z "
    "M177,62 L177,194 A21,21 0 0 0 219,194 L219,62 A21,21 0 0 0 177,62 Z"
)
M_TF = "translate(105,105) scale(0.8) translate(-128,-128)"
TILE = '<rect x="150" y="150" width="86" height="86" rx="18" fill="%s"/>'
DB_GLYPH = (
    '<g fill="none" stroke="%s" stroke-width="6" stroke-linecap="round" stroke-linejoin="round">'
    '<ellipse cx="193" cy="172" rx="24" ry="8"/>'
    '<path d="M169,172 L169,214 A24,8 0 0 0 217,214 L217,172"/>'
    '<path d="M169,186 A24,8 0 0 0 217,186"/>'
    '<path d="M169,200 A24,8 0 0 0 217,200"/></g>'
)


def symbol(m_fill, tile_fill, glyph=True, small=False):
    m = M_SMALL if small else M_FULL
    body = f'<g transform="{M_TF}"><path fill="{m_fill}" fill-rule="nonzero" d="{m}"/></g>'
    body += TILE % tile_fill
    if glyph:
        # Glyph is always ink: the tile is always amber, and cream-on-amber
        # (~1.7:1) would be illegible in reversed / app-icon contexts.
        body += DB_GLYPH % INK
    # The M+badge composition is diagonal; nudge its bbox to the optical centre
    # of the square canvas (slightly above geometric centre).
    return f'<g transform="translate(-6,-10)">{body}</g>'


def svg_wrap(inner, vb="0 0 256 256", title="My Vehicles Backup Agent"):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="256" height="256" '
        f'role="img" aria-labelledby="t">\n  <title id="t">{title}</title>\n  {inner}\n</svg>\n'
    )


def load_font(weight=500):
    font = TTFont(FONT)
    if "fvar" in font:
        instantiateVariableFont(font, {"wght": weight}, inplace=True)
    return font


def text_path(font, text, cap, tracking_em=0.02):
    upm = font["head"].unitsPerEm
    cap_h = getattr(font["OS/2"], "sCapHeight", None) or int(upm * 0.7)
    scale = cap / cap_h
    cmap = font.getBestCmap()
    gs = font.getGlyphSet()
    hmtx = font["hmtx"]
    x = 0.0
    parts = []
    tracking = tracking_em * upm * scale
    for ch in text:
        gname = cmap.get(ord(ch))
        if gname is None:
            continue
        adv, _ = hmtx[gname]
        if ch != " ":
            rec = DecomposingRecordingPen(gs)
            gs[gname].draw(rec)
            pen = SVGPathPen(gs)
            rec.replay(TransformPen(pen, (scale, 0, 0, -scale, x, 0)))
            d = pen.getCommands()
            if d:
                parts.append(d)
        x += adv * scale + tracking
    return " ".join(parts), x - tracking


def write(rel, content):
    path = os.path.join(KIT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as fh:
        fh.write(content)
    print("wrote", rel)


def main():
    # Symbols (color light / reversed, small cut, mono master)
    write("symbol/backup-agent-ink.svg", svg_wrap(symbol(INK, AMBER)))
    write("symbol/backup-agent-reversed.svg", svg_wrap(symbol(CREAM, AMBER)))
    write("symbol/backup-agent-small-ink.svg", svg_wrap(symbol(INK, AMBER, glyph=False, small=True)))
    write("symbol/backup-agent-small-reversed.svg", svg_wrap(symbol(CREAM, AMBER, glyph=False, small=True)))
    write("symbol/backup-agent-mono.svg", svg_wrap(symbol("#000000", "#000000", glyph=False)))

    font = load_font(500)
    # Horizontal lockup: symbol + full name on one line.
    pad, H, gap = 10.0, 188.0, 40.0
    s = H / 256.0
    d, w = text_path(font, NAME, 110.0)
    width = pad * 2 + H + gap + w
    height = pad * 2 + H
    base_y = pad + H / 2 + 110.0 / 2
    for tag, mfill in (("ink", INK), ("reversed", CREAM)):
        inner = (
            f'<g transform="translate({pad},{pad}) scale({s:.4f})">{symbol(mfill, AMBER)}</g>'
            f'<g transform="translate({pad + H + gap:.2f},{base_y:.2f})"><path fill="{mfill}" d="{d}"/></g>'
        )
        write(f"lockups/lockup-horizontal-{tag}.svg",
              f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.1f} {height:.1f}" role="img" aria-labelledby="t">\n'
              f'  <title id="t">{NAME}</title>\n  {inner}\n</svg>\n')

    # Stacked lockup: symbol above two-line name.
    cap, lgap, sgap = 72.0, 20.0, 30.0
    S = 150.0
    d1, w1 = text_path(font, "My Vehicles", cap)
    d2, w2 = text_path(font, "Backup Agent", cap)
    bw = max(w1, w2)
    sw = max(bw, S) + pad * 2
    # "Backup Agent" has a descender (g): reserve room below the last baseline.
    desc = cap * 0.3
    sh = pad + S + sgap + cap + lgap + cap + desc + pad
    for tag, mfill in (("ink", INK), ("reversed", CREAM)):
        inner = (
            f'<g transform="translate({(sw - S) / 2:.2f},{pad}) scale({S / 256.0:.4f})">{symbol(mfill, AMBER)}</g>'
            f'<g transform="translate({(sw - w1) / 2:.2f},{pad + S + sgap + cap:.2f})"><path fill="{mfill}" d="{d1}"/></g>'
            f'<g transform="translate({(sw - w2) / 2:.2f},{pad + S + sgap + cap + lgap + cap:.2f})"><path fill="{mfill}" d="{d2}"/></g>'
        )
        write(f"lockups/lockup-stacked-{tag}.svg",
              f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {sw:.1f} {sh:.1f}" role="img" aria-labelledby="t">\n'
              f'  <title id="t">{NAME}</title>\n  {inner}\n</svg>\n')

    # App icons: ink tile + cream M + amber badge (+ glyph at large size).
    for tag, rx in (("square", 0), ("rounded", 56)):
        tile = f'<rect x="0" y="0" width="256" height="256" rx="{rx}" fill="{INK}"/>'
        write(f"icon/app-icon-{tag}.svg", svg_wrap(tile + symbol(CREAM, AMBER)))
    # Favicon source: small cut on ink tile (reads at 16 px).
    write("icon/favicon-source.svg",
          svg_wrap(f'<rect x="0" y="0" width="256" height="256" fill="{INK}"/>' + symbol(CREAM, AMBER, glyph=False, small=True)))


if __name__ == "__main__":
    main()

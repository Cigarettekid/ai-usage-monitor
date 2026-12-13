"""Generate app.ico: an original gauge glyph for AI Usage Monitor.

Run with: python make_icon.py   (needs Pillow). Each size is drawn
separately at 8x and downsampled, with heavier strokes at small sizes.
The arc runs from OpenAI green to Claude orange to read as rising usage.
"""
import math
import os
from PIL import Image, ImageDraw

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SS = 8
GREEN = (16, 163, 127)
ORANGE = (217, 119, 87)
DISC = (31, 35, 41)
RIM = (62, 68, 78)
TRACK = (70, 77, 88)
NEEDLE = (240, 242, 245)
START, SWEEP, VALUE = 225.0, 270.0, 0.68  # degrees, y-up math, clockwise


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def point(cx, cy, r, deg):
    a = math.radians(deg)
    return cx + r * math.cos(a), cy - r * math.sin(a)


def dot(d, x, y, r, c):
    d.ellipse([x - r, y - r, x + r, y + r], fill=c)


def stroke_arc(d, cx, cy, r, w, frm, to, color):
    steps = max(64, int(abs(to - frm) * r / 40))
    for k in range(steps + 1):
        t = k / steps
        x, y = point(cx, cy, r, START - SWEEP * (frm + (to - frm) * t))
        dot(d, x, y, w / 2, color(frm + (to - frm) * t))


def render(size):
    n = size * SS
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    c = n / 2
    small = size <= 24
    pad = n * (0.02 if small else 0.04)
    rim = n * (0.035 if small else 0.025)
    d.ellipse([pad, pad, n - pad, n - pad], fill=RIM)
    d.ellipse([pad + rim, pad + rim, n - pad - rim, n - pad - rim], fill=DISC)
    w = n * (0.15 if small else 0.11)
    r = c - pad - rim - w / 2 - n * (0.06 if small else 0.07)
    stroke_arc(d, c, c, r, w, 0.0, 1.0, lambda t: TRACK)
    stroke_arc(d, c, c, r, w, 0.0, VALUE, lambda t: lerp(GREEN, ORANGE, t / VALUE))
    if size >= 48:
        for k in range(5):
            x0, y0 = point(c, c, r - w * 0.95, START - SWEEP * k / 4)
            x1, y1 = point(c, c, r - w * 1.45, START - SWEEP * k / 4)
            d.line([x0, y0, x1, y1], fill=TRACK, width=int(n * 0.022))
    ang = START - SWEEP * VALUE
    tip = point(c, c, r - w * (0.55 if small else 0.75), ang)
    nw = n * (0.095 if small else 0.055)
    back = point(c, c, nw * 0.9, ang + 180)
    side = lambda s: point(c, c, nw / 2, ang + 90 * s)
    d.polygon([tip, side(1), back, side(-1)], fill=NEEDLE)
    dot(d, c, c, n * (0.1 if small else 0.075), NEEDLE)
    dot(d, c, c, n * (0.04 if small else 0.032), DISC)
    return img.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    imgs = [render(s) for s in SIZES]
    imgs[-1].save(
        os.path.join(here, "app.ico"),
        sizes=[(s, s) for s in SIZES],
        append_images=imgs[:-1],
    )

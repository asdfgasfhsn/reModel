#!/usr/bin/env python3
"""Cut a generated image into a frame, driven by a recipe (docs/bezel-art.md, "Cut it").

  cut.py RECIPE [--out FILE]

Makes the see-through window (a rounded rectangle), and see-through "glass"
where the art is black (sky, tunnel depth) inside the `key` rectangles and
the `flood` regions, so the surround's glow shows through. Standard library
plus ImageMagick (`magick`, or `convert` and `identify` of ImageMagick 6).
"""
import math
import os
import shutil
import subprocess
import sys
from collections import deque

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recipe as R


def magick_cmds():
    """(convert, identify) argument lists for the ImageMagick installed."""
    if shutil.which("magick"):
        return ["magick"], ["magick", "identify"]
    if shutil.which("convert") and shutil.which("identify"):
        return ["convert"], ["identify"]
    raise SystemExit("cut.py: ImageMagick is not installed (magick, or convert and identify)")


def coder(path):
    """`path` with an explicit ImageMagick coder prefix (png:, webp: or jpeg:) from its magic
    bytes, so a file named .png that is an SVG, MVG or MSL is refused, not interpreted."""
    with open(path, "rb") as f:
        head = f.read(16)
    kind = R.sniff(head)
    if kind is None:
        raise SystemExit(f"cut.py: {path} is not a PNG, WebP or JPEG image")
    if os.path.getsize(path) > R.MAX_BYTES:
        raise SystemExit(f"cut.py: {path} is over {R.MAX_BYTES // (1024 * 1024)} MB")
    return {"png": "png:", "webp": "webp:", "jpg": "jpeg:"}[kind] + path


def size_of(path, ident):
    out = subprocess.run(ident + ["-format", "%w %h", coder(path) + "[0]"], capture_output=True, text=True, check=True).stdout
    w, h = out.split()[:2]
    return int(w), int(h)


def cut(r, out, conv=None, ident=None):
    """Cut recipe `r` (a parsed dict) to the file `out`. Returns a one-line summary."""
    if conv is None:
        conv, ident = magick_cmds()
    src = R.source_path(r)
    if not os.path.isfile(src):
        raise SystemExit(f"cut.py: source {src} is not there (make bezel-gen NAME=... makes it)")
    w0, h = size_of(src, ident)
    squeeze = float(r.get("squeeze", 1))
    w = round(w0 * squeeze)
    t0, t1, ct = int(r.get("t0", 10)), int(r.get("t1", 38)), int(r.get("ct", 10))
    floor = float(r.get("floor", 0))
    cmd = conv + [coder(src) + "[0]", "-alpha", "off"]
    if w != w0:
        cmd += ["-filter", "Lanczos", "-resize", f"{w}x{h}!"]
    raw = bytearray(subprocess.run(cmd + ["-depth", "8", "rgb:-"], capture_output=True, check=True).stdout)
    if len(raw) != w * h * 3:
        raise SystemExit(f"cut.py: ImageMagick gave {len(raw)} bytes for {w}x{h} pixels")
    mx = bytes(max(raw[i], raw[i + 1], raw[i + 2]) for i in range(0, len(raw), 3))
    alpha = bytearray(b"\xff" * (w * h))

    def ramp(m):
        t = (m - t0) / (t1 - t0)
        t = 0.0 if t < 0 else 1.0 if t > 1 else t
        t = t * t * (3 - 2 * t)
        return int(255 * (floor + (1 - floor) * t) + 0.5)

    RAMP = [ramp(m) for m in range(256)]
    for k in r["key"]:
        x0, y0, x1, y1 = R._ints(k, 4, "key")
        for y in range(max(0, y0), min(h, y1)):
            o = y * w
            for x in range(max(0, x0), min(w, x1)):
                alpha[o + x] = RAMP[mx[o + x]]
    if r["flood"]:
        seen = bytearray(w * h)
        q = deque()
        for s in r["flood"]:
            x, y = R._ints(s, 2, "flood")
            if not (0 <= x < w and 0 <= y < h):
                raise SystemExit(f"cut.py: flood {s} is outside the {w}x{h} picture")
            q.append((x, y))
            seen[y * w + x] = 1
        while q:
            x, y = q.popleft()
            i = y * w + x
            alpha[i] = RAMP[mx[i]]
            if mx[i] >= t1:
                continue
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if 0 <= nx < w and 0 <= ny < h and not seen[ny * w + nx]:
                    seen[ny * w + nx] = 1
                    q.append((nx, ny))
    close = int(r.get("close", 0))
    if close:
        # Dark things that sit among lit detail (a crowd, rock) stay solid: only open black is glass.
        m = bytes(255 if v > ct else 0 for v in mx)
        c = subprocess.run(
            conv + ["-size", f"{w}x{h}", "-depth", "8", "gray:-", "-morphology", "Close", f"Disk:{close}",
                    "-blur", "0x1.2", "-depth", "8", "gray:-"],
            input=m, capture_output=True, check=True).stdout
        for i in range(w * h):
            if c[i] > alpha[i]:
                alpha[i] = c[i]
    for z in r["below"]:
        # A crowd, a rock pile: solid from the first lit pixel of each column down.
        x0, y0, x1, y1 = R._ints(z, 4, "below")
        for x in range(max(0, x0), min(w, x1)):
            y = max(0, y0)
            while y < y1 - 1 and y + 1 < h and not (mx[y * w + x] > ct and mx[(y + 1) * w + x] > ct):
                y += 1
            for yy in range(y, min(h, y1)):
                alpha[yy * w + x] = 255
    wx, wy, ww, wh = R.window(r)
    if wx < 0 or wy < 0 or wx + ww > w or wy + wh > h:
        raise SystemExit(f"cut.py: window {wx},{wy},{ww},{wh} is outside the {w}x{h} picture")
    rad = r.get("radius", "auto")
    if rad == "auto":
        # The art's own corner: walk the diagonal from the top-left corner to black.
        d = 0
        while d < 80 and wy + d < h and wx + d < w and mx[(wy + d) * w + wx + d] > 24:
            d += 1
        rad = min(60.0, d * 3.414)
    else:
        rad = float(rad)
    cx, cy, hx, hy = wx + ww / 2, wy + wh / 2, ww / 2, wh / 2
    for y in range(max(0, wy - 1), min(h, wy + wh + 2)):
        for x in range(max(0, wx - 1), min(w, wx + ww + 2)):
            qx, qy = abs(x + 0.5 - cx) - (hx - rad), abs(y + 0.5 - cy) - (hy - rad)
            d = math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - rad
            cov = min(1.0, max(0.0, 0.5 - d))
            if cov > 0:
                i = y * w + x
                alpha[i] = int(alpha[i] * (1 - cov) + 0.5)
    pix = bytearray(w * h * 4)
    pix[0::4], pix[1::4], pix[2::4], pix[3::4] = raw[0::3], raw[1::3], raw[2::3], alpha
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    fmt = ["-quality", "92", "-define", "webp:alpha-quality=100", "-define", "webp:method=6"] if out.endswith(".webp") else []
    subprocess.run(conv + ["-size", f"{w}x{h}", "-depth", "8", "rgba:-"] + fmt + [out], input=bytes(pix), check=True)
    return f"{out} {w}x{h} window {wx},{wy},{ww},{wh} radius {rad:.0f}"


def main(argv):
    args = argv[1:]
    out = R.take(args, "--out", __doc__)
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        raise SystemExit(2)
    try:
        path, r = R.load(args[0])
    except R.RecipeError as e:
        raise SystemExit(f"cut.py: {e}")
    print(cut(r, out or R.frame_file(path, r)))


if __name__ == "__main__":
    main(sys.argv)

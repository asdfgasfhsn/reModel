#!/usr/bin/env python3
"""look-diff.py BASE_DIR NOW_DIR OUT_DIR: compare two `make look-baseline` renders.

BASE_DIR and NOW_DIR each hold a manifest.tsv and the pictures it lists
(tools/look-baseline.sh writes them). Prints, for every picture that
differs, the pixels over a threshold, the pixels that differ at all, the
largest and the mean difference; a table sorted by the games' worst
picture; and writes a contact sheet (baseline | now | difference x8) per
changed picture and an overview to OUT_DIR. Always exits 0: a review aid,
not a gate. Standard library only (pictures are decoded by png-diff.py).
"""
import importlib.util
import multiprocessing
import os
import struct
import sys
import zlib

THRESHOLD = 8  # a pixel "moved" when a channel differs by more than this
AMP = 8  # the difference panel shows the difference times this
GAP = 4

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("png_diff", os.path.join(here, "png-diff.py"))
png_diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(png_diff)


def read_manifest(d):
    rows = {}
    with open(os.path.join(d, "manifest.tsv")) as f:
        header = f.readline().rstrip("\n").split("\t")
        for line in f:
            r = dict(zip(header, line.rstrip("\n").split("\t")))
            rows[(r["game"], r["picture"])] = r
    return rows


def write_png(path, w, h, rgb):
    raw = b"".join(b"\0" + rgb[y * w * 3:(y + 1) * w * 3] for y in range(h))

    def chunk(kind, body):
        c = struct.pack(">I", len(body)) + kind + body
        return c + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(raw, 6)))
        f.write(chunk(b"IEND", b""))


def load_rgb(path):
    w, h, bpp, d = png_diff.decode(path)
    if bpp == 4:
        d = png_diff.rgb((w, h, bpp, d))
    return w, h, d


def compare(job):
    game, picture, base_path, now_path, sheet = job
    w, h, a = load_rgb(base_path)
    w2, h2, b = load_rgb(now_path)
    if (w, h) != (w2, h2):
        return dict(game=game, picture=picture, size=f"{w}x{h} -> {w2}x{h2}", over=w * h, any=w * h, max=255, mean=255.0, sheet=None)
    n = w * h
    diff = bytes(abs(x - y) for x, y in zip(a, b))
    over = anyd = top = total = 0
    amp = bytearray(len(diff))
    for i in range(n):
        d = diff[3 * i:3 * i + 3]
        m = max(d)
        if m:
            anyd += 1
            total += d[0] + d[1] + d[2]
            if m > top:
                top = m
            if m > THRESHOLD:
                over += 1
            # Any difference shows at least dimly; larger ones brighter.
            for k in range(3):
                amp[3 * i + k] = min(255, d[k] * AMP + (40 if m else 0))
    row = dict(game=game, picture=picture, size="", over=over, any=anyd, max=top, mean=total / (3 * n), sheet=None)
    if anyd:
        sw = 3 * w + 2 * GAP
        out = bytearray(b"\x30\x30\x30" * (sw * h))
        for y in range(h):
            base = y * sw * 3
            out[base:base + w * 3] = a[y * w * 3:(y + 1) * w * 3]
            o = base + (w + GAP) * 3
            out[o:o + w * 3] = b[y * w * 3:(y + 1) * w * 3]
            o = base + 2 * (w + GAP) * 3
            out[o:o + w * 3] = amp[y * w * 3:(y + 1) * w * 3]
        write_png(sheet, sw, h, bytes(out))
        row["sheet"] = sheet
        row["pix"] = (w, h, a, b, bytes(amp))
    return row


def half(w, h, d):
    """Every other pixel of every other line."""
    rows = []
    for y in range(0, h - 1, 2):
        line = d[y * w * 3:(y + 1) * w * 3]
        rows.append(b"".join(line[x * 3:x * 3 + 3] for x in range(0, w - 1, 2)))
    return w // 2, len(rows), b"".join(rows)


def overview(changed, path):
    """One picture: a row per changed picture, baseline | now | difference, half size."""
    rows = []
    for r in changed:
        w, h, a, b, amp = r["pix"]
        hw, hh, ha = half(w, h, a)
        _, _, hb = half(w, h, b)
        _, _, hd = half(w, h, amp)
        pad = b"\x30\x30\x30" * GAP
        lines = []
        for y in range(hh):
            s = slice(y * hw * 3, (y + 1) * hw * 3)
            lines.append(ha[s] + pad + hb[s] + pad + hd[s])
        rows.append((3 * hw + 2 * GAP, hh, lines))
    if not rows:
        return
    w = rows[0][0]
    out = []
    for _, _, lines in rows:
        for l in lines:
            out.append(l.ljust(w * 3, b"\x30"))
        out.extend([b"\x30" * (w * 3)] * GAP)
    write_png(path, w, len(out), b"".join(out))


def main():
    base_dir, now_dir, out_dir = sys.argv[1:4]
    base, now = read_manifest(base_dir), read_manifest(now_dir)
    os.makedirs(out_dir, exist_ok=True)
    for f in os.listdir(out_dir):
        if f.endswith(".png"):
            os.remove(os.path.join(out_dir, f))
    jobs, same, unstable, missing = [], 0, [], []
    for key, b in sorted(base.items()):
        n = now.get(key)
        if n is None:
            missing.append(f"{key[0]}/{key[1]}: not rendered now")
            continue
        if b["stable"] != "1" or n["stable"] != "1":
            unstable.append(f"{key[0]}/{key[1]}")
            continue
        if b["sha256"] == n["sha256"]:
            same += 1
            continue
        jobs.append((key[0], key[1], os.path.join(base_dir, b["file"]), os.path.join(now_dir, n["file"]),
                     os.path.join(out_dir, f"{key[0]}-{key[1]}.png")))
    for key in sorted(set(now) - set(base)):
        missing.append(f"{key[0]}/{key[1]}: not in the baseline")
    with multiprocessing.Pool(min(8, max(1, len(jobs)))) as pool:
        rows = pool.map(compare, jobs) if jobs else []
    rows.sort(key=lambda r: (-r["over"], -r["any"], r["game"], r["picture"]))
    for note in missing:
        print("note:", note)
    if unstable:
        print(f"note: {len(unstable)} pictures render differently run to run and are not compared: {' '.join(unstable)}")
    print(f"compared {same + len(rows)} pictures: {same} identical")
    if not rows:
        print("no pictures changed")
        return
    print(f"\n{'game':<10} {'picture':<8} {'moved px':>9} {'%':>6} {'differ px':>10} {'max':>4} {'mean':>7}  sheet")
    for r in rows:
        total = r["pix"][0] * r["pix"][1] if "pix" in r else 496 * 384
        print(f"{r['game']:<10} {r['picture']:<8} {r['over']:>9} {100 * r['over'] / total:>5.1f}% {r['any']:>10} {r['max']:>4} {r['mean']:>7.3f}  {r['sheet'] or r['size']}")
    games = sorted({r["game"] for r in rows})
    print(f"\n{len(rows)} pictures in {len(games)} games changed: {' '.join(games)}")
    print(f"(moved px: a channel differs by more than {THRESHOLD}; sheets are baseline | now | difference x{AMP}, with any difference at least dim)")
    big = [r for r in rows if "pix" in r][:40]
    overview(big, os.path.join(out_dir, "overview.png"))
    print(f"overview: {os.path.join(out_dir, 'overview.png')}" + (f" (the {len(big)} most changed of {len(rows)})" if len(big) < len(rows) else ""))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Colour translation tables of every game in rom/, as the game fills them.

For each game: run the CLI (coin-start script) to a few points, read the
palette RAM it leaves in RUN_DIR/GAME/vram/palette.bin and describe what the
game has put in the colour translation tables (palette RAM +0x10000; R, G, B
tables of 32 component rows x 256 luma columns, the low byte of each word):

  tile column  column 0x40 as a function of the 5-bit component: unfilled,
               identity (the palette's own value), line (a straight line from
               a floor, P at component 0), curve, other; per channel
  3D tables    column l at a mid component (c = 16) against l: ramp (a
               straight line from a floor, `p + k * c * l`), curve, other
  tile = 3D    the luma column whose 3D colours equal the tile column, if one does
  changes      whether the tables differ between the run's checkpoints (a fade)

Read-only, no ROM data leaves out/. Usage (through make):
  make colour-survey [GAMES="srallyc stcc"] [STEPS="150000000 600000000"]
"""
import argparse, os, subprocess, sys

TABLE = 0x10000


def at(pal, ch, c, l):
    return pal[TABLE + ch * 0x4000 + (c * 256 + l) * 2]


def fit(xs, ys):
    n = len(xs)
    sx, sy = sum(xs), sum(ys)
    sxx = sum(x * x for x in xs)
    sxy = sum(x * y for x, y in zip(xs, ys))
    d = n * sxx - sx * sx
    k = (n * sxy - sx * sy) / d
    p = (sy - k * sx) / n
    return p, k, max(abs(y - (p + k * x)) for x, y in zip(xs, ys))


def tile_shape(pal):
    """Per channel: unfilled / identity / line P / curve / other."""
    out = []
    for ch in range(3):
        col = [at(pal, ch, c, 0x40) for c in range(32)]
        if not any(col):
            out.append("unfilled")
            continue
        ident = [(c << 3) | (c >> 2) for c in range(32)]
        if all(abs(a - b) <= 4 for a, b in zip(col, ident)):
            out.append("identity")
            continue
        mono = all(b >= a for a, b in zip(col, col[1:]))
        p, k, err = fit(list(range(1, 32)), col[1:])
        if err <= 1.0 and k > 0 and p > 0:
            out.append(f"line {p:.0f} ({col[1]}..{col[31]}, c0={col[0]})")
        elif mono and col[31] >= 192:
            out.append(f"curve ({col[1]} {col[11]} {col[24]} {col[31]})")
        else:
            out.append(f"other ({col[1]}..{col[31]})")
    return out


def table_shape(pal, ch, c=16):
    col = [at(pal, ch, c, l) for l in range(64)]
    if not any(col):
        return "unfilled"
    xs = [l for l in range(1, 41) if col[l] < 250]
    if len(xs) >= 6:
        p, k, err = fit(xs, [col[l] for l in xs])
        if err <= 2 and k > 0:
            return f"ramp p={p:.0f}"
    if all(b >= a for a, b in zip(col[1:], col[2:])):
        return f"curve ({col[1]} {col[16]} {col[40]} {col[63]})"
    return f"other ({col[1]} {col[16]} {col[63]})"


def match_column(pal):
    """The luma column whose 3D colours equal the tile column, if one does."""
    best = None
    for l in range(1, 64):
        err = max(abs(at(pal, ch, c, l) - at(pal, ch, c, 0x40)) for ch in range(3) for c in range(1, 32))
        if best is None or err < best[1]:
            best = (l, err)
    return best


def tables(pal):
    return bytes(pal[TABLE:TABLE + 0xC000])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--remodel", required=True)
    ap.add_argument("--rom", default="rom")
    ap.add_argument("--run-dir", default=os.path.join(os.environ.get("REMODEL_SCRATCH", "out"), "run"),
                    help="where `remodel run` leaves GAME/vram (REMODEL_SCRATCH/run, else out/)")
    ap.add_argument("--games", default="")
    ap.add_argument("--steps", default="150000000 400000000 800000000")
    ap.add_argument("--capped", default="tools/capped")
    ap.add_argument("--jit", action="store_true")
    a = ap.parse_args()
    games = a.games.split()
    if not games:
        r = subprocess.run([a.capped, a.remodel, "--rom", a.rom, "scan"], capture_output=True, text=True)
        for line in r.stdout.splitlines():
            w = line.split()
            if w and w[-1] == "ok":
                games.append(w[0])
    steps = a.steps.split()
    print(f"{'game':10} {'tile column 0x40 (R | G | B)':62} {'3D rows @c16 (R)':28} tile=3D col  tables")
    for g in games:
        pals = []
        for s in steps:
            cmd = [a.capped, a.remodel, "--game", g, "--rom", a.rom, "--input", "coin-start"]
            if a.jit:
                cmd.append("--jit")
            cmd += ["run", s, "0"]
            r = subprocess.run(cmd, capture_output=True, text=True)
            p = os.path.join(a.run_dir, g, "vram", "palette.bin")
            if r.returncode != 0 or not os.path.exists(p):
                print(f"{g:10} run to {s} failed ({r.returncode}): {r.stderr.strip()[-120:]}")
                continue
            pals.append(open(p, "rb").read())
        if not pals:
            continue
        pal = pals[-1]
        ts = tile_shape(pal)
        tile = ts[0] if ts[0] == ts[1] == ts[2] else " | ".join(ts)
        m = match_column(pal)
        same = "constant" if len({tables(p) for p in pals}) == 1 else "CHANGES"
        print(f"{g:10} {tile:62} {table_shape(pal, 0):28} L{m[0]} (err {m[1]})  {same}")


if __name__ == "__main__":
    main()

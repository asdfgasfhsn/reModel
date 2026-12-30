#!/usr/bin/env python3
"""A contact sheet of frames in the player (docs/bezel-art.md, "See it in the player").

  sheet.py RECIPE            the recipe's cut frame (out/bezel-art/frames/RECIPE/)
  sheet.py --dir DIR         every PNG and WebP frame in DIR (with its .txt)

Each frame is drawn at 1440x1080 (4:3), 1920x1080 and 2560x1080, idle (the
attract mode) and in play (coin-start), by the player on a private headless
sway (tools/headless-sway: no window, its own data folder), then put in an
HTML page in out/scratch/bezel-sheet/. Needs PLAY (the remodel-play binary)
and ROM (the game's ROM set); `make bezel-sheet` sets them.
Options: --game SET (for frames not named for a set), --frames N (in play),
--idle-frames N, --sizes WxH,WxH (a size may end in /ASPECT: 2560x1080/16:9 draws
the Aspect 16:9 picture there, the others the 4:3 one), --play-input SCRIPT
(the input of the in-play shots, a script such as `coin-start,gas=0xff@2300-99999`
or a file holding one; default coin-start).
Standard library only.
"""
import html
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recipe as R

SIZES = ["1440x1080", "1920x1080", "2560x1080"]
STATES = [("idle", "", 300), ("in play", "coin-start", 3000)]


def is_set(name, remodel):
    p = subprocess.run([remodel, "bezel", "signals", name], capture_output=True, text=True)
    return p.returncode == 0


def sidecar_pictures(text):
    """The picture files a sidecar's text names: `image = NAME FILE x,y,w,h`, `wing = left|right|both FILE
    [mirror]`, `marquee = FILE` and `light_mask = FILE` (file names keep their case)."""
    named = []
    for line in text.splitlines():
        # Only a line that starts with `#` is a comment here: a `#` inside a file name is part of it.
        if line.lstrip().startswith("#"):
            continue
        key, eq, val = line.partition("=")
        if not eq:
            continue
        key, parts = key.strip().lower(), val.strip().strip('"').split()
        if key == "image" and len(parts) >= 2:
            named.append(parts[1])
        elif key == "wing" and len(parts) >= 2:
            named.append(parts[1])
        elif key in ("marquee", "light_mask", "gloss") and parts:
            named.append(parts[0])
    return named


def named_pictures(d, sidecar=None):
    """The picture files named by the sidecars in `d` (or by the one text file `sidecar`)."""
    named = set()
    for f in os.listdir(d):
        if f.lower().endswith(".txt") and sidecar in (None, f):
            with open(os.path.join(d, f), encoding="utf-8", errors="replace") as h:
                named.update(sidecar_pictures(h.read()))
    return named


def frames_of_dir(d):
    """The frames in `d`: its PNG and WebP files, except the pictures a sidecar names (those are not frames)."""
    named = {n.lower() for n in named_pictures(d)}
    return sorted(f for f in os.listdir(d) if f.lower().endswith((".png", ".webp")) and f.lower() not in named)


def files_to_stage(d, frame):
    """What goes in the data folder for one frame: the frame, its sidecar, the pictures that sidecar names, and
    any other file that is not a frame or a sidecar."""
    stem = os.path.splitext(frame)[0]
    stems = {os.path.splitext(x)[0] for x in frames_of_dir(d)}
    own = {n.lower() for n in named_pictures(d, stem + ".txt")}
    out = []
    for f in sorted(os.listdir(d)):
        st = os.path.splitext(f)[0]
        if st == stem or f.lower() in own or (st not in stems and not f.lower().endswith(".txt")):
            out.append(f)
    return out


def page(title, rows, sizes, notes):
    """The contact sheet's HTML. `rows`: (frame label, game, {(state, size): file or error text})."""
    o = ["<!DOCTYPE html><html lang=en><meta charset=utf-8>", f"<title>{html.escape(title)}</title>",
         "<style>body{background:#15171c;color:#d8dbe2;font:14px/1.4 system-ui,sans-serif;margin:1.5rem}"
         "h1{font-size:1.3rem}h2{font-size:1.05rem;margin:2rem 0 .3rem}table{border-collapse:collapse}"
         "td,th{padding:.3rem;vertical-align:top;text-align:left}th{font-weight:600;color:#9aa0ad}"
         "img{width:100%;display:block;border:1px solid #333}.sz1{width:28rem}.sz2{width:37rem}.sz3{width:49rem}"
         ".bad{color:#f08a7a}.note{color:#9aa0ad}</style>", f"<h1>{html.escape(title)}</h1>"]
    for n in notes:
        o.append(f"<p class=note>{html.escape(n)}</p>")
    for label, game, cells in rows:
        o.append(f"<h2>{html.escape(label)} <span class=note>({html.escape(game)})</span></h2><table>")
        o.append("<tr><th></th>" + "".join(f"<th>{html.escape(s)}</th>" for s in sizes) + "</tr>")
        for state, _, _ in STATES:
            o.append(f"<tr><th>{html.escape(state)}</th>")
            for i, s in enumerate(sizes):
                v = cells.get((state, s))
                if v and v.endswith(".png"):
                    o.append(f"<td class=sz{i + 1}><a href='{html.escape(v)}'><img src='{html.escape(v)}' alt=''></a></td>")
                else:
                    o.append(f"<td class='bad sz{i + 1}'>{html.escape(v or 'not made')}</td>")
            o.append("</tr>")
        o.append("</table>")
    return "\n".join(o) + "\n"


def main(argv):
    args = argv[1:]

    def opt(flag, default=None):
        v = R.take(args, flag, __doc__)
        return default if v is None else v

    game = opt("--game")
    frames = opt("--frames")
    idle = opt("--idle-frames")
    play_input = opt("--play-input")
    if play_input and os.path.isfile(play_input):
        with open(play_input) as f:
            play_input = f.read().strip()
    sizes = (opt("--sizes") or ",".join(SIZES)).split(",")
    d = opt("--dir")
    play, rom, remodel = os.environ.get("PLAY"), os.environ.get("ROM", "rom"), os.environ.get("REMODEL")
    absr = lambda p: p if not p or os.path.isabs(p) else os.path.abspath(os.path.join(R.ROOT, p))
    play, rom, remodel = absr(play), absr(rom), absr(remodel)
    if not play or not os.path.exists(play) or not remodel or not os.path.exists(remodel):
        raise SystemExit("sheet.py: PLAY and REMODEL must be built binaries (make bezel-sheet does it)")
    if not os.path.isdir(rom):
        raise SystemExit(f"sheet.py: no ROM folder {rom}")
    # What to draw: (label, game, frame dir, files to copy are the whole dir).
    jobs = []
    p_frames, p_idle = None, None
    if d:
        d = os.path.abspath(d)
        for f in frames_of_dir(d):
            stem = os.path.splitext(f)[0]
            g = stem if is_set(stem, remodel) else game
            if not g:
                print(f"sheet.py: {f} is not named for a set: pass --game SET (skipped)", file=sys.stderr)
                continue
            jobs.append((f, g, d, f))
        title = f"Frames in {d}"
    else:
        if len(args) != 1:
            raise SystemExit(__doc__)
        try:
            path, r = R.load(args[0])
        except R.RecipeError as e:
            raise SystemExit(f"sheet.py: {e}")
        fdir = R.frame_dir(path)
        fr = R.frame_file(path, r)
        if not os.path.isfile(fr):
            raise SystemExit(f"sheet.py: {fr} is not there (make bezel-cut RECIPE={args[0]} first)")
        g = game or r.get("game")
        if not g:
            raise SystemExit("sheet.py: the recipe has no game = SET and no --game was given")
        jobs.append((os.path.basename(fr), g, fdir, os.path.basename(fr)))
        p_frames, p_idle = r.get("frames"), r.get("idle_frames")
        title = f"Frame {R.stem(path)}"
    if not jobs:
        raise SystemExit("sheet.py: no frames to draw")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out = os.path.join(R.ROOT, "out", "scratch", "bezel-sheet", f"{title.split()[-1].strip('/').replace('/', '_')}-{stamp}")
    os.makedirs(out, exist_ok=True)
    play_n = int(frames or p_frames or STATES[1][2])
    idle_n = int(idle or p_idle or STATES[0][2])
    counts = {"idle": idle_n, "in play": play_n}
    rows, failures = [], 0
    for label, g, fdir, fname in jobs:
        cells = {}
        # Only this frame (and its sidecar and the pictures the sidecar names) goes in the data folder.
        stage = os.path.join(out, "stage-" + os.path.splitext(fname)[0])
        shutil.rmtree(stage, ignore_errors=True)
        os.makedirs(stage)
        stem = os.path.splitext(fname)[0]
        for f in files_to_stage(fdir, fname):
            shutil.copy(os.path.join(fdir, f), stage)
        for state, inp, _ in STATES:
            if inp and play_input:
                inp = play_input
            for s in sizes:
                px, _, aspect = s.partition("/")
                shot = f"{os.path.splitext(fname)[0]}-{state.replace(' ', '')}-{s.replace('/', '-').replace(':', '_')}.png"
                cmd = [os.path.join(R.ROOT, "tools", "headless-sway"), "-r", f"{px}@60Hz", "-t", "900", "--",
                       os.path.join(R.HERE, "shot.sh"), stage, play, rom, g, px, os.path.join(out, shot), str(counts[state])]
                if inp:
                    cmd.append(inp)
                log = os.path.join(out, shot[:-4] + ".log")
                with open(log, "w") as lf:
                    rc = subprocess.run(cmd, stdout=lf, stderr=subprocess.STDOUT,
                                        env=dict(os.environ, SHOT_ASPECT=aspect or "4:3")).returncode
                if rc == 0 and os.path.isfile(os.path.join(out, shot)):
                    cells[(state, s)] = shot
                    print(f"{label} {state} {s}: {shot}")
                else:
                    failures += 1
                    cells[(state, s)] = f"failed (exit {rc}), see {os.path.basename(log)}"
                    print(f"{label} {state} {s}: failed, see {log}", file=sys.stderr)
        shutil.rmtree(stage, ignore_errors=True)
        rows.append((label, g, cells))
    notes = [f"Drawn by the player on a headless sway, edge glow on, {idle_n} frames idle and {play_n} in play (coin-start)."]
    with open(os.path.join(out, "index.html"), "w") as f:
        f.write(page(title, rows, sizes, notes))
    print(f"contact sheet: {os.path.join(out, 'index.html')}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

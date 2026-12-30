#!/usr/bin/env python3
"""Write a frame's sidecar from its recipe, in the final syntax, then check it
(docs/bezel-art.md, "Write the sidecar").

  sidecar.py RECIPE [--game SET] [--no-check]

Each lamp and the streaks follow a real signal of the game's table when it has
one (`remodel bezel signals SET` lists them), and fall back to the controls
(`input.*`) only where it has none. The result goes beside the cut frame
(out/bezel-art/frames/RECIPE/NAME.txt) and `remodel bezel check` runs on it.
Standard library only.
"""
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recipe as R

# lamp WHAT words that name a lamp output of the game, and the control that
# stands in for it where the game's table lacks it (None: no control does).
OUTPUT_LAMPS = {
    "start": "input.start", "start2": None,
    "view1": "input.view1", "view2": "input.view2", "view3": "input.view3", "view4": "input.view4",
    "leader": None, "danger": None, "brake": None, "winner1": None, "winner2": None,
}
STEADY_DEFAULT = 0.3


def fmt(x):
    s = ("%.3f" % float(x)).rstrip("0").rstrip(".")
    return s or "0"


def game_signals(game, remodel):
    """The signals SET's table provides, or None if they cannot be asked."""
    if not game or not remodel or not os.path.exists(remodel):
        return None
    p = subprocess.run([remodel, "bezel", "signals", game], capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"sidecar.py: {p.stderr.strip() or 'remodel bezel signals failed'}")
    return set(p.stdout.split())


def steady(name, value):
    """A constant: the format has none, so a bind whose output does not move."""
    return [f"bind = {name} input.start 0 1 {fmt(value)} {fmt(value)}"]


def lamp_binds(name, what, provided):
    """The bind lines for one lamp, and a note when it had to be a stand-in."""
    w = what.split()
    word = w[0] if w else "steady"
    nums = w[1:]
    notes = []
    if word == "none":
        # The recipe's own `bind =` lines drive this lamp: nothing is generated for it.
        return [], notes
    try:
        vals = [float(v) for v in nums]
    except ValueError:
        raise R.RecipeError(f"lamp {name}: '{what}': numbers wanted after {word}")
    if word == "steady":
        return steady(name, vals[0] if vals else 0.5), notes
    default = [0.3, 1.0] if word in ("start", "playing") else [0.12, 1.0]
    lo, hi = (vals + default[len(vals):])[:2]
    if word in OUTPUT_LAMPS:
        sig = "lamp." + word
        has = bool(provided) and sig in provided
        ctl = OUTPUT_LAMPS[word]
        out = []
        if has:
            out.append(f"bind = {name} {sig}")
        if ctl:
            out.append(f"bind = {name} {ctl} 0 1 {fmt(lo)} {fmt(hi)} smooth {80 if word == 'start' else 60}")
            if not has:
                notes.append(f"{name}: {sig} is not in the game's table: the control {ctl} stands in")
        elif not has:
            out += steady(name, STEADY_DEFAULT)
            notes.append(f"{name}: the game has no {sig} and no control stands for it: a steady {STEADY_DEFAULT}")
        return out, notes
    if word == "playing":
        out = []
        if provided and "game.playing" in provided:
            out.append(f"bind = {name} game.playing 0 1 {fmt(lo)} {fmt(hi)} smooth 200")
        out.append(f"bind = {name} input.start 0 1 {fmt(lo)} {fmt(hi)} smooth 80")
        if not (provided and "game.playing" in provided):
            notes.append(f"{name}: game.playing is not in the game's table: the start button stands in")
        return out, notes
    raise R.RecipeError(f"lamp {name}: unknown WHAT '{word}' (steady N, none, playing, or one of {', '.join(OUTPUT_LAMPS)})")


def leading_comments(text):
    out = []
    for line in text.splitlines():
        if not line.strip():
            continue
        if not line.startswith("#"):
            break
        if "Recipe for tools/bezel-art" in line or line.startswith("# lamp ="):
            continue
        out.append(line)
    return out


def generate(r, provided, comments=(), source_name="the recipe"):
    """The sidecar's text and the notes about stand-ins, from the parsed recipe."""
    notes = []
    L = list(comments)
    L.append(f"# Written from {source_name} by tools/bezel-art/sidecar.py: change the recipe, not this file.")
    if r.get("stretch"):
        L.append(f"stretch = {r['stretch']}")
    # With glass (key, flood, below) the see-through areas can join the window's in the alpha, and the
    # player would take the whole joined area for the window: say where it is. Without glass the alpha is clear.
    glass = bool(r["key"] or r["flood"] or r["below"])
    if r.get("window_in_sidecar", "yes" if glass else "no").lower() in ("yes", "true", "on"):
        x, y, w, h = R.window(r)
        L.append(f"window = {x},{y},{w},{h}")
    for k in ("lighting", "wide", "marquee", "light_mask", "gloss"):
        if r.get(k):
            L.append(f"{k} = {r[k]}")
    layers = list(r["layer"])
    if r.get("streaks") and "streaks" not in layers:
        layers.append("streaks")
    L += [f"layer = {v}" for v in layers]
    L += [f"keep = {v}" for v in r["keep"]]
    L += [f"wing = {v}" for v in r["wing"]]
    L += [f"extend = {v}" for v in r["extend"]]
    if r.get("extend_max"):
        L.append(f"extend_max = {r['extend_max']}")
    if r["lamp"]:
        L.append("# Lamps: x,y,w,h in the art's pixels.")
    for v in r["lamp"]:
        p = v.split()
        L.append(f"lamp = {p[0]} {p[1]} {p[2]}")
    binds = []
    s = r.get("streaks")
    if s:
        w = s.split()
        if w[0] == "speed":
            if provided and "game.speed" in provided:
                binds.append("bind = streaks game.speed 0.1 0.9 0.1 1 smooth 250")
            else:
                notes.append("streaks: the game has no game.speed: the accelerator input stands in")
            binds.append("bind = streaks input.gas 0 1 0.1 1 smooth 350")
        elif w[0] == "gas":
            binds.append("bind = streaks input.gas 0 1 0.1 1 smooth 350")
        elif w[0] == "steady":
            binds += steady("streaks", w[1] if len(w) > 1 else 0.35)
        else:
            raise R.RecipeError(f"streaks: speed, gas or steady N, not '{s}'")
    s = r.get("spill")
    if s:
        w = s.split()
        if w[0] == "steady":
            binds += steady("spill", w[1] if len(w) > 1 else 0.8)
        elif w[0] in ("time_low", "playing"):
            sig = "game." + w[0]
            if provided and sig in provided:
                binds.append(f"bind = spill {sig} 0 1 0 0.3 smooth 400 add")
            else:
                notes.append(f"spill: {sig} is not in the game's table: no spill bind")
        else:
            raise R.RecipeError(f"spill: steady N, time_low or playing, not '{s}'")
    for v in r["lamp"]:
        p = v.split()
        b, n = lamp_binds(p[0], " ".join(p[3:]), provided)
        binds += b
        notes += n
    binds += [f"bind = {v}" for v in r["bind"]]
    if binds:
        L.append("# Binds: the game's own signal first, the controls where it has none.")
        L += binds
    return "\n".join(L) + "\n", notes


def run(recipe_arg, game=None, check=True):
    path, r = R.load(recipe_arg)
    game = game or r.get("game")
    remodel = os.environ.get("REMODEL")
    if remodel and not os.path.isabs(remodel):
        remodel = os.path.join(R.ROOT, remodel) if os.path.exists(os.path.join(R.ROOT, remodel)) else os.path.abspath(remodel)
    provided = game_signals(game, remodel)
    if provided is None:
        print("sidecar.py: no game table asked (no game, or REMODEL is not set): the controls are used for every bind", file=sys.stderr)
    with open(path) as f:
        comments = leading_comments(f.read())
    text, notes = generate(r, provided, comments, os.path.basename(path))
    frame = R.frame_file(path, r)
    out = os.path.splitext(frame)[0] + ".txt"
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w") as f:
        f.write(text)
    print(f"{out}: {len(r['lamp'])} lamps, {sum(1 for l in text.splitlines() if l.startswith('bind'))} binds")
    for n in notes:
        print(f"  note: {n}")
    sys.stdout.flush()
    if not check:
        return 0
    if not remodel or not os.path.exists(remodel):
        print("sidecar.py: remodel is not built (REMODEL), so the check is skipped", file=sys.stderr)
        return 0
    target = frame if os.path.exists(frame) else out
    cmd = [remodel, "bezel", "check", target] + (["--game", game] if game else [])
    return subprocess.run(cmd).returncode


def main(argv):
    args = argv[1:]
    check = True
    game = R.take(args, "--game", __doc__)
    if "--no-check" in args:
        args.remove("--no-check")
        check = False
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        raise SystemExit(2)
    try:
        sys.exit(run(args[0], game, check))
    except R.RecipeError as e:
        raise SystemExit(f"sidecar.py: {e}")


if __name__ == "__main__":
    main(sys.argv)

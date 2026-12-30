"""Frame recipes: one small `key = value` file per frame (docs/bezel-art.md).

Standard library only. `parse(text)` gives a Recipe; `load(name_or_path)`
finds the file; the folders are the ones the make targets use.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
RECIPES = os.path.join(HERE, "recipes")
PROMPTS = os.path.join(HERE, "prompts")
# Everything made is under out/bezel-art/ (git-ignored): gen/ the generated
# images, frames/RECIPE/ each cut frame with its sidecar, sheets/ the contact sheets.
ART = os.environ.get("BEZEL_ART_DIR") or os.path.join(ROOT, "out", "bezel-art")

# Keys that may repeat, and the keys a recipe may have at all.
REPEATED = {"key", "flood", "below", "lamp", "bind", "layer", "keep", "wing", "extend"}
CUT_KEYS = {"source", "window", "squeeze", "radius", "t0", "t1", "floor", "ct", "close", "key", "flood", "below"}
# Sidecar lines written as they are (values are checked by `remodel bezel check`).
PASS_KEYS = {"stretch", "lighting", "wide", "wing", "marquee", "light_mask", "gloss", "keep", "layer", "bind", "extend", "extend_max"}
OTHER_KEYS = {"game", "name", "note", "streaks", "spill", "lamp", "frames", "idle_frames", "window_in_sidecar"}
KEYS = CUT_KEYS | PASS_KEYS | OTHER_KEYS


class RecipeError(Exception):
    pass


def _ints(v, n, what):
    parts = [p.strip() for p in v.split(",")]
    try:
        nums = [int(p) for p in parts]
    except ValueError:
        raise RecipeError(f"{what}: want {n} whole numbers with commas, not '{v}'")
    if len(nums) != n:
        raise RecipeError(f"{what}: want {n} whole numbers with commas, not '{v}'")
    return nums


def parse(text, where="recipe"):
    """Read a recipe's text. `#` starts a comment, except the colour of a
    `lamp` line. Returns a dict: single keys as strings, repeated keys as lists."""
    r = {k: [] for k in REPEATED}
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if "=" not in line:
            raise RecipeError(f"{where}:{n}: not key = value: {line}")
        k, v = (s.strip() for s in line.split("=", 1))
        k = k.lower()
        if k == "lamp":
            # NAME x,y,w,h COLOUR [WHAT]: the colour keeps its #; a later # starts a comment.
            toks = v.split()
            for i in range(3, len(toks)):
                if toks[i].startswith("#"):
                    toks = toks[:i]
                    break
            v = " ".join(toks)
        elif "#" in v:
            v = v.split("#", 1)[0].strip()
        if k not in KEYS:
            raise RecipeError(f"{where}:{n}: unknown key {k}")
        if k in REPEATED:
            r[k].append(v)
        else:
            if k in r:
                raise RecipeError(f"{where}:{n}: {k} given twice")
            r[k] = v
    check(r, where)
    return r


def check(r, where="recipe"):
    """Validate what a recipe says: raises RecipeError."""
    if "source" not in r:
        raise RecipeError(f"{where}: source = IMAGE is required")
    if "window" not in r:
        raise RecipeError(f"{where}: window = x,y,w,h is required")
    x, y, w, h = _ints(r["window"], 4, f"{where}: window")
    if w <= 0 or h <= 0:
        raise RecipeError(f"{where}: window: width and height must be above 0")
    for k in ("key", "flood", "below"):
        for v in r[k]:
            _ints(v, {"key": 4, "below": 4, "flood": 2}[k], f"{where}: {k}")
    for k, lo, hi in (("t0", 0, 255), ("t1", 0, 255), ("ct", 0, 255), ("close", 0, 100)):
        if k in r:
            try:
                v = int(r[k])
            except ValueError:
                raise RecipeError(f"{where}: {k} wants a whole number")
            if not lo <= v <= hi:
                raise RecipeError(f"{where}: {k} must be {lo} to {hi}")
    if int(r.get("t1", 38)) <= int(r.get("t0", 10)):
        raise RecipeError(f"{where}: t1 must be above t0")
    for k in ("squeeze", "radius", "floor"):
        if k in r and r[k] != "auto":
            try:
                float(r[k])
            except ValueError:
                raise RecipeError(f"{where}: {k} wants a number")
    if float(r.get("squeeze", 1)) <= 0:
        raise RecipeError(f"{where}: squeeze must be above 0")
    names = set()
    for v in r["lamp"]:
        p = v.split()
        if len(p) < 3:
            raise RecipeError(f"{where}: lamp = NAME x,y,w,h #colour [WHAT]: '{v}'")
        _ints(p[1], 4, f"{where}: lamp {p[0]}")
        if p[0] in names:
            raise RecipeError(f"{where}: lamp {p[0]} twice")
        names.add(p[0])


def window(r):
    return _ints(r["window"], 4, "window")


def default_name(r, path):
    return r.get("name") or r.get("game") or os.path.splitext(os.path.basename(path))[0]


def find(name_or_path):
    """The recipe file for NAME (tools/bezel-art/recipes/NAME.recipe) or a path."""
    if os.path.isfile(name_or_path):
        return os.path.abspath(name_or_path)
    p = os.path.join(RECIPES, name_or_path + ".recipe")
    if os.path.isfile(p):
        return p
    raise RecipeError(f"no recipe {name_or_path} (looked for it as a file and as {p})")


def load(name_or_path):
    path = find(name_or_path)
    with open(path) as f:
        return path, parse(f.read(), os.path.basename(path))


MAX_BYTES = 64 * 1024 * 1024  # the most any answer, download or image is read as


def sniff(head):
    """The image type ("png", "webp" or "jpg") of a file starting with `head`, from its
    magic bytes, else None: the one thing every tool here goes by, never a file name."""
    if head[:8] == b"\x89PNG\r\n\x1a\n":
        return "png"
    if head[:4] == b"RIFF" and head[8:12] == b"WEBP":
        return "webp"
    if head[:3] == b"\xff\xd8\xff":
        return "jpg"
    return None


def take(args, flag, usage):
    """Remove `flag VALUE` from `args` and return VALUE (None if the flag is not there);
    a flag with no value is a usage error (exit 2, `usage` printed), not an IndexError."""
    if flag not in args:
        return None
    i = args.index(flag)
    if i + 1 >= len(args) or args[i + 1].startswith("--"):
        print(f"{flag} wants a value\n\n{usage}", file=sys.stderr)
        raise SystemExit(2)
    v = args[i + 1]
    del args[i:i + 2]
    return v


def source_path(r):
    s = r["source"]
    return s if os.path.isabs(s) else os.path.join(ART, s)


def stem(path):
    return os.path.splitext(os.path.basename(path))[0]


def frame_dir(path):
    """Where a recipe's frame and sidecar go: out/bezel-art/frames/RECIPE/."""
    return os.path.join(ART, "frames", stem(path))


def frame_file(path, r):
    return os.path.join(frame_dir(path), default_name(r, path) + ".webp")

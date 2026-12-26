#!/usr/bin/env python3
"""poster-record.py : writes ../PROMPTS.md, the prompt of every kept picture word for word (posters.json, bezels.json and the
style texts in poster-gen.py), and the table of one-line ideas between the `ideas` marks in ../POSTERS.md."""
import importlib.util, json, os, re
H = os.path.dirname(os.path.abspath(__file__)); R = os.path.join(H, "..")
spec = importlib.util.spec_from_file_location("poster_gen", os.path.join(H, "poster-gen.py")); G = importlib.util.module_from_spec(spec); spec.loader.exec_module(G)
P = json.load(open(os.path.join(R, "posters.json")))["games"]; B = json.load(open(os.path.join(R, "bezels.json")))["kinds"]
KINDS = ("racing", "fighting", "shooting", "sports")
tries = lambda e: f"{e['tries']} {'try' if e['tries'] == 1 else 'tries'}"
o = ["# Poster and bezel prompts", "",
     "Written by `make poster-record` from `posters.json` and `bezels.json`: do not edit by hand. How to write a new one is in",
     "[POSTERS.md](POSTERS.md). Every picture was one call:", "",
     "> Generate an image: SUBJECT STYLE Save it as NAME.png in the current directory. Reply with the file path only.", "",
     "SUBJECT is the picture's own text below; STYLE is its look's style text with the picture's slots filled in.",
     "`make poster-print LOOK=default ID=daytona` prints any of them whole.", ""]
for look, name in (("default", "Default look"), ("ink", "Three inks look")):
    o += [f"## {name}", "", "Style:", "", "> " + G.STYLE[look].strip(), ""]
    if look == "default":
        o += ["The first posters were made before the bottom edge became a slot, with `" + G.FIRST[1] + "` in place of `" + G.FIRST[0] + "`; they are marked \"first wording\".", ""]
    for k in KINDS:
        for gid, g in P.items():
            e = g.get(look)
            if g["kind"] != k or not e: continue
            o += [f"### `{gid}.webp` ({g['title']}), {tries(e)}", "", f"Idea: {e['idea']}.", "", "Subject:", "", "> " + e["subject"], ""]
            if look == "default": o += ["Edge: " + ("first wording" if e.get("wording") == "first" else f"`{e['edge']}`"), ""]
            else: o += [f"Paper `{e['paper']}`; inks `{e['a']}` and `{e['b']}`; bare fifth `{e['where']}`. Behind:", "", "> " + e["behind"], ""]
o += ["## Ink bezels", "", "Style (no subject; five slots):", "", "> " + G.STYLE["bezel"], ""]
for k, e in B.items():
    o += [f"### `{'plain' if k == 'plain' else 'kind-' + k}.webp`, {tries(e)}", "", f"Scene: `{e['scene']}`. Paper `{e['paper']}`; inks `{e['a']}` and `{e['b']}`. Window as measured `{e['window']}`; feather {e['feather']} px. Round the opening:", "", "> " + e["round"], ""]
open(os.path.join(R, "PROMPTS.md"), "w").write("\n".join(o))
t = ["| Set | Title | Kind | Default look | Three inks |", "|---|---|---|---|---|"]
for k in KINDS:
    t += [f"| `{gid}` | {g['title']} | {k} | {g.get('default', {}).get('idea', '')} | {g.get('ink', {}).get('idea', '')} |" for gid, g in P.items() if g["kind"] == k]
p = os.path.join(R, "POSTERS.md")
if os.path.exists(p):
    s = open(p).read(); a, b = "<!-- ideas:begin -->", "<!-- ideas:end -->"
    if a in s and b in s:
        open(p, "w").write(s[:s.index(a) + len(a)] + "\n" + "\n".join(t) + "\n" + s[s.index(b):])
print("PROMPTS.md:", sum(1 for g in P.values() for l in ("default", "ink") if l in g), "posters,", len(B), "bezels")

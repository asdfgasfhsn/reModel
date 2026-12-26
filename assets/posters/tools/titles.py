#!/usr/bin/env python3
"""titles.py : writes ../titles.json, what the launcher needs to set each title, from posters.json (title, kind, line breaks,
accent, where the ink poster's bare fifth is) and the finished ink posters (the paper's colour, measured in the title's strip).
Fails if an ink title's contrast against its paper is under 4.5:1, or an accent's against black under 3:1."""
import json, os, subprocess, sys
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
INK = os.path.join(R, "..", "looks", "three-inks", "posters")
P = json.load(open(os.path.join(R, "posters.json")))["games"]
def lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]; c = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
def cr(a, b):
    x, y = sorted((lum(a), lum(b)), reverse=True); return (x + 0.05) / (y + 0.05)
def paper(g, where):
    p = os.path.join(INK, g + ".webp")
    if not os.path.exists(p): return None
    y = 24 if where == "top" else 840
    return "#" + subprocess.run(["magick", p, "-crop", f"480x36+60+{y}", "-resize", "1x1", "-format", "%[hex:p{0,0}]", "info:"], capture_output=True, text=True).stdout.strip()[:6].lower()
CREAM = "#f3e1b5"  # the ink titles' colour; a game's "ink_title" in posters.json replaces it where cream does not suit the paper
T = {"note": "Titles are set by the launcher as text over the art, never drawn into it. One cut of Saira per kind of game for the default look, one for the ink look (fonts/, SIL OFL 1.1). "
             "Sizes are fitted: the widest line fills `fit` of the poster's width, capped at `max_height` (of the width) for the whole block.",
     "cuts": {"racing": {"file": "Saira-Racing.ttf", "family": "Saira Racing", "is": "Saira Expanded ExtraBold (width 125, weight 800)", "tracking": "-0.01em"},
              "fighting": {"file": "Saira-Fighting.ttf", "family": "Saira Fighting", "is": "Saira Condensed Black (width 75, weight 900)", "tracking": "0"},
              "shooting": {"file": "Saira-Shooting.ttf", "family": "Saira Shooting", "is": "Saira SemiCondensed SemiBold (width 87.5, weight 600)", "tracking": "0.04em"},
              "sports": {"file": "Saira-Sports.ttf", "family": "Saira Sports", "is": "Saira Bold (width 100, weight 700)", "tracking": "0"},
              "ink": {"file": "Saira-Ink.ttf", "family": "Saira Ink", "is": "Saira ExtraCondensed ExtraBold (width 62.5, weight 800)", "tracking": "0.01em"}},
     "default": {"place": "bottom left of the black band (the poster's bottom 24%), margins 6% of the width; a bar 14% wide and 1.4% high in the game's accent above the text",
                 "colour": "#f4f6fa", "case": "sentence", "fit": 0.86, "max_height": 0.27, "line_height": 0.94},
     "ink": {"place": "the bare fifth of the paper, top or bottom as each game says, left, margins 7% of the width", "case": "upper", "fit": 0.8, "max_height": 0.2, "line_height": 0.9},
     "games": {}}
bad = []
for gid, g in P.items():
    where = g.get("ink", {}).get("where", "bottom"); col = g.get("ink_title", CREAM); pp = paper(gid, where)
    T["games"][gid] = {"title": g["title"], "kind": g["kind"], "lines": g["lines"], "accent": g["accent"],
                       "ink": {"where": where, "lines": g["lines"], "colour": col, "paper": pp}}
    if pp and cr(col, pp) < 4.5: bad.append((gid, round(cr(col, pp), 2)))
    if cr(g["accent"], "#000000") < 3: bad.append((gid, "accent"))
open(os.path.join(R, "titles.json"), "w").write(json.dumps(T, indent=1, ensure_ascii=False) + "\n")
with open(os.path.join(INK, "titles.txt"), "w") as out:
    out.write("# Written by `make poster-titles` from assets/posters/posters.json: do not edit by hand.\n")
    for gid, g in T["games"].items():
        i = g["ink"]
        out.write(f'{gid} = where:{i["where"]} colour:{i["colour"]} paper:{i["paper"]} lines:"{"|".join(i["lines"])}"\n')
print(len(T["games"]), "games;", "contrast failures:", bad or "none")
sys.exit(1 if bad else 0)

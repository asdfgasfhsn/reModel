#!/usr/bin/env python3
"""poster-gen.py LOOK ID...      make a picture for each ID with the Codex CLI. LOOK is default or ink (ID is a game in
                               posters.json) or bezel (ID is a kind in bezels.json)
poster-gen.py --print LOOK ID  print the prompt and make nothing
poster-gen.py --keep LOOK ID N keep try N: copy it to WORK/keep/LOOK/ID.png and note the number of tries in the json

The prompt is the entry's slots inside the look's fixed style text (below; POSTERS.md explains both). Each run of an ID
is a new try: WORK/gen/LOOK-ID/tryN.png with its prompt beside it in tryN.txt. Several IDs run at once, one image call
each. WORK is $POSTER_WORK, or out/posters in the repository. Only the prompt is sent, to whatever the Codex CLI is set up
to use. Standard library only."""
import json, os, shutil, subprocess, sys
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
WORK = os.environ.get("POSTER_WORK") or os.path.join(R, "..", "..", "out", "posters")
NO = (" Absolutely no text, letters, numbers, logos, brand marks, sponsor decals, signage or stickers anywhere, and no recognisable characters. "
      "Original generic design, not based on any existing game, character, cabinet, flyer, poster, film, product or artist.")
STYLE = {
 "default": (" Portrait 2:3 poster, 1024x1536. Style: a flat-shaded low-polygon 3D scene in the manner of mid-1990s arcade hardware: crisp facets, clean saturated colours, no outlines, no film grain. "
             "One main subject, large, caught in a moment of action, in the upper three quarters of the picture. The scene has no hard bottom edge: toward the bottom quarter {edge}, thinning out into pure black, "
             "where a cyan neon wireframe grid floor runs back to a horizon line; the bottom quarter holds nothing else and is kept clear for a title to be added later." + NO),
 "ink": (" Portrait 2:3 poster, 1024x1536. Style: a rich hand-pulled screenprint poster on dark paper. The paper is {paper} and shows wherever nothing is printed; only two inks are printed on it: {a} and {b}; where the two inks overprint they make a third, darker tone. "
         "Light and volume come from halftone dots and hatched line shading in those inks, never from smooth gradients; visible ink texture and a slight misregistration at the edges of shapes. "
         "Three depths: the one bold main shape described above, which must still read in a glance and as a thumbnail 50 pixels wide; behind it a second, quieter read in halftone and thin line: {behind}; and a few small crisp details in the foreground. "
         "Rewarding to look at closely, but not cluttered: the main shape stays dominant and the palette stays strictly limited. The {where} fifth of the poster is plain bare paper with nothing printed on it, kept clear for a title to be added later." + NO),
 "bezel": ("Wide 16:9 image, 1672x941: {scene}, drawn as a rich hand-pulled screenprint on dark paper. In the upper middle is the screen opening: a 4:3 rectangle with slightly rounded corners, exactly 54 percent of the image width and 72 percent of the image height (903 by 677 pixels: its width is 1.33 times its height, it is not a widescreen), "
           "horizontally centred, its top edge 5 percent below the image top; it is filled with plain flat pure black and is completely empty. {round} "
           "The paper is {paper} and shows wherever nothing is printed; only two inks are printed on it: {a} and {b}; where they overprint they make a third, darker tone. Depth and detail come from halftone dots and hatched line shading, with a little ink texture and misregistration; "
           "the scene has a foreground, a middle and a background, the background only in faint halftone. The print is low in contrast and mostly dark, so that it stays quiet beside a bright picture in the opening: no large light areas, and the halftone fades out to bare paper toward the image's left and right edges, whose outer tenth is plain bare paper. "
           "Every lamp and button is drawn switched off: a plain dark disc inside a thin ring of ink." + NO +
           " Seen perfectly straight on, flat, symmetrical, no perspective, filling the whole image edge to edge.")}
SLOTS = {"default": ("edge",), "ink": ("paper", "a", "b", "behind", "where"), "bezel": ("scene", "round", "paper", "a", "b")}
# The default look's bottom edge before it became a slot; entries made with it carry "wording": "first".
FIRST = ("{edge}, thinning out into pure black", "its ground breaks apart into loose facets and fades into pure black")


def data(look):
    return os.path.join(R, "bezels.json" if look == "bezel" else "posters.json")


def entry(d, look, i):
    return d["kinds"][i] if look == "bezel" else d["games"][i][look]


def prompt(look, i, name):
    e = entry(json.load(open(data(look))), look, i)
    style = STYLE[look].replace(*FIRST) if e.get("wording") == "first" else STYLE[look].format(**{k: e[k] for k in SLOTS[look]})
    return f"Generate an image: {e.get('subject', '')}{style} Save it as {name}.png in the current directory. Reply with the file path only."


def main(a):
    if a[:1] == ["--print"] and len(a) == 3:
        print(prompt(a[1], a[2], "poster")); return 0
    if a[:1] == ["--keep"] and len(a) == 4:
        look, i, n = a[1], a[2], int(a[3])
        d = os.path.join(WORK, "gen", f"{look}-{i}")
        os.makedirs(os.path.join(WORK, "keep", look), exist_ok=True)
        shutil.copy(os.path.join(d, f"try{n}.png"), os.path.join(WORK, "keep", look, i + ".png"))
        j = json.load(open(data(look)))
        entry(j, look, i)["tries"] = len([f for f in os.listdir(d) if f.startswith("try") and f.endswith(".png")])
        open(data(look), "w").write(json.dumps(j, indent=1, ensure_ascii=False) + "\n"); return 0
    if len(a) < 2 or a[0] not in STYLE:
        print(__doc__); return 2
    look, procs = a[0], []
    for i in a[1:]:
        d = os.path.join(WORK, "gen", f"{look}-{i}"); os.makedirs(d, exist_ok=True)
        n = 1 + max([int(f[3:-4]) for f in os.listdir(d) if f.startswith("try") and f.endswith(".png")] or [0])
        p = prompt(look, i, f"try{n}"); open(os.path.join(d, f"try{n}.txt"), "w").write(p + "\n")
        # stdin must be closed, or codex waits on it for ever
        procs.append((i, n, d, subprocess.Popen(["codex", "exec", "--skip-git-repo-check", "-s", "workspace-write", p], cwd=d, stdin=subprocess.DEVNULL,
                                                stdout=open(os.path.join(d, f"try{n}.log"), "w"), stderr=subprocess.STDOUT)))
    bad = 0
    for i, n, d, p in procs:
        try:
            p.wait(timeout=560)
        except subprocess.TimeoutExpired:
            p.kill()
        ok = os.path.exists(os.path.join(d, f"try{n}.png")); bad += not ok
        print(f"{look} {i} try {n}: " + (os.path.join(d, f"try{n}.png") if ok else "no picture, see " + os.path.join(d, f"try{n}.log")))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

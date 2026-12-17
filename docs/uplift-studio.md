# The uplift studio

Tooling, usable by agents and by people, for restyling a game's art through
texture packs ([texture-packs.md](texture-packs.md)). Nothing in it is
specific to one game: it works on what every game's renderer already has
(captured frames, texture keys, tile keys, the pack format). The first
target is a showcase restyle of one Top Skater course, its UI tiles and its
characters; the studio is built so the next game starts from the same
commands.

## The problem

A game has thousands of small textures (32-256 px), and many are pieces of
a larger picture: one ramp face, half a billboard, a skater's UV layout.
Whoever restyles them, an artist or an agent, has to know **which texture
is where on screen** and **which ones belong together**, or the halves of a
billboard come back in two styles. The names in a dump (`tex_<hash>_WxH`)
say neither.

## Workflow

1. **Concept.** One page: the style sheet (palette, materials, mood, what
   stays recognisable, what must not change such as readability of signs
   and the HUD) and a few reference images. Written by hand or drafted by an
   agent; the point is that every later step reads the same sheet.
2. **Map.** `make texmap` (built): captured frames of the scene drawn with
   an ID image, an inventory and groups ([texture-packs.md](texture-packs.md),
   "Texture map"). Answers where, how big and what goes together.
3. **Select.** From the inventory pick what the showcase restyles:
   biggest coverage in the chosen frames first, then the rest of each
   group (a group is restyled as a unit). The selection is a list in the
   project, each entry with a status.
4. **Restyle.** For each selected texture (or group) produce a replacement
   PNG under the same name: by hand, by an image model (Codex CLI image
   generation), or by the upscaler (`make upscale-textures`) for a faithful
   upscale as the base. Each image records its provenance.
5. **Check.** `make pack-lint` for the format; `make pack-check` and
   `tile-check` for how the pack draws on the GPU and in software; a before
   and after of the same frames (the texmap frames drawn with and without
   the pack) to compare in the viewer.
6. **Show.** The pack in the player, a poster set, a short capture.
   Approved images become the pack that ships.

## Workspace on disk

Everything of a project lives under `out/<game>/studio/<project>/` (git
ignored: it is ROM-derived). `remodel studio init` makes it:

```
studio/<project>/
  project.txt         name, game, created (key, tab, value)
  style.md            the style sheet (step 1)
  selection.tsv       name, kind, group, surface, pixels, category, reason (step 3)
  recipes.txt         recipes of the local style processor (below)
  briefs/             briefs for the batch generator (below)
  status/status.txt   one line per drafted image: name, tool, prompt file, date
  status/approved.tsv name, hash, date of each approved file (`approve` writes it; the `stale` gate reads it)
  status/checked.tsv  the same for drafts that passed `asset check`
  gates.txt           limit overrides, each with a reason (below, "Gates")
  reports/            what `pack check` writes: DATE-VERSION/report.json, gates.tsv, report.md
  prompts/            the prompt or parameters behind each generated image
  original/           copies of the textures as dumped (tex_*.png, tile_*.png)
  draft/              replacements not yet approved (same names)
  pack/               the pack proper: pack.txt, approved images, index.txt
  map/                what `make texmap` wrote (a link to it, or a copy), or a folder of
                      several, one per run: `map/course/`, `map/chars/` (below)
  regions/NAME/       2D region overrides: region.txt, original.png, notes.txt, replacement.png
  work/               the runner's per-job folders, typeset images (scratch)
  compare/            before and after sheets
```

The status of an image is where it is: `original` (selected, no image),
`drafted` (an image in `draft/`), `approved` (copied into `pack/`). It is
never stored a second time, so nothing falls out of step; `status/status.txt`
only says how a draft was made. The files are plain text so an agent edits
them with ordinary tools and a person with an editor. `selection.tsv`'s
`category` is the material a recipe is chosen by (`ash-shirt`, `ground`, ...)
and `reason` says why the row is there. `make texmap` writes `map/` (default
`out/<game>/texmap`; `init --map` links it).

## How agents use it

Everything is a command with a text output.

- `remodel texmap CAPTURE OUT` (`make texmap`): `inventory.tsv` and
  `groups.tsv` rank and cluster; `texmap.json` holds the same plus every
  frame's per-texture box, polygons and visible texel box; per frame
  `FRAME.tsv`.
- To find "the texture at pixel (x, y) of frame F": read
  `frames/F-ids.png` (RGB = `r + 256 g + 65536 b`, a few lines of code in
  any language) and look the ID up in `ids.tsv`; `frames/F-uv.png` gives the
  position inside the texture.
- To look: `frames/F-contact.png` is one image with the frame and the
  textures it uses, labelled with IDs, which a vision model can read in a
  single view; `textures/NAME.png` are the originals under their pack
  names.
- To produce: write a PNG of any size under the original's name; `make
  pack-lint PACK=...` says whether it is valid.

The studio commands (below) are the same kind: text or TSV in and out.

## How people use it

Phase 1: the static viewer `index.html` in the map directory (one file,
opens from `file://`): hover a pixel for its texture and where in it the
pixel is, click for its group, a gallery of every texture ranked by
coverage. Later: the same page next to a live player.

## The studio commands

`remodel studio SUB PROJECT [options]`, one `make studio-SUB` target each
(`STUDIO=` the project directory, `STUDIO_ARGS=` the options); `remodel
studio` lists them. All are non-interactive, print short text or TSV, and
need no ROM except `compare`, which runs the game. They are strict and
scriptable (below, "Strict, with answers").

| command | what |
|---|---|
| `init` | the folders and files above; `--map DIR` links (or `--copy-map` copies) a texmap output; `--map` more than once (`--map course=DIR --map chars=DIR2`) makes `map/` a folder of them; `--capture-dir DIR` records the capture directory `region-capture` reads |
| `region` | what a frame's region draws: textures and tile cells (TSV), from the ID and position images (`--map NAME` with several maps) |
| `region-capture` | cut a 2D region override out of a captured frame's tile maps (below, "Regions") |
| `regions` | the project's regions and which have a replacement (`--tsv`) |
| `select` | add rows by `--key` (name, hash or ID), `--group`, `--surface`, `--frame F --region X,Y,W,H`, `--all`, with `--category` and `--reason`; copies the originals |
| `status` | counts by category, what has no draft, strays, images with no record; `--tsv` for rows; `--strict` exits 1 unless every selected row is approved |
| `approve` | copy drafts into `pack/` (`--drafted`, a group, a category, names; `--undo`; an approved image that differs from its draft is replaced only with `--replace`); records each file's hash in `status/approved.tsv` for the `stale` gate (below, "Gates") |
| `import` | bring in images made elsewhere with a `--tool` record |
| `pack` | write `pack.txt` and `index.txt` from `pack/`, run pack-lint |
| `draft` | the batch generator runner (below) |
| `style` | the local style processor (below) |
| `artworks` | the artworks (surface keys) of the project's maps with their colourings, ramps and `art_` images (below, "Artworks") |
| `bake` | the colourings of an `art_` image, written as `tex_` images through the colour ramps, or left to be drawn as it is (below, "Artworks") |
| `variants` | one restyled image for every key of its surface, tinted per key by one ratio (the older step; `bake` replaces it where the catalogue has ramps) |
| `text` | text to tiles (below) |
| `seam` | the seam check (below); the `seam` gate runs the same test |
| `sharing` | who shares which texture, by palette and owner, and whether the pack draws each owner consistently (below, "Sharing and owners"); no ROM, no GPU, answers with its own data under `--json` |
| `compare` | before and after sheets (below) |

**Several maps.** A project may hold more than one texture map: a course
run and a character-select run, say (`init --map a=DIR --map b=DIR`, or
folders and links in `map/`, each holding an `inventory.tsv`). `select`,
`import`, `status` and the rest see the textures of all of them (a name in
several is listed once, from the first map in name order, and its original
copied from whichever map has it). IDs and frames belong to one map: a
frame (`--frame F`) found in several needs `--map NAME`, as does a numeric
`--key ID`; names and hashes need nothing.

**Strict, with answers.** An unknown subcommand, or an option the
subcommand does not read, is an error that names the near matches
(`unknown option --replce; did you mean --replace?`) instead of a value
quietly ignored. Nothing overwrites a draft or an approved image without
`--replace`: `import`, `style`, `variants`, `text` and `draft` keep what is
there and say so (a warning, and when nothing at all was written an error
that names the fix; `draft` skips finished drafts so a broken batch
resumes, as before). Exit codes: 0 done, 1 a check failed (`seam --strict`,
a failed pack-lint, a draft job that failed), 2 the request was wrong, 3
something needed is missing (the project, a file, the ROM), 4 an internal
error. `--json` on any of them prints one object instead of text:

```json
{"ok":false,"code":2,"error":"studio draft: unknown option `--replce`; did you mean --replace? ...",
 "data":{"lines":["..."]},"warnings":[],"next":null}
```

`data.lines` is what the text mode printed (TSV stays TSV), `warnings` and
`next` come from the command's `warning:` and `next:` lines on stderr. The
code is `studio_answer.rs`; the answer module the rest of the CLI shares
replaces it where `cmd_studio` and `cmd_img` in `main.rs` emit.

**Names are exact.** Every command that takes names, `--group` or
`--category` (`style`, `draft`, `approve`, `import`, ...) refuses what it
can't find: a name not in the selection (a name is a row's name or its
16-digit key, never a substring), a group with no rows, or a category nobody
has is an error naming it, never "nothing to narrow by, so every row".
Filters given together all apply, and with none, `--all` is required.

**Batch generation (`draft`).** For each selected row without a draft
(`--replace` redoes) it makes `work/draft/NAME/` holding `in1.png` (the
original enlarged with nearest-neighbour), the brief's reference images,
`ctx-frame.png` (the frame where the texture shows most, cropped around it)
and/or `ctx-group.png` (the group's other textures, their drafts where they
exist, so the halves match), and `prompt.txt`. It then runs the generator
command in that folder with the prompt on stdin, `--jobs` at a time,
retrying (`--retries`), with a timeout, appending to `run.log`; the output
`out.png` is cropped to the original's proportions, sized to the original
times `@scale` (`--keep-size`: left at the generator's size) and written to
`draft/`, and the prompt, command and inputs to `prompts/NAME.txt`. A
cut-out texture's transparent texels stay transparent: the original's alpha,
resampled to the draft's size, is applied to the opaque picture a generator
returns (a draft of an opaque original is left alone). A finished draft is skipped on the next run, so a
broken batch resumes. The command is a template run by `sh -c`
(`--cmd`), default `codex exec {images} -` (`{images}` becomes
`-i in1.png -i ref1.png ...`; `{files}` the names alone, `{prompt_file}`,
`{out}`); nothing depends on Codex. The generator must leave `out.png`.

A brief is plain text: the prompt, with `{name} {w} {h} {aspect} {scale}
{category} {group} {reason}` and `{images}` (a sentence saying which image
is which) replaced, and directives on lines of their own: `@ref FILE`
(relative to the brief; any number), `@scale N` (draft size over the
original's, default 4), `@context none|frame|group|both` (default `frame`).

**Style processor (`style`).** `remodel studio style P --recipe FILE`
restyles the originals of the chosen rows into `draft/`, in Rust with no
dependencies. The recipe file is `[default]`, `[material CATEGORY]` and
`[key NAME]` sections of `name = value` lines, each layer overriding the
last (`#` starts a comment at a line's start or before a space; `#rrggbb`
is a colour; a section given again continues the first, later settings
winning a clash):

| setting | meaning (default) |
|---|---|
| `palette` | control colours, dark to light, ramped to `tones` |
| `tones` | number of tones (3) |
| `scale`, `blur`, `median` | output size over the source (4); Gaussian sigma in source texels (0.6); median radius in output pixels (2) |
| `stretch`, `bias` | percent clipped at each end before quantising (2); added to the stretched brightness, shifting the mix of tones (0). A flat texture (its brightness range under 1/64) isn't stretched: it takes the tone its luminance has on the palette's scale (white the lightest, black the darkest) |
| `despeckle` | regions of one tone under this many source texels squared join the neighbour they touch most (0) |
| `ink`, `ink_colour`, `ink_side`, `ink_step` | edge ink width in output pixels (0: none), colour, `light`/`dark`/`both` side of a tone step, minimum step in tones (1) |
| `border_ink` | hairline width on the edges where the texture is clamped; never drawn on wrapped edges (0) |
| `halftone`, `pitch`, `angle` | 0 hard steps, else the share of a step that is dotted around it (1 = the whole ramp); dot distance in output pixels; screen angle (45; 0 and 45 repeat exactly over the texture) |
| `wrap` | `auto` (from the map's inventory), `repeat`, `mirror`, `clamp` |

Every step runs on a copy padded the way the texture wraps (repeat,
mirror or clamp, per axis from the inventory's `wrap`) and cropped
afterwards, so a tone step or dot pattern runs through the seam. Edge ink
comes only from tone steps, never from the texture's border: the first
slice's dark diagonal on the ground was a hairline drawn on two wrapped
edges. The halftone dot period is snapped to a divisor of the texture's
size.

**Surface variants (`variants`).** `--of KEY` takes KEY's restyle and
writes one image for every other key of the same surface (the inventory's
`surface` column: the same texels in another colour), tinted per key by
the ratio of the mean colours of the originals. `--mode ratio` scales each
channel (darker originals give darker variants), `luma` does the same and
then puts the restyle's brightness back so only the hue moves, `mean` is
one brightness gain; `--strength` goes part of the way; pixels in the ink
colour stay ink. `--also KEY,..` adds keys of other surfaces.

**Text to tiles (`text`).** `--frame F --region X,Y,W,H` finds the 8x8
tile cells drawn there (the ID image says which tile, the position image
where in the tile each pixel is, so the cell's corner follows). A typeset
image (`--image`, or `--text` with `--font`, `--size`, `--colour`,
`--stroke`, `--stroke-width`, typeset by ImageMagick's `magick` or by
`--typesetter`, a shell command reading `$STUDIO_TEXT`, `$STUDIO_FONT`, ...
and writing `$STUDIO_OUT`) is trimmed, fitted into `--box` (default the
region; `--pad N` keeps the text N pixels inside it (`--pad X,Y`: left and right, top and bottom; `--pad L,T,R,B` per side); `--fit contain|stretch`, `--align`), optionally on a solid
`--bg` (`auto`: the box's commonest colour in the frame, which covers the
old text) and cut into `tile_*.png` of `--tile-scale` times 8 pixels.
`--alpha original` keeps each tile's own shape (the text is set into it),
`typeset` takes the text's alpha. A tile drawn in several places of the
region has one image: the biggest cell's wins, and the command says so.
A tile pattern is one key wherever it is drawn, so text on a ticker that
changes (song titles) is replaced for the tiles of that one title only.

**Seam check (`seam`).** For each image in `pack/` (or `--from draft`), per
axis by the wrap in the inventory: repeat compares the two edge lines
(and each against its neighbour inside) with the typical difference of
neighbouring lines inside; mirror, where the edge is its own reflection,
looks for an edge line unlike the next one (a doubled ink line); clamped
axes, and axes whose coordinates the map saw stay within one texture size
(`once`: a skater's UV map), are not checked. An axis is suspect above 2.5 times the typical step
and 12 levels, unless the original is just as suspect (the game's own
seam). `--strict` fails on suspects; the last line states the limits (12 levels, 2.5 times).

**Image tools (`remodel img`).** The per-pixel jobs that went through
shell and ImageMagick, in the binary, with no ROM and `--json`:

| command | what |
|---|---|
| `img sheet OUT.png IMG.. [--cols N] [--cell PX] [--labels A,B,..] [--bg #rrggbb]` | a contact sheet: each image fitted in a PX square (default 256; small art enlarged by whole numbers, a checker under transparency) with its name under it; `data.cells[]` has `n`, `label`, `file`, `box` so the picture need not be read to learn what is where |
| `img diff A.png B.png [--threshold N] [--max-changed PCT] [--out DIFF.png]` | `changed_pct` (a pixel counts when its channels differ by more than N together, default 6), `mean_abs_diff`, `max_diff`, `bbox`, `identical`; `--out` writes a heat picture; `--max-changed` fails (exit 1) above PCT, and for pictures of different sizes |
| `img stats IMG.png [--region X,Y,W,H]` | size, `opaque`, `transparent` and `partial` shares, `alpha_levels`, mean colour, brightness mean, range and histogram, `colours` used and the top five, the `bbox` of what is not transparent |

Nothing is overwritten without `--replace`, and never an input. `crop`,
`resize`, `quantise`, `composite` and `roll` of the spec are not built.

**Before and after (`compare`).** Works from any directory (the repo root,
with `rom/` and `out/`, is found by walking up from the working directory
and the project) and renders from a snapshot of the pack copied when it
starts, so a pack being rebuilt meanwhile is never seen half written. Runs
the game twice (without and with the
pack, `--jobs` at once) with `remodel --out DIR run STEPS SNAP`, frames to
`compare/before/frames` and `after/frames`, then writes `sheet-FRAME.png`
(before beside after), `sheet-all.png`, and `compare.tsv` (share of pixels
changed, mean difference). It needs the ROMs and the `--input` and view
(`--run-args "--height 1080 --aspect 16:9"`) you would give `run`.
`remodel run` has `--out DIR` for it: where `run` writes `frames/`,
`eeprom.bin` and the captured programs (default `out/GAME` in the working
directory, as before; the eeprom is copied there from `out/GAME` first).

## Artworks

A pack key names one **colouring** of some texels (the texture key); the
texels themselves, at a size, are an **artwork** (the surface key). Top Skater's
catalogue holds 243 keys over 193 artworks, and the 30 artworks under more
than one key carry 47% of the pixels it saw. A pack that replaces "the wall
base" should be one image, not one per colouring.

**The ramp.** What the game does to a texel is small and known: its 4-bit
value goes through a luma table into a row of the colour table chosen by the
polygon's colour. The catalogue (and a `make texmap` inventory) records the
result for each key when it first sees it: `ramp=` in the entry's `detail`,
96 hex digits, the 16 colours texel values 0 to 15 are drawn in at full luma
(`raster::texture_look`; `idmap::ramp_text`). Games rewrite their colour
tables as they run, so a key sighted in a fade is recorded as it looked
then; a catalogue made before this has no ramps (`with_ramp` in `studio
artworks` says how many keys have one), and the next observation adds them.

**The file.** `art_<surface>_<w>x<h>.png` in the pack, any size in the
texture's proportion (docs/texture-packs.md, "Artwork images"). A colouring
with a `tex_` image of its own draws that; any other draws the artwork's,
in the software and GPU renderers and the player, so a snapshot and the
player agree. The manifest says `needs artworks` when some colouring is drawn
that way (the browser refuses such a pack; it reads no `art_` files yet) and
`uses artworks` when `tex_` copies cover every colouring.

**Two modes**, set by what the build wrote (`colour=` in the spec):

| Mode | Pack holds | Result |
|---|---|---|
| `fixed` | the `art_` image only | one image for every colouring of the texels, as painted; the game's brightness lights it, its colour does not re-tint it. Also covers colours nobody catalogued |
| `baked` (default) | the `art_` image and a `tex_` copy per catalogued colouring | each colouring has its own picture; any one is replaced by hand and kept on a rebuild |

`follow` (one image re-tinted as it is drawn, for colours nobody has seen)
is not built: `fixed` is what an unseen colouring gets.

**Baking.** `remodel studio bake PROJECT --all` (or `ART..`: an `art_`
stem, a surface key or the name of any colouring) reads each `art_` image in
`pack/` and, for every colouring of that artwork in the project's maps:

1. finds the **reference**, the colouring whose ramp the image lies nearest
   (the one it was painted over; ties go to the richer ramp);
2. measures the mean distance of the image's opaque pixels from the nearest
   colour of that ramp, in levels per channel, and picks a **band**;
3. writes `tex_<key>_<w>x<h>.png` for each colouring.

| Distance from the ramp | Band | Build does |
|---|---|---|
| under 4 | faithful | bakes every colouring, silently |
| 4 to 12 | review | bakes, and lists the artwork for review |
| 12 or more | restyle | copies the image to every colouring and lists it as "may want its own art" |

Baking places each pixel on the reference ramp (its nearest colour), takes
the same place on the target ramp and keeps whatever part of the pixel lay
off the ramp (its difference from that colour); a pixel as near two entries
takes the mean of their places. It copies instead where the two ramps differ
by under 4 levels, and where a colouring has no ramp. The reference gets the
authored image itself. The thresholds are the design's (E1 to E3 of the
retired spec, on synthetic art); the first repaint on the game's own art
is in "Measured" below.

**Which colouring to paint over.** Baking cannot give back what a flatter
ramp merged, so the author paints over the colouring with the most distinct
colours, not the one drawn most: `studio artworks` names it in `paint_over`.
On Daytona's 64x256 artwork of 11 colourings, an image painted over the
most drawn one bakes with 1.19 levels mean error, over the richest 0.000;
on its 32x64 one of 21, 2.39 and 0.000. (The build finds the reference
itself, by measurement, so a wrong guess costs fidelity, not correctness.)

A rebuild replaces only what an earlier bake wrote: `status/baked.tsv`
holds each written file's hash, so a `tex_` image made by hand, or edited
after the bake, is kept (`--replace` takes it back). `--mode fixed` removes
the untouched copies and writes none. `status/artworks.tsv` records each
artwork's mode, reference, distance and band; `studio pack` reads both and
writes `uses` or `needs artworks`. `--from DIR` first copies `art_*.png` from
DIR into `pack/` (not over a different image without `--replace`), and
`--dry-run` says what would be written.

`studio artworks PROJECT` lists the artworks, biggest first, with their
colourings, pixels drawn, share, colours in the richest ramp, how many keys
have a ramp, and the `art_` image's mode (`--min-variants N`, `--tsv`).

**Measured (2026-11-23).** One catalogue session each (`coin-start`), the
game's own picture of one colouring as the authored image, baked to the
others and compared with the game's own pictures of them (`img diff`), then
the captured frames drawn at 1080p on the GPU without a pack, with the
baked pack, and with a pack of the game's own images of those keys (the
control: baked must draw exactly as it does):

| | Top Skater (2C) | `vf2` (2A) | `daytona` (original) |
|---|---|---|---|
| Keys, artworks | 243, 193 | 383, 291 | 552, 267 |
| Artworks under several keys; their share of pixels | 30; 47% | 30; 72% | 87; 83% |
| Artwork baked from one image; colourings; its pixel share | 11; 4.8% | 28; 9.6% | 34; 1.8% |
| Mean error of the baked colourings | 0.000 | 0.050 (worst pixel 10) | 0.000 |
| Frames drawn; baked identical to control | 4 of 4 | 3 of 4 (the fourth: 1.3% of pixels, mean 0.015, at most 8 levels) | 3 of 3 |
| `fixed` against no pack (frame with most change) | 14.3% of pixels, mean 4.6 | 11.2%, mean 3.2 | 4.4%, mean 1.7 |

`fixed` is visibly different where the colourings differ (Top Skater's
concrete wall goes from warm to cool grey), `baked` is not: that is the
mode's point. Top Skater's artwork as a 2x Lanczos upscale lies 2.2 levels
from its ramp, with a mild saturation change and blur 2.7 (both faithful),
and with a posterised, tinted restyle 11.6 (review); the 12-level band was
not reached by any real repaint. A pack of images equal to the original
still draws up to 0.9% to 11% of a frame's pixels slightly differently
(mean 0.006 to 0.12 levels) from no pack, as `make pack-identity` already
allows: the control, not the original, is what baked must equal.

**What the gates do with an artwork.** `known` resolves an `art_` file by
its surface key and size against the project's maps, not by key: a surface
the maps do not hold is listed. `selected` counts a selected colouring as
covered when its artwork's `art_` image is in the pack. The asset gates run
on an `art_` image against its artwork's elected look (the colouring drawn
most) and take its wrap from that colouring. `scene render` and `pack
check` report, besides the pixels that differ from the original, the share of
the textured polygons' area drawn from pack images, which does not need
the replacement to look different; it counts overlapped polygons whole, so
it is an estimate until a scene can say per pixel what drew it.

**Not built yet** (roadmap items 6, 7 and 24): names (`wall-base`) and the
manifest that holds them, `asset show` and bundles, `same-as` links, the
`flat`, `shared` and `rewritten` flags, the ROM address as a second anchor,
`pack rekey`, `follow`, and palette packs.

## Projects

A studio workspace is the project: the files above stay the truth about
images, so every `studio` command keeps working on it. Built 2026-11-23
(roadmap item 6) so that work survives hand-over: what was done, by whom, to
what, and what is left is in the folder, not in a report. What is not built
is in [uplift/pack-project.md](uplift/pack-project.md).

```
remodel project init [--project DIR] [--from-studio WORKSPACE [--with-cache]] [--approver NAME,..] [--pack-version V] [--author A] [--licence L] [--ai none|assisted|generated] [--replace]
remodel project status [--status S,..] [--category C] [--limit N] [--json]
remodel project approve ID.. | --category C [--override "REASON"] [--json]
remodel project reject ID.. --reason "TEXT" [--json]
remodel pack build [--out DIR] [--replace]          remodel pack resolve DIR..
make project-init|project-status|project-approve|pack-build|pack-resolve
```

**What a project adds to the workspace**, all plain text, written by these
verbs (every verb takes `--project DIR`, default the current folder):

| File | Holds |
|---|---|
| `project.txt` | As before (key, tab, value), plus `format` (1), `made-with`, `version`, `approvers` (comma list), and for the built pack `author`, `licence`, `ai`, `program`, `depends`, `conflicts` (the last two `;`-separated) |
| `assets.tsv` | One sorted row per selected asset: `id`, `name` (a slug; empty until asset names exist), `kind`, `category`, `status`, `colour` (an `art_` image's mode, `baked` or `fixed`), `source` (`hand`, `recipe`, `generated`, `imported`), `hash`, `by`, `date`, `note`. Rewritten by every verb only when it changes, so two agents' work merges in git |
| `log.tsv` | Appended: time, actor, verb, asset, from, to, note. One line per change; an import is one line (`*`) with the counts |
| `provenance/ID.txt` | Key, tab, value: `tool`, `source`, `prompt`, `prompt-hash`, `original-hash` (the dumped original, an input), `date`, `draft-hash`, and on approval `approved-hash`, `approved-by`, `approved-date` |
| `.gitignore` | `original/`, `map/`, `catalogue-maps/`, `cache/`, `work/`, `compare/`, `build/`, the regions' `original.png`: ROM-derived or scratch |

The images stay where they were: `draft/` and `pack/` (the approved
images), not the `art/` the spec first named.

**Status is derived, then recorded.** It is computed from the files each
time and `assets.tsv` is rewritten from it, so it cannot drift: `todo` (no
image), `drafted` (an image in `draft/`), `checked` (`status/checked.tsv`
holds the draft's hash: `asset check` passed it), `approved` (an image in
`pack/`), `stale` (the approved image's hash is no longer the one recorded
in `status/approved.tsv`: it was edited after approval), `rejected` (a draft
turned down; it returns to `drafted` as soon as a different draft is
written). `by`, `date` and `note` stay with a row while its status and hash
do. An approved image with no recorded hash (approved by an older `studio
approve`) is trusted as it is by `project init`, which records it.

**The actor** is `REMODEL_ACTOR` (the agent set-up writes it); a writing verb
without it is a wrong request (exit 2). `approve` and `reject` refuse an
actor not among `approvers` when the project lists any; with none listed
anyone may, and `init` warns. This is a guard against mistakes, not security.
Each verb takes `.project.lock` for its writes.

**`project approve`** takes names (a name or its 16-digit key) or
`--category`. Only `checked` drafts are approved; a named asset in any
other status is a wrong request (exit 2), and with `--category` it is
skipped with the reason. It runs the asset gates again on the drafts
(`studio::refusals`): one with a gate at `error` is refused (exit 1 for a
named asset, skipped under `--category`) unless `--override "REASON"` is
given, which approves it, also when it was only `drafted`, and writes the
reason and the gates overridden to the log, the row's `note` and the
answer's warnings. It copies the draft to `pack/`, records its hash in
`status/approved.tsv` and adds the approval to the asset's provenance.
`project reject` needs a draft and a reason; an approved copy is removed.
Both are idempotent: an approved asset named again is reported as skipped.

**`project status`** answers with `counts` by status, `categories`, `assets`
(`--limit`, default 100; filters `--status`, `--category`), `waiting`
(`to_approve`: checked drafts; `to_draft`: todo and drafted), `stale[]`,
`rejected[]` with their reasons, `unrecorded_approvals` and the last twenty
`log[]` lines. It writes nothing.

**`project init --from-studio WORKSPACE --project DIR`** brings a workspace
over: its `selection.tsv`, `style.md`, `recipes.txt`, notes, `briefs/`,
`prompts/`, `status/`, `regions/`, `draft/`, `pack/` and `reports/`, then the
manifest, the hashes of the approved images as they stand and a provenance
file for every draft with a ledger line. It does not copy private binaries,
runs, comparison sheets or the runner's scratch (the showcase's `bin/` was
291 MB of 806 MB, `work/` 219 MB), and, without `--with-cache`, not the
originals and texture map (`original/`, `map/`), which come from the ROM:
the gates that compare with the original say `info` and `known` warns
until they are there. The workspace's absolute `capture` path is dropped, so a
project holds only relative paths; `--capture-dir` is passed where a command needs it. Run
without `--from-studio` in a folder that is already a studio project, it
brings that folder up to date (idempotent).

**Acceptance test** (roadmap item 6: "import the showcase workspace"),
run 2026-11-23. The Top Skater showcase workspace (`cel-pack4`, 806 MB, 6,500
selected textures and tiles) imported in 29 s (release build) into a 132 MB
project (224 MB with `--with-cache`): 6,273 approved, 227 todo, 6,496
provenance files, 6,273 approved hashes recorded, 19,118 files copied, ten
folders left out (the private `bin/` of 291 MB, `work/` 219 MB, comparison and
send folders, and the originals and map). `project status` answers in 0.14 s.
`pack build` wrote 6,286 images in 0.5 s and every one is byte-identical to the
workspace's own `pack/` (0 differing in `sha256sum`); `pack-lint` finds 0
errors and 0 warnings. An edit to an approved image turned it `stale`, was
left out of the build and named in a warning; `reject` and the exit codes
behaved as above. A `vf2` project (59 textures and tiles from the `fight-start`
scene's texture map, styled with `studio style`) went `init`, `asset check`,
`approve --category`, `pack build` (59 images, lint clean). Layers were drawn
on `race-course` (Top Skater) and `fight-start` (`vf2`): a pack over another
with the same files shows the upper one (the stack equals the upper pack
alone, 0.0% of pixels differ), the lower one over it changes nothing, and a
half-covering pack over the showcase differs from it in 76.2% of the
pixels and from itself alone in 17.2%, where the lower layer shows through.
The unit test `studio::project_cmd::tests::the_project_verbs` runs the import,
approval, override, stale, reject and build on synthetic files with no ROM.

**`pack build`** writes the pack to ship, to `build/` (`--out DIR`): the
approved images (a `stale` one is left out and named), the regions, a
`pack.txt` of `format 2` carrying the project's `name`, `game`, `version`,
`author`, `licence`, `ai`, `program`, `depends` and `conflicts`, with `uses`
or `needs` `regions` and `artworks`, `index.txt`, and the project's
`look.txt`. It builds from nothing each time and gives the same bytes twice.
`studio pack` still writes the working `pack/` as before.

**Layers.** `remodel scene render NAME --pack TOP --pack BELOW` draws a
stack and `pack resolve` reports it; the rules are in
[texture-packs.md](texture-packs.md), "Layers".

## Context bundles

An agent's whole briefing for one asset, in one call (roadmap item 7, built
2026-11-23). `asset bundle` pulls together what the project already knows
and writes it as one folder; `asset show` gives the same answer with no
pictures. Neither needs a ROM, a GPU or the emulator: they read the
project's texture map (the frames `make texmap` drew), `assets.tsv`, the
provenance and the asset gates.

```
remodel asset bundle ID [--project DIR] [--out DIR] [--json]
remodel asset show ID [--project DIR] [--json]
make asset-bundle STUDIO=... ASSET=NAME     make asset-show STUDIO=... ASSET=NAME
```

`ID` is a name (`tex_KEY_WxH`, `tile_KEY`, `art_SURFACE_WxH`), a 16-digit
key (a texture's, a tile's or an artwork's surface; two sizes of one key is
an error that lists them) or a slug set in `assets.tsv`. A name that is not
known is exit code 2 with near matches. The folder is `cache/bundles/ID/` in
the project (git-ignored: it holds ROM-derived pictures); `--out DIR` picks
another. Every call rewrites the files it makes, the same bytes for the same
inputs.

| File | Holds |
|---|---|
| `bundle.json` | The answer below. `asset bundle --json` prints the same object with `folder` and `ms` |
| `original.png` | The image as the map dumped it (an artwork's: its most-drawn colouring), so a repaint is judged against the same texels. `original-big.png` is it enlarged without smoothing to at least 256 px, for a model that reads small pictures badly |
| `uv-mask.png` | White: the texels some frame of the map draws. Black: never seen, so a repaint there is never shown. Read from the frames' ID and texel images (the texel position is kept to 1/256 of the texture, so a 512-wide image fills each step) |
| `context-1.png`, `context-2.png` | The frames where it covers most pixels, cropped round its box with a margin, at most 640x480, the box drawn in magenta and everything the asset does not draw dimmed to 35% |

`bundle.json` alone is enough to decide what to do; an agent needs at most
the original and one crop. Its fields:

| Field | Holds |
|---|---|
| `id`, `name`, `kind` | The pack file stem, the slug (or null) and `tex`, `tile` or `art` |
| `size`, `wrap`, `repeats`, `cutout`, `flags` | Pixels; `repeat`, `mirror` or `clamp` per axis (as `seam` decides); `repeats` is how many texture sizes the coordinates run over per axis (above 1: it tiles; below 1: only part of the image is used); whether the original has transparent texels; `cutout`, `repeats`, `shared` (an artwork under more than one colouring), `tile` |
| `category` | From the selection |
| `screen` | `pixels` drawn, `share_pct` of the map's textured pixels, `frames` it shows in |
| `artwork` | `art` stem, `surface`, `colourings`, `variants[]` (the eight most drawn: `name`, `pixels`, `share_pct`, `elected`, `ramp` as 16 `#rrggbb` colours, null for a catalogue made before ramps), `mode` (`baked` or `fixed`) and `reference` once `studio bake` has run |
| `shows[]` | The five places it covers most: `map`, `frame`, `pixels`, `box` `[x, y, w, h]` and `picture` `[w, h]`, in the map's picture (not the game's 496x384) |
| `status` | Of the asset's own row in `assets.tsv`: `status`, `colour`, `source`, `hash`, `by`, `date`, `note`, `last` (its latest line in `log.tsv`: a rejection's reason is here) and `provenance` (the `provenance/ID.txt` keys). An artwork has no row of its own: `status` is null and `colourings` counts the statuses of those of its colourings that are in the selection (`artwork.colourings` is all of them), each readable with `asset show NAME` |
| `gates` | `required[]`: each gate, whether it is an error, and the rule with this asset's size and the project's limits in it; `last`: the results of `asset check` on the draft or approved image when there is one |
| `style`, `output` | `style.md` and `recipes.txt` if the project has them; the file to write (`draft/ID.png`), the sizes that pass `file` and the rule |
| `mask` | `visible_texels`, `texels`, `share_pct`, `frames_read` (the 60 biggest frames at most) |
| `files`, `next` | The pictures written; the next command for the asset's status (`write draft/ID.png ... then asset check ID`, `project approve`, ...) |

**Acceptance test** (2026-11-23): two mid-tier (Sonnet) agents that had read only [uplift/interface.md](uplift/interface.md) were given one artwork each and asked to brief an artist: what it is, size and wrap, colourings and the reference, where it shows, status, gates, and the file to write. Top Skater, a 6-colouring artwork: 3 calls and 0 pictures (the interface page, then `asset bundle --json` twice, the second only to read the tail of the output; a fourth call was lost to placeholders in my brief). `vf2`, a 10-colouring one: 2 calls (the page, `asset show --json`) and 0 pictures. Both found the verb from the page and got every fact asked for. They reported: the `shows` boxes are in 1024x768 (the page said 496x384; now stated), `repeats`, `reference` and the counts under `status.colourings` were undefined (now defined), and nothing said when to use `show` rather than `bundle` (`show` when no pictures are needed). Before the bundle the same briefing took, by the page's own verbs, `studio artworks` (colourings and ramps), the map's `inventory.tsv` (size, wrap, pixels), `studio status` and `asset check` (status, gates), `texmap.json` (frames and boxes) and a contact sheet or two pictures to see it in place: 5 to 6 calls and 1 to 3 pictures, counted from the verbs, not run. Not tested: Daytona by an agent (its bundle was made and read by me), and an agent that goes on to repaint from the pictures.

**What it measured** (2026-11-23, on maps drawn for this, with ramps; the
asset-gates call used on a draft as well):

| | Top Skater | `vf2` | `daytona` |
|---|---|---|---|
| Map | 22 captured frames | the 3 scenes | 21 frames of a coin-start run |
| An artwork under 6 to 10 colourings: `asset bundle`, wall time | 0.54 s | 0.34 s | 0.99 s |
| Its frames, share of the map's pixels | 7 frames, 7.2% | 2 frames, 8.0% | 18 frames, 23.7% |

**Not built:** the scenes it shows in with boxes in the game's own 496x384
(`scene where`, and so `--asset`: the bundle reads the map's frames, which
is what the project has, and says so in `shows`), `variants.png`,
`tiled.png`, `brief.txt` (the prompt text), the style rules for the asset's
category (it points at `style.md`), partners, a mask over all scenes rather
than the map's frames, slugs (an asset has one only when `assets.tsv` has
been given one by hand; `asset name` is not built), and a catalogue (rather
than texmap) as the source: a map exported from the catalogue has no frames,
so the bundle has no `shows`, mask or crops and says so as a warning. An
old map with no `ramp=` gives `ramp: null`.

## Gates

Checks that give a number, a limit and a verdict, so "done" is not a
matter of looking. Built 2026-11-22 (roadmap item 4); what is not built
yet is in [uplift/quality-gates.md](uplift/quality-gates.md). A verdict is
`pass`, `info` (the gate does not apply here, and says why), `warn` or
`error`. Only `error` blocks: exit code 1. Every result carries its
number (`value`), its `limit`, a `rule` that states the pass criterion
with the number in it, and, on a failure, a `fix` line (the next step).

```
remodel asset check [ID..|--all] [--project DIR] [--from draft|pack] [--json]
remodel pack check [--project DIR] [--level asset,pack,scene,clip] [--asset ID].. [--release] [--json]
make asset-check ASSET="NAME ..."|--all     make pack-gates GATE_ARGS="--release"
```

**Asset gates** (`asset check`; no ROM, no GPU; the 6,290 files of the
Top Skater showcase in 2.2 s on all cores). `ID` is a name, a 16-digit
key or a file stem. The image checked is the draft if there is one, else
the approved one (`--from` chooses). A draft with no gate at `error` is
recorded as `checked` in `status/checked.tsv`.

| Gate | Passes when | Level | Limit |
|---|---|---|---|
| `file` | It decodes, has the original's aspect and a whole-number scale from 1 to 8, and is at most 4 MB. Run on the finished image, so after `asset normalise` | error | scale 8, 4 MB |
| `alpha` | The cut-out (alpha 0.5) of the image and its original disagree over at most 2% of their union. For a tile only a warning | error (textures) | 2% |
| `alpha.soft` | At most 0.1% of the image's pixels are part-transparent where the original has none | warn | 0.1% |
| `seam` | Each repeated or mirrored axis jumps at most 12 levels across its edge, or at most 2.5 times the typical step inside (the `studio seam` test), unless the original has the same seam | warn | 12 levels, 2.5x |
| `changed` | At least 5% of the original's visible texels differ from it by more than 12 levels. Textures only | warn | 5%, 12 levels |
| `noise` | The noise estimate (Immerkaer's, on luma over opaque 3x3 neighbourhoods) is at most 16 levels | warn | 16 |
| `stale` | The file's hash is the one recorded when it was approved (`status/approved.tsv`, written by `studio approve`). No record: `info` | error | hash |

The gates that compare with the original run only when `file` holds; a
missing original makes them `info`. `project approve` calls
`studio::refusals` (the assets among those named that have a gate at
`error`) and refuses them unless given `--override` ("Projects").

**Pack gates, scene gates** (`pack check`, a studio project's `pack/`):

| Gate | Passes when | Level |
|---|---|---|
| `lint` | `pack-lint` finds no errors (its warnings are listed in `report.json`) | error |
| `budget` | GPU memory of every image and material drawn at once, with mipmaps, is at most 512 MB native; above 192 MB it warns (the browser) | error, warn |
| `known` | Every `tex_` and `tile_` file is a name of the project's texture map (`map/`), and every `art_` file an artwork of it (by surface key and size); the files that are not are listed | warn |
| `selected` | Every selected row has an approved image, its own or its artwork's `art_` image | warn; error with `--release` |
| `coverage` | Per scene with a local copy (`scene make`; a GPU, no ROM): at least 10% of the native view's pixels differ from the original once the pack is drawn | warn; error with `--release` |
| `sharing` | Optional, with an `owners.txt` in the project: per named owner, at most 0 flags of `studio sharing` (parts off their owner's tone, marked skin and hair off the original, garments of more than one design, parts the pack leaves as the original, plain images where the key's palettes differ: "Sharing and owners"); the scenes made, no GPU, no ROM | warn; error with `--release` |

`coverage` counts changed pixels (`scene render --against original`'s
`changed_share`), which is a lower bound of "drawn from replaced
assets": a replacement that looks like the original is not counted. Its
rule text also says what share of the textured polygon area was drawn from
pack images (`drawn_share`, by identity, overlaps counted); the verdict
still follows the changed pixels, until a scene can say per pixel what
drew it. The
default 10% is not calibrated; a project says what each scene needs. The
`clip` level is the `pack-flicker` gate and needs a run (below), so
`pack check` lists it under `skipped`.

`pack check` writes `reports/DATE-VERSION/` in the project (`--out DIR`
chooses another): `report.json` (every result), `gates.tsv` (`asset`,
`gate`, `value`, `limit`, `verdict`, `rule`: one row per asset and gate)
and `report.md` (totals, failures first, overrides, what was not run).
`--json` prints the shared answer: `data.done` (nothing at `error`),
`counts`, `gates[]` (per gate: `checked`, `pass`, `warn`, `error`,
`limit`, `criterion`), the first 50 `failures[]`, `lint[]`, `overrides[]`,
`skipped[]` and `report`.

**Limits.** The defaults are the named constants at the top of
`crates/cli/src/gates.rs`, each with the calibration it comes from
([uplift/quality-gates.md](uplift/quality-gates.md), E1 and E2). A project
overrides one in `gates.txt`: `GATE`, `VALUE` and a `REASON`, by tabs, for
`file` (the biggest scale), `alpha`, `alpha.soft`, `seam`, `changed`,
`noise`, `budget` (MB), `flicker`, `coverage` (percent) and `sharing` (flags). An override
without a reason, or for an unknown gate, is refused, and the report lists
each one.

**Clips.** `remodel pack-flicker LOG` (what `make pack-log` ends with)
exits 1 when the pixels involved in changes between replacement and
original, per 100 frames drawn, pass `--limit PX` (default 5,000); it
prints `flicker gate ...` with the number and the limit. `studio seam
--strict` fails on a suspect, and `studio status --strict` when a selected
row has no approved image (the `selected` gate).

## Sharing and owners

A game that gives each object its colours through a colour table draws one
texture key through several palettes (docs/texture-packs.md, "Per-palette
variants"). `studio sharing` finds out who shares what, and whether the pack
treats each owner alike. It is the audit that the one-off fixes of Top Skater's
skin ("Skater skin" in docs/games/topskatr.md) were missing.

```sh
remodel --game topskatr studio sharing STUDIO [--owners FILE] [--pack DIR] [--scene A,B] \
        [--sheets DIR] [--tsv FILE] [--fix DIR] [--recipe FILE] [--suggest FILE] [--write-map] [--refresh] [--all-rows] \
        [--skin-limit X] [--other-limit X] [--variant-limit X] [--fixed-limit X] [--garment-light X] [--garment-hue X] [--json]
make studio-sharing STUDIO=out/topskatr/studio/cel-pack5 STUDIO_ARGS="--sheets DIR"
```

It needs no ROM and no GPU, only the project's scenes made (`scene make`, "Scenes"):
every scene of the project's `scenes.txt` that has a local copy is drawn by the
software renderer's identification pass (what `texmap` does, without the picture), and
what each draws is kept per scene in `STUDIO/sharing/` (the stamp of `scene.txt` says
when a scene is read again; 360 Top Skater scenes take about 8 s on 16 cores the first
time and 1 s after; `--refresh` draws them all again). The store also keeps every
(key, palette)'s mean colour and its original image through that palette
(`sharing/orig/`), which the sheets and `--write-map` use.

**What it reports.** One row per (owner, key, palette): the scenes and object blocks
("groups") it appears in, its pixels and its share of the key's pixels over all palettes,
what the pack draws for it (`variant`, the key's `plain` image, or `original`: nothing),
the original's mean colour through the palette and the pack's (`orig`, `pack`), and the
flags. Output: a TSV (`STUDIO/sharing/sharing.tsv`, or `--tsv`), the owner table and the
flagged character parts as text, and with `--json` the shared answer envelope: `data.owners[]`
(name, character, palettes, objects, scenes, `stems`, pixels, parts, flags, `skin_ratio`),
`data.flags`, `data.rows[]` (the flagged ones; `--all-rows` for all, at most 400), `limits`,
`failed[]`. Exit 1 when a character has a flag.

**Owners.** The game draws an object's parts as consecutive object blocks of one 3D window
(Top Skater: a skater and his board are blocks 50 to 84 of window 3, the course is window 2),
so a **run** of blocks of one window of one scene (a gap of at most 3 blocks) is one
object, and the palettes drawn in it (at least 24 pixels) are its signature. An **owner** is
a set of palettes: the signatures that belong together.

- `STUDIO/owners.txt` names owners, `NAME|pal,pal,...` (palette ids as texmap prints `pal=`,
  `#` comments). A named owner takes a run when at least half the run's palettes are
  its own (a run two owners take equally, such as a board palette that both share and nothing else,
  goes to both). Named owners are **characters**.
- The runs no named owner takes and that show two or more palettes are clustered as
  `auto-N` (two signatures are one cluster when they share half their union; N by pixels),
  and `-` holds what is left. Each owner lists its scenes as name stems (`alex x22`), so
  an auto cluster is named by looking at them; the clusters of Top Skater's skaters fall out
  one each, the courses' windows as a lot of small ones.
- A palette may belong to several owners (Ash and Alex draw the same skin ramp,
  the board's is everyone's), which is why a run, not a palette, is the unit.

**Consistency, per owner.** The tone of a part is the mean colour of the opaque texels of
the image the pack draws for it, against the original's through the palette (`texture_look`'s
ramp: what the game draws). The look and the lighting multiply both the same way, so neither
is applied; what is compared is the ratio of the two. Parts of an owner that `owners.txt`
does not mark (below) are held against where the owner's other parts put them: the weighted
median (by 1 + log10 of pixels) of the others' pack/original ratios, per channel from the other
skin parts (two or more), else one brightness ratio from the other parts (`dev`). Skin is "warm
hue, mid-light, not saturated" in the original's tone and the pack's (`skin_like`: a rule of
thumb, so blond hair and red trunks are not skin). A skin part is held to the colour (CIE76
colour difference, `--skin-limit` 8), any other part to its brightness only (L*, `--other-limit`
15), because a comic look recolours clothes on purpose. Parts with near-black originals leave
the median out. Flags:

| Flag | Raised when | Limit |
|---|---|---|
| `outlier` | an unmarked part's `dev` is over the limit | `--skin-limit` 8 (skin), `--other-limit` 15 (the rest) |
| `original` | a **character's** part is drawn by the pack as the original (no image) | none |
| `needs-variant:PAL` | the part draws the key's plain image, PAL draws it too, and the tones the two should have differ by more than the limit | `--variant-limit` 10 |
| `skin-off` | a part marked skin or hair is off the original through its owner's palette | colour difference over `--fixed-limit` 9 |
| `garment:NAME` | a part of garment NAME differs from the garment's typical part in lightness or hue, or shows hardly any hue the garment's other parts show | `--garment-light` 15 L*, `--garment-hue` 30 degrees, hue overlap 0.3 |
| `garment-select:NAME` | the garment as the select screen draws it differs from the races' | the same two limits |

**Marks: skin, hair and garments.** The user's rule for the Top Skater pack (2026-11-26) is that
skin, face, hands, neck and hair keep the original's colour for each skater, and that every garment
is one design everywhere it appears. A comparison with the owner's other parts cannot say that
(a pack wrong in every part is consistent), so `owners.txt` marks parts by hand, after the owner's
line, with 8 or 16 hex digits of the texture key (8 digits name the texture in every colour-table
address, whatever palette it is drawn through):

```
Keith|29fd8e3c,...                         # the owner and its palettes
Keith.skin|9702375f,0e466684,dc567154      # held to the ORIGINAL through Keith's palette (skin-off)
Keith.hair|fb0e0b44                        # the same
Keith.hoodie=D2701E|b84b3b3d,698dd6ce,...  # a garment, optionally with its design tone (RRGGBB)
@select|select,-sel-,alex-01               # scene names (substrings) of the select screen
```

`skin` and `hair` are fixed parts: for an owner with a `skin` or `hair` line, they are checked
against the original's tone (`dev` is the colour difference, `--fix` repaints to it), not to the owner's
median. Any other name is a garment: its parts (every palette of every key listed) must match each
other. The garment's typical part is the member the others are nearest to (by pixels), or its design
tone when it has one; each part is checked for lightness, hue and (the mean of a striped or mottled
image can look like one colour that no pixel has) the share of its hues, the 24-bin chroma-weighted histogram
of the image, that the garment's other parts also show. The tool also pools the garment's parts
as the select screen draws them and as every other scene does (`@select`, default `select,-sel-`)
and compares the two. A garment with a design tone has all its parts rebuilt by `--recipe FILE`:
style recipes (`studio style --recipe`, the project's `recipes.txt` first) that redraw each part from the
original in three tones of the design. `--suggest FILE` writes a first draft of the marks from the
original's colours (`NAME.skin` for the skin-like, `NAME.auto-HUE-LIGHT` for clusters of the rest) to
be renamed and split by eye; a quick way to see which key is which is a throwaway pack with each group
one flat colour, rendered on a select and a race scene.

A named owner takes a run only when it holds at least two of the owner's own palettes (those
at most two owners list: a board or shoe palette everyone draws does not count), so the
course's objects are not taken for a skater's.

**Sheets.** `--sheets DIR` writes `owner-NAME.png`: for the owner's parts, biggest first (48),
the original through its palette on the left and what the pack draws on the right, the key,
palette, draw (`v`, `p`, `o`) and `dev` under each, flagged ones in red.

**`--fix DIR`** writes, for every flagged part of a character, the image `tex_KEY~PAL_WxH.png`
(the plain name for a key the scenes draw through one palette) repainted to the tone the owner's
others put it at, moved only halfway into the limit (`target`; a non-skin part keeps its hue): the pack's
image for that palette, or the original through the palette when the pack has none; a starting point to look
at, `studio import`, `approve` and `pack`. A marked skin or hair part goes all the way to the original's tone
and a garment's part to the garment's, with the drawing kept: lightness bent so that black and white stay
put, the hue turned by the difference of the two means and the chroma scaled (an ink line stays an ink
line); a few rounds correct what clipping takes off the mean.

**`--write-map`** writes `STUDIO/map/sharing/`, a texture map (inventory and `textures/`) with a
row per (key, palette) for every key the scenes draw through more than one palette
and the plain row (the palette drawn most), the plain name where a key has one. The
project's maps are merged by name, the first map that has a name winning, so this adds only the
rows the others lack: **`studio select --key KEY` finds every palette of a key**, also
one that the project's texmap saw through one palette only (a key
seen through a single palette had no variant row to select).

**The gate.** With an `owners.txt` in the project, `pack check` (level `scene`, which also
needs the scenes) runs `sharing`: one result per named owner, its flags against the limit
(`sharing` in `gates.txt`, default 0 flags: a warning, an error with `--release`); skin, hair and garment
marks and `@select` are read from the same `owners.txt`, so the gate counts `skin-off` and `garment` flags too.
Without `owners.txt` the gate is not run.

**Limits.** An owner is found among objects drawn together, so two skaters in one window and
run are one owner (it happens when the rival and the player are neighbours in the block
numbers; the run gap is `RUN_GAP`). The tone is a mean, so a part whose pattern changed but
whose mean did not is not flagged (a garment's hue histogram catches a mottled part, not a different pattern in the same
colours), and an ink-heavy image (a logo) cannot reach a white original's mean; the look is a common factor, not applied,
so a pack part drawn at the original's tone reads a little darker than the original in the pictures. Unmarked skin is found
by colour; marks are by hand, and a key no mark names is judged by the owner's others only. The pack's `art_` images are not read (a key an artwork draws counts as
`original`). Only the project's own `pack/` is read, not a stack.

## Regions

Some 2D art can't be restyled tile by tile: the tiles are shared (a sponsor
logo built from the same fill tiles as the background, "©SEGA 1997" whose
letters are also "INSERT COIN(S)", the boot logo). A **region** names an
arrangement of tiles in a tile map and an image drawn over its rectangle
instead (docs/texture-packs.md, "Regions" is the pack side: matching is in
map space, so it follows scrolling).

`remodel studio region-capture PROJECT NAME --capture-dir DIR --frame F --region
X,Y,W,H` cuts one out of a captured frame (the capture directory of a
`--capture` run; `init --capture-dir DIR` remembers it). `--region` is in the
pixels of the frame picture the map holds (`--game-px`: game pixels, 496 x
384); the tool finds the tile cells the rectangle covers (cells it overlaps
by at least half), in the plane it draws in (`--plane a|b`), and writes:

- `regions/NAME/region.txt`, the line for `regions.txt`: the keys of those
  cells. `--also F,..` compares the same cells in other frames and makes
  the ones that differ `*` (animated parts); `--wild X,Y;X,Y` names more;
  `--layer high|low` and `--pin` (only at this map cell) narrow it.
- `original.png`, the game's picture of exactly that rectangle, enlarged
  (`--ref-scale`, default 4), for the artist or agent to redraw;
- `notes.txt`: where it was cut from and the size to draw it at (4x).

It says where the region matches in the frame (and the `--also` frames), and
warns when it matches more than once, when its tiles are all one pattern
(widen the rectangle), or when its cells aren't contiguous in the map. Put
the artwork at `regions/NAME/replacement.png` (or give `--image FILE`), then
`studio pack` writes `regions.txt`, the `region_NAME.png` images and `uses
regions` into `pack/`; remove the replacement and pack again to take a
region out. `studio regions` lists them.

## Catalogue

The map above comes from a few captured frames, so it shows what those
frames showed. The **catalogue** is the same idea grown by observing: every
distinct asset a game shows, found while it runs, kept per game in
`out/<game>/catalogue/` (ROM-derived, so ignored by git), added to by every
run and every play session, never rebuilt. It answers "have we seen all of
it?" (later course sections, other skaters, menus) and holds the
mappings the studio lacks (which HUD font tile is which digit).

Nothing in it is specific to one game or touches the emulation: it reads
what the renderers already read, and the state hash does not change.

### What is catalogued

| kind | what | key |
|---|---|---|
| `tex` | a 3D texture as drawn: size, sheet place, luma table, colour, colour ramp (`ramp=`: the 16 colours its texel values are drawn in at full luma), wrapping (`rr`, `mr`, `rm`, `mm`), and its **surface key** (the artwork whatever colour it is drawn in; "Artworks") | the texture dump's key, so a name is a pack file |
| `tile` | an 8x8 2D tile pattern | the tile dump's key |
| `layout` | a connected arrangement of 4 to 600 tiles on one layer: a logo, a label, a number field, a panel. Its **shape** (cells only, no tile keys) is recorded too: a shape that recurs with different contents is a text or number field | hash of cells and tile keys |
| `object` | one model's polygon list: its model address when the native geometrizer's side channel knows it (`oba`), else the set of its polygon headers (an approximation: two models with the same headers collide); polygons, textures it shows | the address, or the headers |
| loads | texture RAM uploads (below) | frame, place, hash |

For each entry: first and last seen, how often (samples), the screens it
appears on, coverage (visible pixels, best sighting with its frame and
box), a thumbnail, and what it appears with: textures and tiles that touch
in one object or layer (the groups of `make texmap`), an object's textures,
a texture's objects. A **screen** is a recognisable state of the picture:
samples whose most covering textures (by surface) and tiles (by tile
number, so fades and palette changes do not split it) are alike (Jaccard
0.5 over the top 24); sessions' screens are merged the same way.

### Loading, and what it joins

`model2::texwatch` watches texture RAM. The game fills it with the CPU, so
there is no upload call to hook and a hook on every write would cost the
JIT its fast path. Instead, once a frame, the bus compares the texture
RAM's write counter (which the fast path keeps) and only when it moved
compares the two banks with a shadow copy, page by page; the changed pages
become loads: frame, byte range and sheet rows (`bank0 rows 64-127`), a hash of the
new bytes and, when the data is a verbatim copy of main data ROM (32-byte
windows looked up at any 4-byte shift), the ROM address it came from. It is
off by default, on with `--catalogue`, outside the machine's state (saving,
loading, hashing and run-ahead never see it).

Joined with what is drawn: a texture knows the load that fed it (when it
was loaded, per screen) and how many loads overlapped its texels; its
surface key says which keys are one artwork; the report counts the loaded
bytes that lie under textures seen drawn, and lists loads no drawn texture
touches (loaded, never drawn: or not yet observed). A frame number that
jumps or goes back (a loaded save state) makes the watch start from what
is there instead of calling it all a load, and the next sample is taken at
once; a session is one process, so a long run is one session and several
runs are several, merged when read.

### Store

`out/<game>/catalogue/`:

```
format.txt                 format number and game
sessions/<id>/             one per observing process (id: start time, pid)
  info.txt                 label, frames, samples, loads, cost counters
  entries.tsv              every entry the session saw: ident, name, size, surface, detail, loaded, loads, with
  seen.tsv                 per entry: samples, pixels, best sighting (frame, box), first, last, screens, wrap
  edges.tsv                touching pairs and weights
  screens.tsv              the session's screens: samples, frame image, top signatures
  samples.tsv              append-only: one line per sample (frame, screen, counts, new, frame image)
  loads.tsv                append-only: frame, offset, length, hash, destination, ROM source, screen
thumbs/                    texture, layout and object images; tiles.dat (all tile patterns, 8x8 RGBA records)
frames/                    saved frames (when something new showed, capped) and .tiles.z tile data of those showing a new layout
index.html, report.txt, index.tsv    written by the commands below
```

Entry ids are `kind:key` (`tex:0123456789abcdef`). Files are plain TSV,
appended or replaced whole (atomically, every 30 s and at the end), so a
killed session loses its last half minute and sessions never write each
other's files: **merging is copying directories** (`remodel catalogue
merge SRC`), and everything a report reads is computed from the sessions,
oldest first. Texture, tile and frame pictures are named by key or session
so they can be shared.

### Observing

- `make catalogue GAME=topskatr INPUT=coin-start` runs the scripted run
  (`INPUT` as `--input`, `CATALOGUE_STEPS=` its length, `LABEL=` its name) with `remodel --catalogue
  DIR run`, then the report and viewer. `make catalogue-runs RUNS=FILE` runs a list
  (lines `LABEL|STEPS|INPUT`): attract, every course, every character, the
  menus, each its own session. Scripted runs go faster than real time, so
  the worker is waited for (no sample is dropped).
- `remodel-play --catalogue` (the **Catalogue** setting, off by default, in
  the Esc menu's More page) observes while you play: docs/play.md,
  "Catalogue". A sample is taken every 60 frames, and sooner (at most every 8) when
  the tile layer was rewritten in bulk or textures were loaded.

### Reading it

- `make catalogue-report` (`remodel catalogue report`): per kind the entries, those new in
  the last session, those seen in one sample only, and a Good-Turing
  coverage estimate (1 minus the share of sightings that are single: the
  chance a new sample shows something the catalogue holds; a guide, not a
  measurement); sessions; the screens with their entries and how many were
  seen once (a screen with many is "thin: observe it longer"); what is new
  since the last session; loaded against drawn; how many keys are one
  artwork.
- `make catalogue-viewer`: `index.html` in the catalogue directory, one
  file that opens from `file://`. A gallery filtered by kind, screen and
  text and sorted by use, pixels or rarity; click an entry for its key,
  surface, detail, wrapping, first and last sighting, load, the frame it is
  best seen in with its box marked, the screens it is on (click to filter),
  what it touches, its textures or objects, and its other keys with the same
  artwork. Tabs for the screens (a frame of each), the loads and the
  report.

### The studio

- `studio init --map catalogue=out/GAME/catalogue` writes the catalogue as
  a map into the project (`catalogue-maps/`): `inventory.tsv` ranked by
  pixels, `groups.tsv` from what touches, `textures/` under pack names. `select
  --key/--group/--surface/--all`, `status`, `style`, `draft` and the rest then
  work from it, alongside a texmap map (give `--map` more than once). The
  catalogue has no per-frame ID images, so `select --frame --region` and
  `studio region` need a texmap map of the frame.
- `studio region-capture NAME --capture-dir out/GAME/catalogue --frame N
  --game-px --region X,Y,W,H` cuts a region from the tile data the catalogue
  saved with the frames that first showed a layout (`remodel catalogue
  captures` lists them: frame `1000000 * (session + 1) + frame`).
  `remodel catalogue export-map` and `captures` write both
  forms without a project.

### Glyph mapping

HUD numbers are tiles: a digit is one tile, or a block of them (the Top
Skater clock's are 2x2, the four **quarters** of the glyph). Their names say
nothing about which digit they show. `make catalogue-glyphs INPUT=... `
(`remodel --glyphs DIR run`) watches the tile layer every frame, keeps only
the cells whose tile changes, and reads the digits off how a counter
changes:

1. cells that change in the same frames and touch are one glyph block;
   its changes are replayed into states (the tiles of its cells), and a
   block whose states step through ten in a clean cycle is a digit place;
2. another block that changes only when that one wraps (the tens of
   seconds, the minutes) says which step is 9 to 0: the state after it is
   the zero of a counter that counts up, the nine of one that counts down;
3. the direction comes from laying both against a 3x5 template font (the
   better fit, when they differ by 0.03) else from `--glyph-counts up|down`;
   with no carry partner the template fit alone chooses, and says so.

`glyphs.tsv` has a row per tile: `tile key`, `glyph`, `quarter` (`-` one
tile; `tl tr bl br`; `rRcC` for bigger blocks), `evidence`, `confidence`; a
tile that serves two digits has two rows; `glyphs.txt` shows each glyph as
the tiles draw it for checking; `events.tsv` and `tiles.tsv` are the trace,
and `remodel catalogue glyphs --counts down` infers again from it without
playing. It is an inference from behaviour, not read from the ROM, so
unconfirmed until looked at: a score that never changes in the run gives
nothing (play, or script, something that scores).

## Scenes

A scene is a named moment of a game: a recipe (the game, an input script
and a frame) plus a local copy made from it. Checking an art change at a
scene needs no boot, no build, no lock and no ROM: `remodel scene render`
draws the copy's capture in about two seconds. Design and what is still to
come: [uplift/scenes-and-server.md](uplift/scenes-and-server.md).

**Recipes** are small text and hold no game data. A game's own scenes are
in its manifest (`crates/romset/src/games/`, next to `attract_frame`; Top
Skater has five, `vf2` three). A project adds its own in `scenes.txt`, and
its names win over the manifest's:

```ini
[scene course-start]
title = Novice course, first stretch
input = coin-start          # any input script; coin-start is the game's own
frame = 3300                # counted from power-on with a fresh EEPROM
tags  = play hud            # attract menu select play result hud
required = yes              # kept for pack checks (not used yet)
coverage = 0.95
```

`--project DIR` reads `DIR/scenes.txt`; without it, a `scenes.txt` in the
working directory is read if there is one. The file is strict: an unknown
setting or tag is an error that lists near matches.

**Local copies** are derived from the ROM and never shared or committed.
They live in `<data dir>/<set>/scenes/<name>/` (`out/<set>/scenes` in a
source tree, else the player's data folder; `REMODEL_DATA` overrides):

| File | Holds |
|---|---|
| `scene.txt` | The recipe as run, `eeprom = fresh`, the geometrizer mode, the reModel version, the state hash at the frame, and `stale` or `verified` after `scene verify` |
| `capture/` | The renderer's inputs for the frame (what `look-render`, `gpu-check` and `pack-check` read); about 19 MB on Top Skater and 28 MB on `vf2`, most of it the texture ROM, copied into every scene |
| `display.bin` | The frame's display list (4 to 4.5 MB on Top Skater and `vf2`, zlib-compressed; most of it the game's polygon ROM, so it is game data like the rest): what `scene render --camera` runs through the native geometrizer. A scene made before it, or of a game whose geometrizer program has no native implementation, has none |
| `state.save` | A save state at the frame, for the live player and clips (not used yet) |
| `thumb.png` | A small picture |

**Commands** (all take `--json`, see below):

```sh
remodel --game topskatr scene list [--tag play] [--project DIR]
remodel --game topskatr scene make NAME | --all [--replace]    # needs the ROM
remodel --game topskatr scene verify [NAME]                    # needs the ROM
remodel --game topskatr scene render NAME [--pack DIR] [--crop X,Y,W,H] \
        [--against original] [--view native|H[,A:B]] [--camera SPEC] [--out DIR]
```

- `list` shows each scene and its state: `ready`, `missing` (no local
  copy), `stale` (its recipe changed, or `verify` found the emulation
  changed) or `unreproducible` (a copy whose recipe is gone).
- `make` runs the recipe from power-on with a fresh EEPROM and keeps the
  copy. It refuses to overwrite a copy without `--replace`; `--all` makes
  the missing ones and lists the others as `skipped`.
- `verify` runs each recipe again and compares the state hash at its frame
  with the recorded one. A different hash means the emulation changed (runs
  are bit-exact across engines), so the scene is marked stale, the command
  exits 1, and `make --all --replace` rebuilds. Run it after a reModel
  update; a difference in pictures is then not blamed on a pack.
  `make scene-verify`.
- `render` draws the scene from its capture on the GPU with no emulator.
  `--pack DIR` draws a texture pack; `--against original` also draws the
  original and writes `NAME-original.png`, `NAME-pack.png` and a
  side-by-side `NAME-sheet.png`, and reports the share of pixels that
  differ. `--crop X,Y,W,H` is in the game's own 496x384 picture whatever
  the view (a wide view reaches negative X). `--view` is `native`, a height
  or `HEIGHT,A:B`; the default is 1080p 16:9 (the global `--height`,
  `--aspect` and `--hud` also work), and `--look` and the shading options
  apply as for `look-render`. Output goes to `out/<set>/scene-render`
  (`--out`); it is drawn again on every call, so nothing old is ever read
  back. Layered packs (several `--pack`) are not built.
- `render --camera SPEC` sees the scene from another camera, with no ROM
  and no machine. `scene make` also keeps the frame's display list
  (`display.bin`), and render runs it through the native geometrizer with
  photo mode's camera transform (`model2::photo`, docs/photo-mode.md, "The
  free camera"), then draws the stream as usual. `SPEC` is photo mode's
  words, `KEY=VALUE,...`: `orbit` and `tilt` (degrees about the point
  ahead), `yaw`, `pitch`, `roll` (degrees, in place), `x`, `y`, `z`
  (along the camera's axes, in the scene's scale, the median distance of
  its objects), `fov` (also `zoom`: a focal length factor), `near` (the
  near clip in percent of the scene's scale, 1 by default) and `hud`
  (`on` or `off`; off by default, as in photo mode, since the game's HUD
  does not follow a moved camera). `back`, photo mode's time scrub, is
  accepted and ignored with a warning: a scene is one frame. Without
  `--camera`, the picture and the time are as before; a scene without
  `display.bin` answers exit 3 and says to run `scene make NAME --replace`
  again. Rendering takes about the same time as a plain render (0.5 s wall on
  Top Skater at 1080p, 0.1 s of it the replay and the draw). The limits are
  photo mode's: what the game culled for its own camera is missing (a
  view from the front shows a mostly empty scene behind the skater),
  level of detail stays as the game chose it, polygons the game sent
  already in view space stay put, and 2D layers stay on the screen. Make
  it with `make scene-render SCENE=NAME CAMERA="orbit=30,tilt=-8"`.
- `studio compare PROJECT --scene all` (or `NAME,NAME`) writes the studio's
  before and after sheets from scenes instead of running the game twice.
  The run-based compare now refuses a folder that already holds a run
  unless `--force` runs it again; it used to keep the old frames silently.

**The answer.** Every scene command follows the uplift interface rules
([uplift/README.md](uplift/README.md)). With `--json` it prints one object:
`ok`, `code`, `error`, `data`, `warnings` and `next` (a suggested command).
Exit codes: 0 done, 1 a check failed (`verify` found a stale scene), 2 the
request was wrong (an unknown scene, option or tag lists near matches), 3
something missing (the ROM, a local copy), 4 an internal error. The
code is `crates/cli/src/answer.rs`, which later commands use too.

```sh
remodel --game topskatr scene render race-course --pack out/topskatr/texpack --against original --json
```

`data` has `picture`, `original`, `sheet`, `width`, `height`, `polygons`,
`changed_share` (0 to 1), `pack`, `crop` and the time in ms.

**Make targets:** `make scene-list`, `scene-make`, `scene-verify`,
`scene-render` (`SCENE=`, `PACK=`, `CAMERA=`, `SCENE_OPTS=`) and `make scene-check`,
the acceptance test: it makes every scene of `topskatr` and `vf2` from a
fresh folder, verifies them, draws each against the original and times it.

**Acceptance test** (what the slice is judged on; `make scene-check` is its
repeatable half). With a prebuilt binary, no lock and no boot, an agent
that has a scene library and a pack must be able to check one still in at
most 3 calls and 1 picture: `scene list`, `scene render NAME --pack DIR
--against original --json` (the numbers say whether the pack drew and how
much changed), and one crop only if it needs to look. The draw must take
about 2 s or less cold at 1080p; a wrong name, an unknown option or a
missing copy must answer with exit 2, 2 and 3 and near matches; `verify`
must exit 1 when a hash differs. Run on 2026-11-21, on a machine with other
work running (load about 5):

| | `topskatr`, `race-course` | `vf2`, `fight-start` |
|---|---|---|
| Pack | 5,271 files (the demo pack) | 170 textures, colours inverted (made for the test) |
| `scene render --against original --json`, wall time, cold, 1080p | 1.83 s (1.82 to 2.22 over 4 runs) | 0.95 s (0.94 to 0.98 over 3) |
| of which GPU start, draw (both pictures), writing 3 PNGs | 0.22, 1.06, 0.45 s | 0.21, 0.13, 0.51 s |
| Pixels changed against the original | 62% of the top-left quarter crop (30% of `race-go`, whole frame) | 71.5% |
| `scene make --all` (JIT), per scene | 1 to 4 s; 11 s for the five | 2 to 4 s; 9 s for the three |
| `scene verify` | 10 s on the JIT; the interpreter reproduces the same hashes (`vf2`: 21 s) | same |
| Calls, pictures | 3 calls, 1 picture | 3 calls, 1 picture |

It has not been run by a separate mid-tier model that had read only
[uplift/interface.md](uplift/interface.md): the calls above were made by the
author of the tool. A slice's acceptance test calls for that run, and it
is still to do.

**Not built yet:** `scene what`, `where`, `sheet` and `clip`; `--asset` and
the overlays other than `miss` on `render` (`--overlay miss` is built: docs/texture-packs.md, "Draw rules and overlays"); the per-asset `assets[]` report (which assets the
pack replaced, and why not); `facts.tsv`; the side channel in captures
(each object's model key); layered packs; the server. The player's `--scene` is built (docs/play.md). Scenes run on the default (chip) geometrizer, apart from the last
three frames before the scene's, which run on the native one to record
`display.bin` (the capture and the state hash are the same as the chip's;
checked on all ten Top Skater scenes against the ones made before).
## Tours and coverage

The catalogue holds what somebody happened to play, and its own
coverage figure only says how well the screens visited were sampled, not
how much of the game was never visited
([uplift/content-coverage.md](uplift/content-coverage.md)). **Tours** and
**ROM read maps** give a number to count against: how much of a game's
polygon ROM and texture ROM the tours have read.

### Tours

A tour is a named input script from power-on: one line of `LABEL|LENGTH|INPUT`.

- `LENGTH` is CPU steps (as `run`'s STEPS) or frames with an `f` (`6200f`).
- `INPUT` is the `--input` script (`name@from-to`, `name=value@from-to`,
  `coin-start`), plus three terms: `from=LABEL@FRAME` starts as another tour
  did up to that frame, then goes on with this tour's own inputs (which
  must start after it: a branch cannot rewrite the past), and
  `mark=NAME@FRAME` saves the state as that frame starts, to
  `out/GAME/coverage/states/LABEL-NAME.state`.
  `poke=NAME@FROM-TO` holds a RAM value, a cheat (see "Pokes").

A game's own tours are in `crates/romset/src/games/tours/GAME.txt`: input
scripts and frame numbers, nothing taken from a ROM. A project adds its own
with `--tours FILE`. Top Skater, `vf2`, `daytona` and `srallyc` have tours today; every
game has a `bench` tour (the bench's steps and input) so a tour run can be
checked against `tools/expected-hashes.txt`.

```sh
make tour-list GAME=topskatr             # the tours, their branches and marks, which have a map
make tour-run GAME=topskatr              # all of them (TOUR=coin-start for one)
make coverage GAME=topskatr              # the report
```

`remodel tour run` always starts from power-on in a machine of its own,
with the EEPROM as the board is made: it never reads an `eeprom.bin` left in
an output folder (that changed a state hash on its own: a tour that carried a
stale one did not reproduce). So a tour run twice gives the same state hash
and the same map. It uses the native geometrizer where the game has one
(`--geo chip` for the game's own program: the same state hashes) and the JIT
with `--jit`.

### Read maps

Each tour records, beside the run, which words of two ROMs it read:

- **Polygon ROM**: the words the geometrizer read from the ROM half of its
  bus. A model drawn from polygon RAM is not a ROM read and is not counted
  (the first spike's map counted up to two small ones a frame on `vf2` and
  `fvipers`). The hook is one place, the bus read, so it covers the native
  geometrizers (2A, 2B, 2C and the original Model 2) and also the game's
  own program on the chip (`--geo chip`).
- **Texture ROM**: the texture headers and UV lists the rasteriser read,
  noted where the raster stream is built (`raster::build_impl`, shared by
  the software and GPU renderers), on a copy of each frame the tour grabs.
  The texels are not here: they sit in texture RAM, loaded from the data
  ROM, which these maps do not follow yet.

Counts are **bytes** (the polygon ROM is read in 4-byte words, the texture
ROM in 2-byte words): nothing marks where a header or a model begins, so
"headers" cannot be counted. A map is a bitmap, one bit per ROM word,
written to and never read back by the machine: nothing in emulation sees it,
so state hashes, save states and run-ahead are unchanged with it on, and off
is the default (`make coverage-check` proves the first on three boards).
It is not on in the player.

**Boards.** Every board whose geometrizer reads the polygon ROM through the
shared bus is counted, which is all of them. The games with no native
geometrizer (`zerogun`, `pltkids`) run the chip path only, and that is
counted the same way; there is no native path to differ from. Texture
reads come from the rasteriser, which every game has.

### The report

`remodel coverage` (no ROM needed; it reads the maps) merges the maps of
the game's tours by union. For each ROM it gives the share of non-blank
bytes read (blank: a run of at least 256 bytes all zero or all ones), the
share of the whole ROM, the read share of each 1 MiB region, and the unread
stretches, largest first, by address range and size. It lists addresses and
sizes only; no ROM bytes. A tour that has no map yet, or whose line changed
since its map, is named in a warning.

`--json` on `tour list`, `tour run` and `coverage` prints one object,
`{ok, code, error, data, warnings, next}`, and exits with `code`: 0 done, 2 a
bad request (unknown tour, bad option), 3 something missing (no map yet:
`next` says which command makes it), 4 an internal error.

### What the shipped tours read (measured 2026-11-21)

| | Top Skater (2C) | `vf2` (2A) | `daytona` (original) |
|---|---|---|---|
| Tours | `coin-start`, `characters`, `expert` (and `bench`) | `coin-start`, `attract` (and `bench`) | `coin-start`, `attract` (and `bench`) |
| Polygon ROM | 8 MB, none blank | 12 MB, 1.60 MB blank | 16 MB, 4.20 MB blank |
| Read, of the whole ROM | 27.9% | 27.3% | 17.6% |
| Read, of what is not blank | 27.9% | 31.5% | 23.9% |
| Unread stretches | 40, the largest 4.66 MB | 16,082, the largest 1.57 MB | 18,396, the largest 1.59 MB |
| Texture ROM read (headers and UV lists) | 17.6% of 8 MB | 12.0% of 16 MB | 10.2% of 16 MB |

The polygon figures agree with the first spike's (28%, 28% and 18%;
[uplift/content-coverage.md](uplift/content-coverage.md), E1 and E3): the
`vf2` difference is the spike counting its RAM models. The Top Skater
tours are the three runs of its first catalogue (coin start, character
walk, a steered course), written as tours.

**The chip path reads the same words, plus one.** `--geo chip` runs the
game's own geometrizer program, which reads the word after each model; the
native geometrizer reads a model's words and stops. On a 2,500-frame
coin-start the two maps of Top Skater (2C) differ by 60 bytes in 15 ranges
(733,512 against 733,572) and `gunblade`'s (2B) by 480 of 1.63 MB; the
state hashes are equal. `pltkids`, which had no native geometrizer then, read
2.7% of its polygon ROM in the same run on either setting.

**The benchmark starts from a blank EEPROM.** `make bench` used to load
an `eeprom.bin` an earlier run had written, so 16 of the 25 expected hashes
were second-run hashes and a fresh folder gave different ones. It now runs
with `--fresh-eeprom` (no EEPROM loaded or kept), the same start as a tour, so
a tour's hash and the benchmark's agree (Top Skater `7f0275251269648e`).

### Recording a tour

`remodel-play --record-tour FILE` (`make tour-record`) writes what you play
as a tour line when you quit. Start a new game from power-on (the launcher's
Continue loads a state, and the recorder stops with a message when the game
does not run on from frame 0). Each frame's buttons and analog channels are
read where the machine takes them, so what is written is what the game
saw, keys, pad and all, as `name@from-to` and `name=0xVV@from-to` terms; a
steering stick that moves every frame makes a long line, kept exact so the
tour replays to the same state hash. The line's label is the file's name:

```sh
make tour-record GAME=topskatr TOUR_FILE=out/topskatr/tours/mine.txt   # play, quit
make tour-run GAME=topskatr TOUR=mine TOUR_OPTS="--tours out/topskatr/tours/mine.txt"
```

Light-gun aim is not recorded (the trigger and reload buttons are). Pokes
(below) are never recorded: they are a tour's, written by hand. The
recorder is `model2::input::Recorder`; `--input` scripts in the player
record too, which is how its round trip is checked (the state hash the
player prints at `--frames N` equals the recorded tour's).

### Pokes

A **poke** holds a value in work RAM, to reach content without skill: a
stopped clock, a stage unlocked. A tour says so itself:
`poke=ADDR:VALUE[:b|:w|:l]@from-to` (a byte by default, a word, a long; the
value is written at the start of every frame in the range, as the inputs are)
or `poke=NAME@from-to` with a name from the game's table,
`crates/romset/src/games/pokes/GAME.txt` (`NAME|ADDR:VALUE[:w]|what it does
and how it was found`, optionally with a last field `|cheat: LABEL`, which
also offers the line as a cheat in the player's Esc menu: docs/play.md,
"Cheats"; one parser, `romset::pokes`). Nothing pokes unless a tour has a
`poke=` term, in itself or in a tour it branches from, or the player turned
a cheat on. Such a tour is marked: `tour list` says
"(pokes RAM)", `tour run` names its states `LABEL-NAME.poked.state`, and
`coverage` lists the tours that poke, since what they read is not what play
reaches unaided. Pokes write only writable memory (a bad address does
nothing); the benchmark never pokes, and the player only for a cheat the
player turned on.

`remodel ram search` finds an address, as a cheat finder does, but from a
tour, so a search is reproducible:

```sh
make ram-search GAME=topskatr TOUR=play TOUR_OPTS="--tours FILE" \
  RAM_ARGS="--at 5000,5300,5420 --rule dec=300,dec=120 --width w --top 20"
make ram-pokes GAME=topskatr             # the table
remodel ram show TOUR --at 5000,5300 0x5830b0:w   # the values at those addresses
```

**A poke and the frame.** A poke is applied at the *start* of each frame it
covers, before the game runs that frame, as the inputs are. In a live session
(`session.poke`), a `session.read` right after a step therefore shows the
poked value: it reads as if the game saw it, but the game has not run that
frame yet, and a game that rewrites the word every frame (a position, a
velocity, a counter derived from others) overwrites the poke before its own code
reads it, so the poke does nothing to what it computes. Only a word nothing
rewrites (a flag, a task entry) is held by a poke. The read says so in a
warning when a poke covers a value it returns; `session.read when=before_poke`
gives the bytes a poke of this frame covers as the previous frame left them, so
an agent can tell what the game wrote from what the poke wrote; and
`session.watch` shows who rewrites the word and where
("Live sessions").

`ram search` runs the tour from power-on and copies the two work RAMs
(`0x200000`, 256 KB; `0x500000`, 1 MB) as each `--at` frame starts. A
rule between each pair of snapshots keeps the addresses that follow it:
`same`, `diff`, `inc`, `dec`, `inc=N`, `dec=N`, and conditions on the later
value `eq=V`, `ne=V`, `lt=V`, `gt=V`, joined with `/` (`inc/lt=100`);
`--first COND` constrains the first snapshot. Read the value off the
screen at those frames (a counter, a menu index), then narrow with a rule
that fits what changed. It only reads: state hashes are a plain tour's.

### Named values

A game's **named values** are the work-RAM words that say what the game is
doing: a clock, a score, a position. They are per-game data like the poke
table, `crates/romset/src/games/values/GAME.txt`, one value per line:
`NAME|ADDR:WIDTH[:signed|:float]|what it is and how it was found`. `WIDTH`
is `b`, `w` or `l` (little-endian); `float` is an IEEE single (width `l`).
The third field says how the value was found, as the poke table's does, and
marks what is unconfirmed. A value is found with `ram search` on a tour,
then read against rendered frames of the same tour (`scene render`, or a
scenes.txt recipe) at several frames before it goes in.

A line `NAME|VALUE=NUMBER|note` (`racing|screen=7|...`) is not a value but a
**named state** of one, so `session.step until: screen racing` reads the
game's own word for it. Only codes with one meaning are named (`ram values`
and the spine index skip these lines).

```sh
make ram-values GAME=topskatr                          # the table (no ROM)
make ram-values GAME=topskatr TOUR=race-go RAM_ARGS="--at 3150,3300" NAMES="clock score"
remodel --game topskatr ram values race-go --at 3150,3300 clock --json
```

`ram values TOUR --at F1,F2,...` runs the tour (or a manifest scene's
recipe, from power-on) and prints the values at those frames as each frame
starts, in the same way as `ram show`; with no names, all of them. `--json`
gives the shared answer envelope: `data.values[]` of `name`, `addr`,
`width`, `kind`, `note` and `values` (one per frame; floats as numbers, a
non-finite one as null). It only reads, so state hashes are a plain tour's.
This is the command-line half of the future `session.read`
(docs/uplift/scenes-and-server.md, "Named values"). Top Skater's table has the
screen (mode word), course, skater, clock, total time, score, speed,
position, heading and airborne. Not found: a screen value
for finishing the course (no tour finishes one), and the screen word does not name every screen (40 is
both the SEGA logo and the press-start screen).

### The crawler

`remodel crawl --from TOUR@FRAME (--minutes N | --tries N)` (`make crawl`)
explores menus from a point in a tour. It keeps a set of saved states. A
try loads one (about 100 ms), presses one or two buttons (sometimes two at
once, sometimes a stick held over) for 2 to 60 frames, waits 30 to 300
frames, and counts the ROM words the run read that no map had: polygon ROM
words the geometrizer fetched, texture headers the rasteriser parsed
(sampled every 6th frame, `--tex-every`, so the texture count is a floor).
A try that read something new is kept: its end state is saved to
`DIR/states/`, and its inputs are written as a branch tour,
`crawl-0007|LENf|from=PARENT@FRAME,terms`, to `DIR/crawl.txt`, a tours file
`tour run NAME --tours DIR/crawl.txt` replays from power-on. The next try
is from the state with the fewest tries for what it has yielded, so a lucky
branch does not take them all.

What is counted against is the maps the game's tours already left
(`make tour-run` first, or everything the crawl reads is "new"). `DIR/crawl.map`
holds everything its tries read, and `coverage` counts it beside the tours'
and says so. `--poke NAME[,NAME]` holds the named pokes through every
try (the branches, their states and the map are then marked as cheat runs,
as above). `--seed N` makes a crawl repeatable; `--keep-max N` bounds the
set (default 300). `DIR` is `out/GAME/crawl`; a new crawl clears it.

`remodel crawl verify [--n N]` replays the deepest N branches with `tour
run`'s own code and compares the state hash the crawler saw: a branch is a
tour that reproduces, or the crawl is wrong. The crawl does not play: random
holds do not skate a course, and what needs skill is for recorded play or a
poke. Screens are not compared (a credit counter is not a new screen: the
signal is ROM read, which a digit does not move), and no agent steers it yet.

### What the pokes and the crawler reached (measured 2026-11-23)

Read, of the polygon ROM's and the texture ROM's non-blank bytes, by the
shipped tours, then with the new pieces (one machine, interpreter, native
geometrizer):

| | Top Skater | `vf2` | `daytona` |
|---|---|---|---|
| Tours before | 27.9% and 17.4% (`coin-start`, `characters`, `expert`) | 31.5% and 14.2% | 23.9% and 15.2% |
| A tour with the clock held (`clock-held`, 20,000 frames, 112 s) | 29.1% and 18.1% (marked poked) | none | none |
| Crawl from a menu, no pokes | none new in 150 tries and in 300 (`coin-start@1300`) | 32.3% and 14.8%: 200 tries, 485 s, 17 kept (`coin-start@1260`) | none new in 300 tries and in 150 (`coin-start@1310`) |
| Crawl with the clock held, from the course | none new in 200 tries (`expert@3300`) | none | none |

The crawl's figures count what its tries read beside the tours' maps; its
texture figure is a floor. Tries cost about 0.9 s on Top Skater's menus,
2.4 s on `vf2` and 2.9 s on `daytona`. On `vf2` it found 83 KB of polygon
ROM and 89 KB of texture headers no tour had read, from the character
select on; every kept branch is a tour, and the two deepest (five chained
states each) replay with `crawl verify` to the state hash the crawler
saw. It found nothing on Top Skater or `daytona`: their menus are already
read by the shipped tours, and what is left needs a course picked, a
countdown waited out and then play, which two or three random presses
and a wait do not do. A kept state is the only way the crawl gets deeper,
so it stalls at the first menu that reads nothing new. Where it goes next
is a better policy (longer plans, an analog wheel held while a menu timer
runs) or a person's recorded tour to branch from, not more tries.

**Crawling from played tours (measured 2026-11-23).** A person's played
Top Skater tour (20,550 frames, through courses the shipped tours do not
reach) took the polygon ROM read from 27.9% to 38.0% and the texture ROM's
from 17.4% to 23.0% on its own. Two played Daytona tours (a Beginner race,
then the start of Advanced) added under 0.2%: the attract mode already
shows those courses. Crawls from that play (Top Skater at frames 4,000,
10,000 and 16,000; Daytona at the race's start and after its results), 8
minutes each, about 1,000 tries in all, kept nothing: random presses from
mid-race states read nothing new. Recorded play of what no tour has
reached is what moves coverage; the crawler earns its tries at menus
along such a tour, not in the race.

**Recorder.** A scripted 4,200-frame Top Skater run in the player
(`--input coin-start,selright@1330-1336,curving=0x50@3000-3400,jumpfront@3500-3510`)
was recorded as `coin1@1100-1104,start@1250-1254,selright@1330-1336,...`,
and `tour run` of that line gives the player's state hash in all but its
first byte. The player's printed hash differs from the CLI's in that byte
on every run, plain `coin-start` included (the player's reads `1c`; not
looked into).

**The poke.** On Top Skater a RAM search found the course's time limit
(`hold-clock`, `docs/games/topskatr.md`, "Pokes"). Held at 60 s it keeps the
course running past frame 9000, where TIME UP ended the same run, and the
`clock-held` tour reads 1.2 points more of the polygon ROM and 0.7 more of
the texture ROM than the three tours before it.

### What it does not do yet

No model browser for the unread stretches, no map of the data ROM or the
tiles, no agent steering the crawler, no menu entry for the recorder (the
flag only), no screen comparison in the crawler
([uplift/content-coverage.md](uplift/content-coverage.md), "Open questions").

## Live sessions

`remodel serve` is a long-running server with live game sessions: an agent
opens a machine, sets its inputs, steps it, reads named values, keeps points
and returns to them, draws what it sees and writes what it did as a tour. The
game advances only when told to step (lockstep), so an agent can look at a
frame, think, and send the next 30 frames of input. It speaks MCP (JSON-RPC,
one message a line) on standard input and output, and with `--socket` on a
Unix socket (default `out/serve/GAME.sock`, mode 0600). It never opens a
network port. Design, deviations and measurements:
[uplift/scenes-and-server.md](uplift/scenes-and-server.md), "Slice 2 as built".

**Connecting.** An MCP client starts the server itself, over standard input and
output, through the memory cap. For Claude Code, a `.mcp.json` (project
folder) entry:

```json
{
  "mcpServers": {
    "remodel": {
      "command": "tools/capped",
      "args": ["target/release/remodel", "--game", "topskatr", "--rom", "rom", "serve", "--marks", "8"]
    }
  }
}
```

(`make release` builds the binary; add `--socket` to also listen on
`out/serve/topskatr.sock`.) By hand, `make serve GAME=topskatr` runs the
server on the socket alone, and the same verbs are commands: `remodel call
session.open`, `remodel call session.step frames=60 inputs=start`, `remodel
call session.read names=clock names=speed --json`. A command takes the verb's
arguments as `name=value`, a list by repeating the name, and prints the same
envelope the tool gives (`--json`; exit 0 done, 2 bad request, 3 missing, 4
internal). `--socket PATH` names another socket. Several clients may use one
server; it handles one request at a time.

**The verbs** (generated from one table, so the tool list, the argument checks
and the command line cannot drift; `remodel call --help` lists them):

| Verb | Does |
|---|---|
| `session.open` | `from`: `power-on` (default), `scene:NAME` (a made scene's state, about 0.1 s), `tour:LABEL@FRAME`. `overlay` (with a tour): inputs added on top of the recording on the way there, as tour terms (`jumpfront@2560-3000`); the session exports as a branch from just before the overlay that carries it. `index_every` and `checkpoint_every`: the granularity if this open makes the spine. Answers the session id, frame and state hash |
| `session.input` | Holds inputs from the current frame on, by the game's input names (`start`, `punch2`), analog channels (`steer=0x80`) and guns (`gun1=10:20`); an empty list releases all |
| `session.step` | Runs `frames` (at most `--max-step`, default 3600), optionally with `inputs` for just those frames; `follow: tour:LABEL` (applies that recording's inputs, frame by frame, with `inputs` added on top as an overlay; a recording's pokes are followed too); `until` (`value NAME OP V`, OP `gt ge lt le eq ne`; `distance NX,NY,NZ to X,Y,Z lt D`; `changes NAME`; `screen NAME` or a number; `frames N`; names from the game's value table) and answers `until_reading`; the writes a `session.watch` saw come back in `watch` |
| `session.mark` / `restore` / `forget` | Named copies of the machine (at most `--marks`, default 16, each about 73 MB). `restore` returns the machine, the log and the held inputs |
| `session.read` | Named values (the table of "Named values"), or raw `ADDR[:b\|w\|l][:signed\|:float]`, or a range `ADDR:LEN` / `ADDR..END` (a hex dump; with `:b\|w\|l` or `:signed\|:float` a list of values); no names: all of the table. `format`: `json` (default, a row a value), `compact` (one object, name to value) or `tsv` (a line a value, in `text`). `when: before_poke`: a value a poke of this frame covers reads as the previous frame left it ("Pokes") |
| `session.poke` | Holds a value in RAM for some frames (a poke-table name or `ADDR:VALUE[:b\|w\|l]`); logged, and the exported tour is marked as a cheat run |
| `session.moves` | The game's moves (see "Moves") with measured effects under the conditions asked for; `session.step move=NAME` plays them |
| `session.watch` | Reports writes to named values or `ADDR[:LEN]` during the next steps: each with the frame being run, the i960 instruction (`ip`) that wrote, the size and the value, in the step's `watch` (up to `limit`, default 200, counting the rest). It never changes the emulation (the same state hashes with and without) and a session's own pokes are not shown; no `what` reads the watch, an empty list clears it. See "Watching writes" below |
| `session.disasm` | The main CPU's (i960) code at `addr`, `count` instructions (default 16), optionally from `back` bytes before; as the machine holds it, so it reads ROM or RAM code. An answer, not a file: listings are not committed |
| `session.list` | The open sessions: id, where each started, frame, marks, held inputs, watch and camera |
| `session.camera` | Photo mode's camera words for the session's pictures (`orbit=30,tilt=-8,z=1`), or `preset=chase\|side\|top` (a third-person view relative to the game's camera; more words may follow: `preset=side,fov=1.3`); render state only, never in the log. Tilt is positive for an eye above (looking down), negative for one under the floor. A preset moves the eye by shares of the scene's scale: an enclosed course (a hall) can put it inside a wall or ceiling, and the game draws little behind its own camera, so a view from further back shows a bare floor there |
| `session.render` | Draws the current frame (`view`, `pack` layers, `look`, `crop`, `against`, `camera`) to `out/serve/GAME/NAME.png` and answers the path, size, polygon count and, against the original, the changed share |
| `session.export` | The log as a branch tour line, `LABEL\|Nf\|from=SPINE@F INPUTS`; with `file`, written to `out/serve/GAME/FILE.tours`. `remodel tour run LABEL --tours FILE` replays it to the same state hash |
| `session.close` | Frees the machine and its marks |
| `spine.index` | Replays a recording once and keeps its checkpoints and value index ("Spines", below) |
| `spine.where` | The frames of a recording nearest a point, or the stretches that match a condition, each with the `tour:LABEL@FRAME` to open |
| `scene.render` | A still of a made scene (`scene render`'s arguments), with the GPU kept warm |

A session opened `from: tour:LABEL@FRAME` is quick at any frame of a long recording ("Spines", below). A session holds inputs that apply to the frame it is on, so the frame it
started from (the scene's, or the tour's branch point) keeps its own. The
`session` argument may be left out while only one session is open. The server
takes the `render` lock (`tools/lock`) only while the GPU draws; run it under
`tools/capped` as above. `--sessions N` caps the sessions open (default 4),
`--tours FILE` (as often as needed) adds a project's tours for `tour:` starts, and `--out DIR`
(before `serve`) moves the pictures and exported tours.

`remodel call VERB --help` prints a verb's text and arguments from the table
(no server needed); `remodel call --help` lists the verbs. `--checkpoint-every N`
and `--index-every K` on `serve` set the granularity of a spine an open makes
(the defaults are 600 and 30 frames; `session.open` and `spine.index` can also
say it per call).

**Watching writes.** The question "does the game rewrite this word, and
where?" takes `session.watch what=clock what=0x5830b0:16` and a step: the
step's answer has `watch.hits`, each `{frame, ip, addr, size, value, raw,
name}`. `frame` is the frame being run when the write happened (a write while
the machine runs from frame F to F+1 says F); `ip` is the i960 instruction that
wrote, for `session.disasm` (a recompiled block reports its own instruction; the
DMA-like writers of the copro do not report one); `value` is decoded when the
write is exactly a named value's width, `raw` always. The watch is a check on
the bus's memory write, one `Option` test that costs nothing measurable when
none is set; with one set the CPU is slower (about 1% on the interpreter;
with `--jit` the fast memory path is off while a watch is set, 804 to 580
frames a second on Top Skater's race). The emulation does not change: a test
compares the state hash of a step with and without a watch, and the JIT's
too. A session's own pokes are not shown, as they are not the program's writes.
A write is reported as the program made it, so a write the game makes later in
the same frame (a rewrite) shows as its own hit: that is how the first real use
found that the game rewrites the values the secret-event check reads (a one-off local patch then; now a verb).

**Following a recording.** `session.step follow: tour:LABEL frames: N` applies
that tour's inputs for the frames stepped, as a replay would: from a spine
opened at a frame, it is "play the recording on from here". `inputs` is then an
overlay held on top for those frames (`follow: rec, inputs: [jumpfront]` holds
jump on top of the recording's own presses); without `inputs`, nothing is added,
and the session's held inputs are not used. A tour that pokes is followed with
its pokes (the session is then a cheat run, as an export says). The log has the
inputs, so `session.export` after a follow writes them as terms and replays to
the same hash (a test compares a follow with `tour run` of the same tour, and a
follow with an overlay with a hand-written branch). To change the recording's
*past* (the overlay a recording needs before the frame you open at), open with
`overlay`: `session.open from: tour:rec@3072 overlay: [jumpfront@2560-3000]`
loads the checkpoint before the overlay's first frame, replays to the frame with
the overlay's inputs on top and exports as a branch from the frame before the
overlay, the recording's own terms from there restated as the branch's.

**Checking it.** `make serve-check` starts the binary and plays an MCP client
against it on a real game: initialize, the tool list, a session opened at
power-on and stepped along a scene's recipe ends on the scene's recorded hash,
and so does one opened from the scene; mark, step, restore gives the mark's
hash; the exported tour, run by `tour run`, gives the session's hash; read;
render writes a PNG; `remodel call` over the socket gives the same envelope;
closing standard input stops the server and removes the socket (`MEASURE=1`
prints the speeds and memory). Without ROMs the unit tests cover the protocol,
the verb table, argument validation and the limits; the ROM tests
(`session::tests`) skip silently without them.

### Spines

A person's recording of a whole run (a tour from power-on; "Recording a tour")
is a **spine**: a session opens at any frame of it, branches with its own
inputs to look at what the recording never showed, and `session.export` writes
the branch as a tour (`from=LABEL@F`) that `tour run` replays to the same hash
and that `coverage` counts like any tour. Two things make that practical, both
made by one replay from power-on and kept in `out/GAME/spines/LABEL/`:

- **Checkpoints**, a machine state every N frames (default 600, about 1.4 MB
  each; 32 and 47 MB for a 19,368-frame run). `session.open from:
  tour:LABEL@F` loads the nearest one at or before F and steps the rest, so an
  open costs the load (about 0.1 s) and at most N frames of stepping, not the
  run from power-on. The first open of a spine makes them (one replay, with a
  warning saying so); a state that does not load (an older state format) falls
  back to the replay and drops the cache.
- **An index** of the game's named values (its value table, "Named values")
  every K frames (default 30): `index.tsv`, one row a sample, a column a value.
  Nothing in the code names a game's values; a game with a table is searchable,
  one without has an index of no columns.

Both are keyed by the tour's line and its `from=` parents' lines (and the
geometrizer, the file layout and, for the index, the value table), so a changed
recording or table makes the next use build them again. They are also keyed
by the build (`remodel --version`): a change to the emulator can change every
state after it, so the first use under a new build replays the spine once
and replaces them.

`remodel spine index LABEL [--tours FILE]... [--every N] [--index-every K]`
(`make spine-index SPINE=LABEL`) builds them. `remodel spine where LABEL
--near pos-x=12 --near pos-z=-4000 [--where screen=7] [--limit N] [--gap F]`
(`make spine-where`; the verbs `spine.index` and `spine.where` in a server)
answers from the index: with `--near`, the frames nearest the point (distance
over the named values, results at least `--gap` frames apart, default 90),
with only `--where` (`NAME OP VALUE`, OP `=` `!=` `>` `>=` `<` `<=`; a number may
be hex) the stretches of consecutive rows that match. Each result says the
`tour:LABEL@FRAME` to open. Asking needs no ROM once the index is made.

`--tours FILE` may be given more than once (`tour run`, `coverage`, `ram`,
`crawl`, `spine` and `serve`), so a branch tour whose spine is another file (a
person's recording, and a session's export of a branch from it) runs and counts
without copying lines between files. A branch's read map also records its
spine's line, so it counts as changed when the recording does.

Measured on Top Skater's Novice recording (19,368 frames, native geometrizer,
release build, this machine; the build of 32 checkpoints and 645 rows took 66
s, once), `session.open from: tour:novice-full@F`:

| F | from power-on | from a checkpoint (frame loaded, stepped) |
|---|---|---|
| 5,000 | 13.9 s | 0.91 s (4,800, 200) |
| 10,000 | 31.5 s | 1.51 s (9,600, 400) |
| 15,000 | 47.0 s | 0.12 s (15,000, 0) |

The state hashes are the same both ways (28af51daa696e03a, 310bd44b43178233,
d65955f4630b2a04). The cost left is stepping, about 290 frames a second on the
race screen; `--every 300` halves the worst case for twice the disk.

## Moves

A **move** is a short input span that recurs in a person's play (a steer, a
hop, a hop while steering) with the effect it was measured to have. `remodel
moves learn` cuts recordings into moves and measures them; the result is a
per-game table, `crates/romset/src/games/moves/GAME.txt`, that a session can
list (`session.moves`) and play (`session.step move=NAME`). It is plain
measurement of the person's own play: no model is trained, and the table is
derived from recordings, not from the ROM, so it is committed. Design and
numbers: [uplift/scenes-and-server.md](uplift/scenes-and-server.md), "Slice 5
as built".

```
remodel --game topskatr --jit moves learn --tours out/topskatr/tours/novice-full.txt out/topskatr/tours/expert-full.txt --out out/topskatr/moves.txt
make moves-learn MOVES_OPTS="--tours FILE... --out FILE"     # the same, through the memory cap
remodel --game topskatr moves check --tours out/topskatr/tours/hidden.txt --label secret-park-ride
```

**Learning.** (1) *Segment*: the recordings' input terms become runs; runs that
overlap in time are one cluster, the unit that recurs. A digital button is named
by how long it was held (`tap` up to 6 frames, `short` to 14, `hold` to 40,
`long`), an analog channel by direction, strength (`lo`, `mid`, `hi`: its share
of the full swing from the game's input table) and a duration bucket (5, 10, 20,
40, 80 or 160 frames): `steer-left-hi-20f`, `jumpfront-tap`,
`steer-left-hi-5f+jumptail-tap`. A chain of overlapping inputs over 160 frames is
driving, not a move. (2) *Measure*: one pass over the recording from the spine
checkpoint before its race stretch (`--screen`, default the named screen
`racing`). At each cluster's first frame the machine is copied and the copy runs
a window (the move's frames plus `--tail`, 60) with the move's inputs removed and
everything else as recorded; the recording's own run is the other half. The
difference in the named values at the window's end is the effect. Windows that
leave the race screen are dropped (the screen word reads 0 for a few frames now
and then, which is allowed). (3) *Tag*: each sample with whether the skater was
airborne, a speed band (terciles of the samples' own speeds, cutoffs in the
table) and the screen. (4) *Aggregate*: per move, one row for all samples and one
for each combination of conditions with at least `--min-samples` (3) samples of
its own; moves with fewer samples are dropped and counted.

Nothing in the code names a game: values are found by the names `screen`,
`speed`, `heading-x`, `heading-z`, `airborne`, `pos-x`, `pos-y`, `pos-z`,
`vel-x`, `vel-z` and `score` in the game's value table (a table without one just
has no effect on it), and inputs come from the game's input table.

**The table.** One row per move and conditions:
`NAME|INPUTS over N frames|conditions|effects|samples`, for example

```
steer-right-hi-5f|curving=0x10@0-4 over 5 frames|airborne=0,speed=low|w=65;dspeed=0[-0.01..0.15];dlat=-18.4[-45.5..8.5];...|11
```

INPUTS are tour terms with frames counted from the move's first frame;
conditions are `any` or `airborne=0|1`, `speed=low|mid|high`, `screen=NAME`;
effects are `NAME=median[min..max]` over the window `w` frames from the move's
start: `dspeed` (speed), `dyaw` (heading, degrees), `dpath` (direction of travel,
from `vel-x`/`vel-z`), `dair` (frames in the air), `dheight` (highest point),
`dscore`, and `dfwd`/`dlat` (where the skater ended along and across its
direction of travel at the start; `dlat` is towards +x when travelling along -z,
the skater's left). Each is the recording's own run less the run without the
move, so a steer that avoids a wall shows as a gain in speed; the effect is
relative to doing nothing, in the situations the person used it. `@speed-bands A
B` holds the band cutoffs. The table parses in `moves::parse_table`.

**In a session.** `session.moves` lists the moves with the row for the
conditions asked for: `where` is `current` (default: the session's airborne,
speed band and screen now, falling back to the overall row), `all`, or explicit
(`airborne=0,speed=mid`); `sort` orders by an effect (`-dlat` highest first).
`session.step move=NAME` (repeatable: a sequence) applies the moves' inputs in
place of held inputs, one after the other, and runs their frames. `wait-N` is N
frames of no input. Without `until` the sequence runs once. With `until` it
repeats until the condition holds or `frames` (default `--max-step`) are run, so
`step move=steer-right-hi-80f move=wait-30 until="distance pos-x,pos-z to X,Z lt
40"` is a search for a point; the condition is checked every frame, so a move can
stop half-way. Repeating a move with nothing between is that input held, so put
a `wait-N` between. The held inputs return after the step. The log records what
was applied, so `session.export` replays to the same hash. A step that begins on
the frame the session opened on runs one frame more (that frame keeps its start's
inputs). `serve --moves FILE` uses another table than the game's.

## What is built, what comes later

Built: the design above; named scenes and `scene render` (above); the live-session server (`remodel serve`, "Live sessions"); `remodel texmap` and `make texmap` (ID images,
texel positions, inventory, contact sheets, groups, JSON); the viewer
(phase 1); the project commands, the batch runner, the style processor,
text to tiles, surface variants, artworks (`art_` images, colour ramps, `bake`), the seam check, the quality gates (`asset check`, `pack check`), projects (`project init/status/approve/reject`, `pack build`, `pack resolve`, stacked packs), context bundles (`asset bundle`, `asset show`) and before and after
(phase 1b: render side and tooling only, no emulation or state hash is
touched). The catalogue (below) is built too: observing while playing and in
scripted runs, loads, report, viewer, glyph mapping, and the studio reading it.

Not built, roughly in this order:

1. **Before/after page**: the sheets in the viewer, side by side per frame
   (`studio compare` writes the sheets, from a run or from scenes).
2. **Live reload** (built 2026-11-23): the player watches the pack directory and swaps
   the changed image alone, about 0.15 s after the write (docs/play.md, "Texture packs";
   `remodel-play --scene NAME` starts from a scene). The pack page (a list of the pack's
   assets and their status in the player) is not built: [uplift/authoring.md](uplift/authoring.md).
3. **Pick in the player**: a mode that names the texture (and group) under
   the cursor in the running game, with the ID image drawn by the same
   renderer, adding it to the selection.
4. **Interactive editing** in the viewer: select, mark status, write a note,
   paste a prompt; stored in the project files.

## Looks: a pack plus a render profile

Textures alone only go so far; a style such as comic ink needs the picture
processed too. A **look** is a texture pack and a render profile shipped
together (a `look` file beside `pack.txt`, plain text, one parameter a
line), so "the Top Skater comic look" is one directory a player loads.

**Per-texture tags** in the pack, keyed by texture name like images and
material maps: toon steps (how many lighting bands), outline weight (0: no
outline, for HUD tiles, signs and text), rim light, emissive (self-lit:
ignores the game's lighting). The map's inventory is where an agent or
person decides the tags (a group gets one).

**Screen-space effect chain**, built from data the renderers already have:

- the **depth buffer** (`--depth`): silhouette outlines, fog, ambient
  occlusion, depth of field (photo mode has the last);
- the **separate lighting layer** of smooth shading (`model2::light`):
  toon-quantised lighting in 2-3 steps, halftone dots in the shadow step;
- the **per-pixel texture ID**: object-boundary outlines (an edge where
  the ID changes, thicker for a group boundary than inside a group) and
  per-texture effects (the tags above). This is the ID image `texmap`
  writes from captures; it is written so the same encoding and ID table
  can be produced **live by the GPU path** (an extra integer target with
  the texture key's ID, assigned the way `texmap`'s `Registry` does), so
  phase 2's outline pass reads it directly, in captures and in the running
  game;
- **motion vectors** from the temporal pass: speed lines and motion
  streaks scaled by screen-space velocity;
- the existing **live picture-style chain** (CRT, bloom, grading), which
  comes after.

**Tuning.** Live in the player (an Advanced page; the look file hot
reloads, like textures in phase 3) and from the CLI for agents (the same
parameters as `--look-set name=value`, drawn on captures so an agent can
render before/after without a window).

**Constraints.** Render only: no emulation or state-hash change, nothing
reads back into the game. Browser parity: effects are WGSL passes, so the
WebGPU build draws the same look. Depth-dependent effects need depth on;
without it a look falls back to the ID and lighting effects and says so.

**Out of scope for now**: model replacement (the pack format reserves
room for it, but games that rewrite geometry each frame make it hard) and
new geometry or particles.

**Phase 2 is built** (the look file, live ID target, ink outlines, toon
lighting with halftone, minimal speed lines, `make look-render`, live tuning
and hot reload in the player, the Comic picture style): see
docs/texture-packs.md, "Looks" and docs/enhancements.md, "Looks". Not
done: motion-driven speed lines, a browser look picker, tags set from the
viewer. Original plan: **the "comic" look for the Top Skater showcase**: ink outlines
from depth and texture-ID edges, toon lighting in 2-3 steps with halftone
in the shadow step, optional motion-driven speed lines, all as look-file
parameters. Phase 2 starts by producing the ID target live on the GPU and
the outline pass over it; the texmap inventory feeds the per-texture tags.

## Limits

- The map covers what the captured frames show. Textures drawn only between
  captures are not in it; capture more frames (`make capture`, or a
  `--capture` run with a smaller step) for more coverage.
- Groups are a heuristic (touching in one object block); they do not find
  parts of one model that are apart on screen. A seed to refine them by
  hand belongs in `selection.tsv`.
- Textures keep their identity by colour: the same texels drawn in another
  colour are another key, as in dumps.

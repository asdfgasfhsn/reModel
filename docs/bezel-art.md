# Bezel art: making frames

For people who make frames: the artwork round a game's picture
([bezels guide](bezels.md), [reference](bezels-reference.md)). This page is
the way from a prompt to a frame that is checked and seen in the player, with
the tools in `tools/bezel-art/`. Each step has a make target and a short
worked example.

```
prompt  ->  make bezel-gen  ->  make bezel-cut  ->  make bezel-sidecar  ->  remodel bezel check  ->  make bezel-sheet
 text        an image           a frame with a       the .txt beside it,     what the player will     the frame in the
             (out/bezel-art/    see-through window   in the final syntax     make of it               player, three shapes
             gen/NAME.png)      and glass                                                              idle and in play
```

The prompts and the recipes (one small file a frame, below) are in git.
Everything made is not: generated images, cut frames and contact sheets go
to `out/bezel-art/` and `out/scratch/bezel-sheet/`, which are git-ignored.
The recipes and prompts of the showcase frames made for the 0.22.0 work are in
`tools/bezel-art/recipes/` and `tools/bezel-art/prompts/`; the frames' art
itself goes in `assets/bezels` once it is approved.

The tools are standard-library Python 3 and ImageMagick (`magick`, or
`convert` and `identify` of ImageMagick 6). The sheet also needs `sway` and a
built player. Run them through `make` from the source tree.

## Prompt rules

A prompt is a text file, `tools/bezel-art/prompts/NAME.prompt`. The shipped
ones are the model; read one first. What a frame prompt must say:

- **Layout.** A wide image (16:9). The screen opening is a 4:3 rectangle with
  slightly rounded corners, 54 percent of the image's width and 72 percent of
  its height, centred across and with its top edge 5 percent from the top
  (at 1672x941 that is about 903x677 pixels, at x 384, y 47). The opening is
  flat pure black and empty: the game is drawn there. Say where the controls,
  rails, lamps and side art are, round it. Seen straight on, flat,
  symmetrical, no perspective.
- **Lamps drawn switched off.** Anything meant to light up (a lamp, a
  button's cap, a light bar) is drawn dark: the player adds the light
  ([Place the lamps](#place-the-lamps)). A lamp drawn lit stays lit.
- **See-through parts as plain black.** Where the picture's own light should
  show through (a night sky, the dark between timbers), ask for plain flat
  pure black; [the cut](#cut-it) makes it see-through.
- **No text, letters, numbers, logos, brand marks, signage, stickers with
  writing, or recognisable characters.** Nothing taken from a game, its
  cabinet or its flyer, and nothing from a real product or film. Original
  design only: end the prompt with "Original design, not based on any
  existing game, cabinet, film or product." This is the rule for the posters
  and the built-in bezels too (`assets/posters/README.md`,
  `assets/bezels/README.md`). A test checks the shipped prompts for it.

Keep each image's prompt with its recipe: the generator records the prompt
used next to the output ([Generate](#generate-the-art)).

## Generate the art

```
make bezel-gen NAME=topskatr-park
make bezel-gen NAME=topskatr-park BACKEND=openai
```

This reads `tools/bezel-art/prompts/topskatr-park.prompt` (`PROMPT=FILE` for
another file) and writes `out/bezel-art/gen/topskatr-park.png` and, beside it,
`topskatr-park.png.gen.txt`: the backend, the date, the service's address and
model for an API backend, and the prompt. A key is never written there or
anywhere else. `BEZEL_GEN_BACKEND=NAME` sets the default backend, which is
`codex`.

**A hosted backend sends the prompt, and nothing else, to that service**: the
prompt text and the key in the request's header. Nothing from your data
folder, your ROMs or your machine is sent. With `codex` the prompt goes to
whatever the Codex CLI is configured to use.

What comes back is not trusted: a returned image link is fetched only over
https (or from this machine), a redirect keeps the key to the host it was sent
to and never goes to a `file:` or plain-http address, every answer is read up
to 64 MB, and the bytes must start as a PNG, WebP or JPEG. The file is named
by what it is, so a WebP answer is `NAME.webp` (the path is printed; point the
recipe's `source` at it), and anything else is refused with nothing written.
`bezel-cut` gives ImageMagick the type it found (`png:`, `webp:` or `jpeg:`),
so a file named `.png` that is really an SVG never reaches it.

| Backend | What it does | Environment | Example |
|---|---|---|---|
| `codex` | the Codex CLI's image generation (`codex exec`), run in `out/bezel-art/gen/` | what `codex` itself needs | `make bezel-gen NAME=vf2-arena` |
| `openai` | any OpenAI-compatible images API: `POST {BASE_URL}/images/generations` | `BEZEL_GEN_BASE_URL` (default `https://api.openai.com/v1`); `BEZEL_GEN_API_KEY`, else `OPENAI_API_KEY`; `BEZEL_GEN_MODEL`; optional `BEZEL_GEN_SIZE`, `BEZEL_GEN_QUALITY` | `BEZEL_GEN_MODEL=gpt-image-1 BEZEL_GEN_SIZE=1536x1024 make bezel-gen NAME=vf2-arena BACKEND=openai` |
| `openrouter` | OpenRouter's images endpoint: `POST https://openrouter.ai/api/v1/images` | `OPENROUTER_API_KEY`; `BEZEL_GEN_MODEL` (required); optional `BEZEL_GEN_ASPECT` (default `16:9`), `BEZEL_GEN_SIZE`, `BEZEL_GEN_QUALITY` | `BEZEL_GEN_MODEL=vendor/image-model make bezel-gen NAME=vf2-arena BACKEND=openrouter` |
| `comfyui` | a ComfyUI server: queue a workflow, wait, fetch the image | `BEZEL_GEN_COMFYUI_WORKFLOW` (an API-format workflow whose prompt text is `__PROMPT__`); `BEZEL_GEN_COMFYUI_URL` (default `http://127.0.0.1:8188`); optional `BEZEL_GEN_TIMEOUT` seconds (900) | `BEZEL_GEN_COMFYUI_WORKFLOW=flow.json make bezel-gen NAME=vf2-arena BACKEND=comfyui` |

If `codex` is a shim that cannot run (a version manager's "shim fallback recursion" error), put the real binary
first on `PATH`, or give the whole command as `BEZEL_GEN_CMD_CODEX` (below).

Notes on the three API backends:

- The `openai` backend covers any server that speaks that API, local or
  hosted, by changing `BEZEL_GEN_BASE_URL`
  (`BEZEL_GEN_BASE_URL=http://127.0.0.1:8080/v1`). A server at another address
  than the default can be used with no key; the default one asks for one. The
  answer may hold the image as `b64_json` or as a `url` (downloaded with no
  key sent); both are read. `BEZEL_GEN_MODEL` is sent when set and left out
  when not, for a server that has one model.
- The `openrouter` backend follows OpenRouter's published image generation
  page (<https://openrouter.ai/docs/features/multimodal/image-generation>),
  which has image models reached by the images endpoint, with `data[]` holding
  `b64_json` or `url`, not through chat completions.
- Keys come from the environment only. The tools never print them, and an
  error from a service has the key and any `Authorization` header removed
  before it is shown. A missing key is an error naming the variable.
- The size of what comes back is the service's: the cut reads whatever size
  the image is, and the prompt's proportions hold at any size.

**Other backends.** A backend is a command template: shell text run in the
output's folder with `PROMPT_FILE` (the prompt file), `OUT` (the output path)
and `OUT_NAME` (its file name) in the environment. It must write `OUT`. Add
one as a line `NAME = TEMPLATE` in `tools/bezel-art/backends.txt` (the file is
read if it is there; `#` starts a comment), or in the environment as
`BEZEL_GEN_CMD_NAME`:

```
mytool = mytool --prompt-file "$PROMPT_FILE" --output "$OUT"
BEZEL_GEN_CMD_MYTOOL='mytool --prompt-file "$PROMPT_FILE" --output "$OUT"' make bezel-gen NAME=vf2-arena BACKEND=mytool
```

The command's output goes to `OUT.log`. A command that fails, or that
leaves no `OUT`, is an error naming that log.

## Cut it

```
make bezel-cut RECIPE=topskatr-park
```

A recipe is one file, `tools/bezel-art/recipes/NAME.recipe` (`RECIPE` may
also be a path). It is `key = value` lines, `#` for comments. This is the
shipped one for the skate park frame, cut at 1672x941:

```
game   = topskatr
source = gen/topskatr-park.png
window = 384,46,905,679
key = 0,0,384,790
key = 1289,0,1672,790
key = 384,0,1289,46
key = 384,725,1289,790
```

`source` is relative to `out/bezel-art/` (or absolute). The cut writes
`out/bezel-art/frames/NAME/topskatr.webp`: the picture with its alpha made:

- the **window** is cleared: a rounded rectangle at `window = x,y,w,h`, in
  the picture's pixels (measure it in an image editor, or
  `magick identify`). Its corner radius is measured from the art's own
  corner, or set with `radius = N`;
- **glass**: where the art is black it is made see-through, so the game's
  glow shows through (a night sky, the dark of a tunnel). Black is where the
  brightest of red, green and blue is under `t0` (default 10); it is fully
  solid above `t1` (default 38), with a smooth ramp between. Glass is made
  inside each `key = x0,y0,x1,y1` rectangle, and from each `flood = x,y`
  point outwards through connected black. `floor = A` keeps glass that opaque
  (0 to 1, default 0). `below = x0,y0,x1,y1` makes everything under the
  first two lit pixels in a row of each column solid again (a crowd or rocks that must not
  be glass); `ct` (default 10) is what counts as lit there; `close = N`
  keeps dark things among lit detail solid.
- `squeeze = F` first scales the width by F (a source made too wide or too
  narrow for its window). Coordinates in the recipe are then in the
  squeezed picture.

The file name is the recipe's `name`, else its `game`, else the recipe's own
name: it is the name the player looks up (`topskatr`; see
[Check it](#check-it)). Two recipes for one game (`topskatr-park`,
`topskatr-deck`) give two frames in two folders.

Check the cut by looking at it (an image viewer that shows alpha, or the
contact sheet below), and say what is wrong in the recipe, not in the output.

## Place the lamps

A lamp is a lit shape the player adds over the frame at a place in the art:
`lamp = NAME x,y,w,h COLOUR` in the sidecar
([Surround layers](bezels-reference.md#surround-layers)). In a recipe each lamp
line also says what lights it:

```
lamp = fl1 97,7,56,56 #dff0ff steady 0.75
lamp = start 1165,825,50,46 #f4f6ff start 0.3 1
lamp = view1 300,1000,60,60 #ff4a4a view1
```

The rectangle is in the frame's pixels (after `squeeze`), over what the
artwork drew switched off. A lamp whose rectangle is over the game's picture
is cut to the part outside it; a lamp wholly inside is put out. Up to 32
lamps. The last word is:

| What | Meaning |
|---|---|
| `steady N` | a constant brightness N (0 to 1) |
| `none` | no generated bind: the recipe's own `bind =` lines drive the lamp (a lamp with no WHAT is `steady 0.5`) |
| `start [LO HI]` | the cabinet's start lamp: the game's `lamp.start` where its table has it, else the start button, from LO to HI (default 0.3 to 1) |
| `view1` to `view4`, `start2`, `leader`, `danger`, `brake`, `winner1`, `winner2` | the game's own lamp of that name where its table has it. `view1` to `view4` fall back to the button of that name; the others have no control to fall back to and become steady 0.3 |
| `playing [LO HI]` | lit while a credit is in play (`game.playing`), else the start button |

Other recipe lines set the frame's layers and signals:

| Key | Meaning |
|---|---|
| `streaks = speed` | streaks that follow the game's speed (`game.speed`), else the accelerator (`input.gas`) |
| `streaks = gas`, `streaks = steady N` | the accelerator only; a constant rate |
| `spill = time_low`, `spill = playing`, `spill = steady N` | brighten the glow when the clock is low; with a credit in play; a constant |
| `layer`, `keep`, `extend`, `extend_max`, `wing`, `lighting`, `wide`, `stretch`, `marquee`, `light_mask` | written to the sidecar as they are ([Sidecar reference](bezels-reference.md#sidecar-reference)); `streaks` adds `layer = streaks`. A wing made by outpainting the frame's art takes `seamless` (`wing = left FILE seamless`): it is drawn at the frame's scale and rows with no join shadow, so the art continues across the join |
| `bind = ...` | written as it is, after the generated ones |

`game = SET` names the game the signals are asked of; `GAME=SET` on the make
command line overrides it. A recipe is for one game's signals, but the frame
can be named `kind-<cabinet>` or `default` to serve more
([Which frame is used](bezels-reference.md#which-frame-is-used)); then
`remodel bezel check` says which games of that scope have each signal.

## Write the sidecar

```
make bezel-sidecar RECIPE=topskatr-park
```

This writes `out/bezel-art/frames/NAME/topskatr.txt` in the final
[sidecar syntax](bezels-reference.md#sidecar-reference) and then runs
`remodel bezel check` on the frame. It asks `remodel bezel signals SET` for
the signals the game's table provides and uses them where they exist:

- a lamp follows the game's own lamp output (`lamp.start`, `lamp.view1`);
- streaks follow `game.speed`;
- a binding falls to the controls (`input.*`) only where the game has no
  such signal, and the sidecar says so in a note when it does. The format has
  no constant, so a `steady` value is a bind whose two outputs are equal
  (`bind = fl1 input.start 0 1 0.75 0.75`).

For Top Skater, whose table has the speed, the clock, the play gate and the
wipe-out but no lamp outputs, a lamp that asks for `start` falls to the
control, and the tool says so:

```
note: start: lamp.start is not in the game's table: the control input.start stands in
```

The sidecar's `window` line is written when the recipe has glass (`key`,
`flood` or `below`): glass can touch the window in the alpha, and the player
would take the whole joined area for the window. It cuts the window out
with square corners. Set `window_in_sidecar = no` or `yes` to decide it. The
sidecar says it was written from the recipe: change the recipe, run it
again.

## Mark the spans a wide picture may use

With Frame fit on Follow picture (the default) the player widens the frame's window to the
picture's shape without stretching the art. It needs to know which parts of the borders are
plain enough to repeat. Add `extend` lines to the sidecar, in the art's pixels across, each
span inside the window's columns:

    extend = top 492-552, 1110-1158          # fold (the default): mirrored back and forth
    extend = top 556-680, 932-1056 tile      # each span is one whole period, repeated
    extend = bottom 405-525, 1115-1225
    extend = 725-772 725-876 tile            # a band of its own rows, Y0-Y1 first

Give the top and the bottom each at least one span; a frame missing either stays as made. Use
fold for plain metal, concrete, wood; tile for a pattern that repeats exactly (checker squares,
a speaker and the beam to the next). For a pattern that runs from post to post (a checker strip)
give its rows a band of their own and two tile spans, one starting at the left post and one ending
at the right, each whole periods: what does not make a whole period is then cut at the posts (a third span would be cut between them). Keep lamps and images wholly inside or outside a span,
and on the same side of every span in the rows they cover. Leave a plain stretch of the top
beam and of the deck either side of the centre feature, and draw floors without perspective
lines, so the folds do not show. `extend_max = 21:9` caps the shape. `remodel bezel check FRAME
--placement 3440x1440 --wide follow --aspect fit` prints the widened geometry (`extension`).
`remodel bezel check` also warns of widths the spans cannot reach (more than two art pixels
in a row): usually a tile period longer than the folds can cover.

## Allow for a taller window

In a window taller than 16:9 the frame stands on the bottom edge, with the spare height above
it, so draw the art to the image's bottom edge. Where the outer ends of the sides are plain
enough to lose, say how many art pixels each side can spare:

    trim = 220

The player then scales the frame up into the spare height and lets that much run off each side
([Windows taller than 16:9](bezels-reference.md#windows-taller-than-169)). Stop short of the
first lamp or image: `remodel bezel check` errors on one inside the trim. Look at the result in
a 16:10 window (`remodel bezel check FRAME --placement 1512x982` gives the rectangles: a
negative `frame.x` is what is cut).

## Check it

```
remodel bezel check out/bezel-art/frames/topskatr-park/topskatr.webp --game topskatr
remodel bezel check frames/daytona.png --game daytona
```

`remodel bezel check PATH [--game SET]` reads a frame and the `.txt` beside it
with the player's own code (it needs no ROM and no GPU), and says what the
player will make of them. `PATH` may be the image or its `.txt`; more than one
path may be given. `--placement WxH` is a different output, described under
"Placement" below. The report has:

- **name**: whether the file name is looked up: a set name,
  `kind-<cabinet>` with a cabinet slug (`kind-driving`, `kind-handlebar`,
  `kind-ride-on`, `kind-gun`, `kind-twin-stick`, `kind-stick-and-buttons`,
  `kind-flight-stick`, `kind-special`), `board-<slug>` (`board-model2`,
  `board-model2-original`, `board-model2a`, `board-model2b`,
  `board-model2c`) or `default`. A name that is none of these is a warning
  (it can still be picked in the Frame row). A `kind-` or `board-` name with
  a wrong slug is an error;
- **image**: its size and type, and the size limits: over 16384 a side or 64
  million pixels is an error (the player refuses it), over 4096 a side is a
  warning (it is scaled down once on loading); a JPEG is an error;
- **window**: where it is, how it was found (the alpha, or the sidecar's
  `window`), its corner radius, its share of the frame and its shape; a shape
  under 0.2 or over 8 is an error;
- **sidecar**: each line the player would log and skip (an unknown key, a bad
  value, an entry over the limits) is an error; an unknown signal in a `bind`
  is an error;
- **trim**: a lamp or image box inside it, or a trim that reaches the window, is an error;
- **lighting**, **keep** spans (a span past the image's width is a warning),
  **layers**, the **wing**, **marquee** and **light mask** files (missing, or a
  shape they may not have, is an error);
- **lamps**: each rectangle and colour, with a warning for a lamp that has no
  bind (it stays off), leaves the image, or lies over the window;
- **binds**: each one with its range, smoothing and where its signal comes
  from. With `--game SET` (or a file named for a set) each is checked against
  that game's table: a signal the table does not provide is a warning (the
  bind is skipped in that game), and a target none of whose binds the game
  can serve is a warning. For `kind-<cabinet>`, `board-...` and `default` the
  games of that scope are counted instead. `input.*` signals are the
  controls and are in every game.

It exits with 1 when there is an error, 2 when the command is misused (a
flag with no value, no path), else 0. `make bezel-sidecar RECIPE=topskatr-park`
(after `make bezel-gen NAME=topskatr-park` and `make bezel-cut
RECIPE=topskatr-park`) writes the sidecar and runs the check on it; the report
for that recipe, with the middle of the lamp and bind lists left out, is:

```
$ remodel bezel check out/bezel-art/frames/topskatr-park/topskatr.webp --game topskatr
out/bezel-art/frames/topskatr-park/topskatr.webp
  name: topskatr is a set name; looked up for topskatr and, after a file of their own, for the clones and versions that have topskatr as their parent or title
  image: 1672x941 WebP
  window: x 384..1289, y 46..725 (905x679), shape 1.33, from the window line of topskatr.txt, square corners
  ...
  signals checked against topskatr's table (named by --game)
  binds (12 of 32):
    streaks <- input.start  0..1 -> 0.35..0.35  [controls]  (a steady value: out_lo = out_hi)
    ...
    start <- input.start  0..1 -> 0.3..1 smooth 80  [controls]
    ...
0 errors, 0 warnings
```

Top Skater's table has no lamp outputs, so the recipe's `lamp.start` is
replaced by `input.start` (the sidecar tool says so), and the recipe's
steady streaks are a steady value. The image is what you generate: it
differs from run to run, so the window and sizes above are those of the one
this was made from.

### Placement

`remodel bezel check PATH --placement WxH [--aspect fit|4:3|16:9|N] [--wide follow|made|frame|hide] [--fill auto|dark|spill|wings]`
prints no report: it prints one line of JSON, where the player draws the
frame in a window of that size (one frame; `PATH` may be the image or its
`.txt`; `--game` is refused). It uses the player's own layout code, including
the marquee's offset, and reads the wing and marquee pictures with the
player's shape checks, so a tool that draws on the frame (the release video's
lamp markers) need not repeat the rules. Options are checked before the frame
is read (exit 2 for misuse); a frame that cannot be read exits 1. The options
are the player's rows: `--aspect` the Screen shape row (`fit` is Fill the screen, the default; a number is
a picture shape and is not held to the player's 4:3 to 32:9 range),
`--wide` the Frame fit row (default `follow`; `stretch` is read as `follow`), `--fill` the Side fill row
(`bezel_fill`, default `auto`; `glow` is accepted for `spill`).

The keys are a stable contract. Rectangles are `{x, y, w, h}` in window pixels. In a window
taller than 16:9 the frame is on the bottom edge, and with a `trim` its `x` may be negative.

| Key | Meaning |
|---|---|
| `screen` | `{w, h}`, the window |
| `picture_aspect` | the picture's shape asked for by Screen shape, before the frame has its say |
| `wide` | the Frame fit choice: `follow`, `made`, `frame` or `hide` |
| `fit` | `follow` (the window was widened), `made` or `plain` (`plain` is `--wide frame`: the generated frame). `null` with `--wide hide` when the picture's shape is not the frame's: no frame is drawn, and only `screen`, `picture_aspect`, `wide` and `fit` are given (so no `picture` either) |
| `capped` | the picture was held short of the shape asked for (by more than two art pixels of the window's height): As made, no spans, or past the widening limit |
| `extension` | only with `fit` `follow`: `art_px` (art pixels added to the window's width), `scale` (window pixels an art pixel), `window_shape` (the widened window, width over height) and `rows`, each `{y: [top, bottom], art_y: [top, bottom], edges: [[x, art x], ...]}`: the pieces a row of art is drawn in, left to right (art x running backwards is a folded span; two edges at one x are a jump) |
| `wings` | the wings are drawn: the fill is Wings (Side fill, else the sidecar's `wide = wings`), a wing loaded and its shape accepted, and the picture capped or at least 5% of the width free each side |
| `marquee` | the marquee is drawn (wings, and capped or 20% free each side; where the picture is asked to fill the window, or the frame leaves under 5% each side, only if the frame leaves the height free) |
| `top` | pixels reserved above the frame for the marquee (0 without one); `frame` and `picture` are laid out below it |
| `frame`, `picture` | the frame's outer rectangle and the game picture |
| `lamps`, `images` | name to rectangle; a lamp the picture overlaps is cut as the player cuts it, one wholly inside it is left out; none with `fit` `plain` |
| `wing_boxes` | names of the lamps and images on a wing's picture, which are not placed |

The wings and the marquee themselves are not given as rectangles.

## See it in the player

```
make bezel-sheet RECIPE=topskatr-park
make bezel-sheet DIR=out/bezel-art/frames/topskatr-park
```

This draws each frame in the player on a private headless sway (no window on
your desktop, its own data folder, never yours) at 1440x1080 (4:3),
1920x1080 and 2560x1080, idle (the attract mode) and in play (the game's
`coin-start`), with the frame and the edge glow on, and builds
`out/scratch/bezel-sheet/NAME-STAMP/index.html`, a page with one row per frame
and a picture for each shape and state. It needs the game's ROM set and
`sway`; it takes the render lock like the other GPU targets.

`DIR=` draws every PNG and WebP in a folder; one not named for a set needs
`GAME=SET`. `SHEET_OPTS` takes `--frames N` (in play; 3000, or the recipe's
`frames = N`), `--idle-frames N` (300, or `idle_frames`) and
`--sizes 1920x1080,2560x1080` (a size may end in `/16:9`, as `2560x1080/16:9`, to draw the picture at Screen shape 16:9 there) and
`--play-input SCRIPT` (what the in-play shots do, a script such as `coin-start,gas=0xff@2300-99999` or a file holding one,
instead of `coin-start`: the racers want the accelerator held). A shape that failed says so in its cell, with
the log beside the page.

When a frame is right, put its image and `.txt` in the `bezels` folder of the
data folder ([the guide](bezels.md#make-your-first-frame)). Frames are not
added to the repository.

## The tools' own checks

`make bezel-art-test` runs the tools' tests (part of `make check`): the recipe
reader, the sidecars it gives, each backend's request and response on canned
JSON (no network, no key in any message), a command backend, and a cut of an
image made at test time. It needs no ROM or GPU, and skips the cut when
ImageMagick is missing.

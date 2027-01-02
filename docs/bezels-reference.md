# Bezels: reference

The exact rules for bezels: which file is used, what a frame's text file can
say, how the picture is fitted and lit, the signals a frame can follow, and
the limits. For turning a bezel on, making a first frame and fixing one that
does not show, start with the [bezels guide](bezels.md).

Contents: [What is drawn](#what-is-drawn) · [Bezel settings](#bezel-settings) ·
[Which frame is used](#which-frame-is-used) · [Frame files](#frame-files) ·
[Sidecar reference](#sidecar-reference) ·
[Picture shapes and ultra-wide displays](#picture-shapes-and-ultra-wide-displays) ·
[Bezel lighting](#bezel-lighting) · [Surround layers](#surround-layers) ·
[Flash limits](#flash-limits) · [Costs and limits](#costs-and-limits) ·
[Covers](#covers)

## What is drawn


A bezel is artwork round or beside the game's picture. Four things can be
drawn there, and the **Frame** and **Edge glow** rows of the Picture page
(below) pick which. **Frame** alone decides whether art is drawn:

- **A built-in frame** (Frame Auto with no frame file of yours, or picked as
  `built-in: NAME`): Top Skater, Rail Chase 2, Virtua Fighter 2, the driving
  cabinets and the light-gun games have one. It is drawn as a frame of your
  own is.
- **The default frame** (Frame Auto, for a game with none of those): `remodel`,
  a midnight blue cabinet, or `sunburst`, a cream one, in the Three inks look. Behind Enemy Lines has none: it draws its own border.
- **Your own frame** (Frame Auto or a file): a PNG or WebP with a see-through
  window the game shows in, drawn at any picture shape, including a window
  4:3 or taller. It replaces the built-in frame. The [guide](bezels.md#make-your-first-frame) says how
  to make one.
- **The edge glow** (Edge glow On, or Auto with a frame whose sidecar asks
  for layers): the game's own picture carried outwards, behind any frame
  ("Surround layers", below).

All of it is drawn by one wgpu pass over the window, after the game's picture
and before the menu, and it is only drawn: emulation, the HUD and the light
guns see the picture rectangle, the area round it still counts as off the
screen, and state hashes are the same with any of it on or off. None of it
is drawn on the two machines of a same-screen link or in the launcher's previews,
photo mode paints none of it, and the web build has none. A game played alone
and one played over the network (`--host`, `--join`) draw it: each machine
reads its own copy of the game's state and draws for itself, and nothing about
it is sent.

## Bezel settings

The Picture page of the Esc menu (and of System settings) has a Shape and frame
group with four rows, **Screen shape**, **Frame**, **Edge glow** and **Frame
lighting**, and the Advanced page has a Frame group with **Frame fit** and
**Side fill**. The rows are always there and always in this order, so that on a
pad each row is always where it was.

- **Screen shape** (also under Settings, Picture): 4:3, 16:9 or Fill the
  screen, the shape of the game's picture and so of the frame ("Picture
  shapes", below). Key `wide` (`false`, `16:9`, `true`), `--aspect
  4:3|16:9|fit`. On the Picture page a line under the row says when what is drawn
  differs; Settings, Picture adds that sentence to the row's help.
- **Frame**: Off, Auto (the lookup in "Which frame is used"), one of the
  files found that apply to this game, or one of the built-in frames that do
  (`built-in: NAME`). Auto's value says what it found: "Auto: daytona.png",
  "Auto: Driving cabinet (built-in)", or "Auto: none", also when Frame fit is
  No frame when wide and the picture's shape hides the frame. Keys `bezel =
  true|false` (`on` and `auto` also read as true, `off` as false; `--bezel
  on|off|auto`) and `bezel_frame = NAME` (a plain file name in the bezels
  folder, or `built-in: NAME`; empty for Auto; `--bezel NAME` sets both).
- **Edge glow**: Auto (the default), On or Off: the game's own picture
  carried outwards as light (the spill, and the streaks a frame's sidecar
  adds), behind any frame. Auto draws what the frame in use asks for with
  `layer = ...` lines (as if Edge glow were On for that frame, but only the
  layers it names: a frame that asks only for streaks gets no spill rows),
  and nothing when the frame asks for none or there is no frame. On draws the glow with any frame, the spill as rows
  unless a `layer` line says otherwise; Off draws none, even what a frame
  asks for. Key `edge_glow = auto|on|off` (a file without the key is auto),
  `--edge-glow auto|on|off`.
- **Frame lighting**: Auto, Off, Subtle, Cabinet, Showroom ("Bezel
  lighting", below). It lights whatever Frame draws.
  Key `lighting = auto|off|subtle|cabinet|showroom` (`auto`, the default, is
  the frame's own suggestion, else Subtle; the row says which, as "Auto
  (Subtle)"), `--lighting`.
- **Frame fit** (Advanced; was Wide picture): Follow picture (the default), As
  made, Plain frame, No frame when wide ("Picture shapes", below). Applies to
  frames, yours and built-in. Key `bezel_wide = follow|made|frame|hide`
  (default `follow`), `--bezel-wide`. The retired `stretch` is still read, as
  `follow`.
- **Side fill** (Advanced): Auto, Dark, Glow, Wings: what fills the sides of an
  ultra-wide display beside the frame ("Picture shapes and ultra-wide
  displays"). Auto is the frame's own `wide`, else Glow where a spill is drawn
  for the frame, else Dark (the row says which, as "Auto (Glow)"). Wings is
  offered only when the frame has a wing loaded (in System settings always);
  chosen with none loaded it acts as Auto. It does not depend on the window's
  shape, so it is there before going fullscreen. Key `bezel_fill =
  auto|dark|spill|wings` (`spill` is the Glow choice), `--bezel-fill`.

A row that cannot do anything right now stays in its place, dimmed, with no
arrows, and its value says why; what it holds is kept and comes back when
the row applies again. The reasons, first match wins:

| Row | Reason shown | When |
|---|---|---|
| Frame lighting | Frame is off | Frame is Off |
| Frame lighting | Unavailable | the window's surface cannot be copied from (the lighting reads the picture through a copy; see "Costs and limits") |
| Frame fit | Frame is off | Frame is Off |
| Frame fit | No bezel in use | no frame is in use, yours or built in: none applies to the game at this screen shape, or the lookup is still running |
| Side fill | Frame is off, No bezel in use | as Frame fit |
| Side fill | No frame when wide | Frame fit is No frame when wide |

Edge glow is never dimmed. In System settings there is no game to ask, so
only Frame Off dims the rows under it. The six keys (`bezel`, `bezel_frame`,
`bezel_wide`, `bezel_fill`, `edge_glow`, `lighting`) are the player's whatever
the picture style: choosing a style does not set them, and the Picture page's
reset drops them with the rest.

*Going back to 0.21.x.* A 0.21.x build ignores `wide = 16:9` and the six keys
above, and the next time it saves a game's settings file it drops them from
that file; settings written in 0.22.0 do not survive a run of the older build.

## Which frame is used

**Where.** Frames go in `<data>/bezels/` (the data folder is as in "Files" in docs/play.md). With Frame not Off and a game played alone or over the network,
the player looks for the first of these that exists, each as `.png`, `.webp`,
`.jpg` or `.jpeg`. They are the same scopes, in the same order, as the
settings files (see "Files" in docs/play.md):

1. `<set>`: one game (`daytona.png`); then its parent set, then its title (a
   version of a game uses the game's; this step is for frames and covers, not
   settings)
2. `kind-<cabinet>`: the game's cabinet (`kind-driving`, `kind-handlebar`,
   `kind-ride-on`, `kind-gun`, `kind-twin-stick`, `kind-stick-and-buttons`,
   `kind-flight-stick`, `kind-special`)
3. `board-<revision>`: the game's board revision (`board-model2-original`,
   `board-model2a`, `board-model2b`, `board-model2c`)
4. `board-model2` (or `board-model3`): every game of the family
5. `default`

A frame you pick for the game in the menu (or `--bezel FILE`) comes before
all of these, and any file name works for it; if it is not in the folder,
or cannot be used, the lookup above goes on without it. With none of your
files found, the **built-in frames** are tried by the same five steps (their
names are in the next paragraph), and with none of those the look's default
frame, `remodel` or `sunburst`. Your files always come first: a `default.png` of yours beats a
built-in frame made for the game itself.

**Built-in frames.** Eleven frames are built into the player
(`assets/bezels/frames/`, embedded by `crates/play/build.rs`), so they work
with nothing in the bezels folder: `topskatr` (Top Skater), `rchase2` (Rail
Chase 2) and `vf2` (Virtua Fighter 2) for those games, and `kind-driving` and
`kind-gun` for every driving cabinet (Daytona USA, Sega Rally, Indianapolis
500, the touring car games, ...) and every light-gun game that has no frame of
its own. `remodel` (a midnight blue cabinet with light tubes), `summit` (a steel
upright with mountains), `candy` (a cream sit-down cabinet) and `thunder` (a
black upright with lightning side art), `sunburst` (a cream
cabinet with a running light) and `zap` (a navy upright with stickers) fit any game: every game's Bezel row lists
them, last, and so does Settings for all games. Auto takes `remodel` (`sunburst`
in the Three inks look) for a game with no other, and the rest only when picked. They are all ordinary frames with `.txt` sidecars (lamps, bindings,
lighting), drawn and lit like yours. The Frame row lists them after your files
as `built-in: NAME`, and Auto says `Auto (built-in: NAME)` when it uses one.
Pick one by name (`bezel_frame = built-in: topskatr`) or pick a file of your
own, which always wins, or Off. To change one, copy it from the repository
folder into the bezels folder under the name you want (a file of yours with
the same scope name replaces it). How they were made is in
`assets/bezels/README.md`.

**Names for the Daytona USA example.** The game's chain is, best first:
`daytona`, `kind-driving`, `board-model2-original`, `board-model2`,
`default`. The player tries each name with `.png`, `.webp`, `.jpg` and
`.jpeg` in that order and uses the first file it can load as a frame; one it
cannot (a JPEG, a PNG with no see-through window, a file that is not an
image) is skipped with the reason logged, and the next extension, then the
next name, is tried. A version of a game (a clone) tries its own name, then
its parent set, then its title, before the rest of the chain (those two
steps are for frames and covers; settings scopes have no parent step). The
rest of the names and their order are the settings scopes (`scopes/` in the
data folder, "Files" in docs/play.md), so a frame can be kept for exactly the
games a setting can.

The cabinet kind names, from the game's own data: `kind-driving`,
`kind-handlebar`, `kind-ride-on`, `kind-gun`, `kind-twin-stick`,
`kind-stick-and-buttons`, `kind-flight-stick`, `kind-special`. The board
names: `board-model2` is every game of the Model 2 family, and the revisions
are `board-model2-original`, `board-model2a`, `board-model2b`,
`board-model2c`. A game whose revision is not confirmed has no revision step.

**Model 3 sets** (this branch) look their frames up the same way, by the same
code (`romset::scopes::GameKey::of_set`, from the set's catalogue entry): the
set's own name (`scud.png`; its settings are in `model3/scud/`, but a frame is
plain `scud`: no set name is both a Model 2 and a Model 3 set's), then its
title for a version (`scuda` tries `scud`), its title's cabinet kind
(`kind-driving` for Scud Race, Daytona USA 2, Sega Rally 2, Le Mans 24;
`kind-handlebar` for Harley-Davidson; `kind-stick-and-buttons` for Virtua
Fighter 3), `board-model3` (every Model 3 set: the board revisions have no
scope yet) and `default`. So the built-in `kind-driving` frame is drawn for
the Model 3 driving games by default, as for Model 2's, lit by their own
signals (below). `remodel bezel check` and `remodel bezel signals` take a Model
3 set's name too.

## Frame files

**File rules.**

- PNG or WebP, with alpha. A JPEG has no alpha, so it cannot be a frame: it
  is skipped, with the reason logged, and the menu does not list it.
- The window is the bounding box of one see-through area (alpha under 50%):
  by preference the one that holds the image's centre, then one clear of the
  image's edge (transparent padding outside a frame is not its window), then
  the largest. Its corner radius is read from the art. A PNG or WebP with no
  see-through area is skipped, unless its sidecar gives `window`.
- A window whose shape (width over height) is under 0.2 or over 8 is
  refused, and so is a `window` line that lies outside the picture.
- Frames over 4096 pixels on a side are scaled down once when loaded (the
  sidecar's coordinates are scaled with them). The frame is scaled to the
  window with a filter (an area average going down, bilinear going up), so
  it does not shimmer. A display window under 32 pixels on a side gets no frame.
- A text file with the frame's name and `.txt` beside it (`kind-driving.txt`)
  is its sidecar ("Sidecar reference", below).

**When changes take effect.** The frame is looked up, decoded and its
sidecar read when a game starts and when the game's Frame setting
changes, not when a file changes. Editing a PNG, a `.txt` or a file it names
(a wing, a marquee, a light mask) takes effect after the game is restarted,
or after Frame is set to Off and back. The Frame row's list of frames is read
again each time the menu opens (so a frame you have just saved is there to
pick). A window being resized has its frame drawn at the new size on the
very next frame, with no wait.

**Drawing.** The frame is looked up and decoded on a worker thread when a
game starts (the first moments of a game, until it is there, have no frame).
Its art, light mask, wings and marquee are uploaded once, as loaded, and the
GPU filters them into the window's size when the size or layout changes
(a few milliseconds, docs/gpu.md, "The surround pass"): nothing is composed
on the CPU or waited for, and a resized window, a new picture shape and `--shot` or
`--shot-frames` at any size all show the right frame at once.

**Art size and where to put the window.**

- Make the art at the size you will see it: 1920x1080 for a 1080p display,
  3840x2160 for 4K. Art smaller than the window is scaled up (soft); art
  larger is averaged down. Past 4096 a side it is scaled down on loading
  anyway, and a bigger frame takes longer to load.
- A frame fits the window as a whole: centred in a window 16:9 or wider, and
  standing on the bottom edge of a taller one ("Windows taller than 16:9",
  below). The opening may sit anywhere
  in it: a deck under the picture and thin borders above are fine. When
  picture has the window's shape (within 4%) the art is drawn as made, and the
  picture is the largest of its shape that fits the opening.
- When the picture is wider, a frame with `extend` lines widens its window to
  match, without stretching the art ("Picture shapes", below); one without is
  drawn as made. Make the window most of the art's height.

**Log messages.** What the frame code says goes to stderr, so to the
terminal and to `<data>/play.log` (and to a problem report). The lines start
`bezel:`:

- `bezel: daytona uses kind-driving.png`: the frame in use.
- `bezel: skipped FILE: ...`: a file that cannot be a frame, and why (a JPEG,
  no see-through window, a window shape that is not a picture's).
- `bezel: FILE.txt: ...`: a sidecar line that did not read (an unknown key, a
  value that does not parse, a bind to a target that does not exist). One
  line each; entries dropped for the limits are one line in all.
- `bezel: PICK is not in DIR; using the automatic choice`: a picked file
  that is missing.
- `bezel: light mask NAME: ...` and `bezel: NAME: ...`: a light mask, wing or
  marquee that could not be read or has a shape it may not have.

A frame that is not there at all says nothing. A cover that cannot be used
is logged as `cover PATH: ...`.

## Sidecar reference

`key = value` lines, `#` for comments (except the colour of a `lamp` line,
which may keep its `#`: a `#` followed by 3 or 6 hex digits as the third
field). Keys and values are not case sensitive, but file names keep their
case, and a value may be in double quotes. A line that does not read is
logged (`bezel: FILE.txt: ...`) and skipped. A file name in a sidecar is one
plain name beside the frame, no folders.

| Key | Values | Meaning |
|---|---|---|
| `stretch` | `yes`, `true`, `on` (default); `no`, `false`, `off` | read and ignored: it belonged to the retired Stretch frame |
| `window` | `x,y,w,h` | the window in the art's pixels (as decoded), when the alpha does not show it; width and height above 0. That area is cut out of the art, and its corners are square (no radius is read from the art) |
| `lighting` | `off`, `subtle`, `cabinet`, `showroom` | the level this frame suggests ("Bezel lighting"); the player's own pick in the menu wins |
| `light_mask` | a file beside the frame | an image the shape of the art whose brightness says how much of the screen's light each part takes ("Bezel lighting"); PNG, WebP or JPEG |
| `keep` | `top` or `bottom`, then `X0-X1` spans (commas between) | read and checked, but not applied: it held parts of a border at their size in the retired Stretch frame. A span is finite, from 0 up, with X1 above X0 |
| `extend` | `top`, `bottom` or `Y0-Y1`, then `X0-X1` spans (commas or spaces between), then optionally `tile` | plain spans of a border (art pixels across, inside the window's columns) that supply the extra width when Follow picture widens the window; `top` is the rows above the window, `bottom` those below, `Y0-Y1` a band of its own rows (it takes those rows out of `top` or `bottom`). Without `tile` each span is folded (drawn forwards, back over itself, forwards, so the joins are mirrored); with it each span is one whole period, repeated whole. May repeat; 16 spans a band. See "Picture shapes" |
| `trim` | a number, `220` | the art pixels (as decoded) each side may lose in a window taller than 16:9, so the frame is scaled up into more of its height ("Windows taller than 16:9"). It never cuts into the window |
| `extend_max` | a shape, `21:9` or `2.35` | the widest picture shape Follow picture widens this frame to; it replaces the default fold limit |
| `wide` | `dark`, `spill`, `wings` | what fills the space beside the frame on a display wider than it can widen to ("Picture shapes"); default `spill` where a spill is drawn for the frame (Edge glow On, or Auto and a `layer = spill` line), else `dark` |
| `wing` | `left\|right\|both FILE [mirror] [seamless]` | a side panel picture for `wide = wings`; may repeat |
| `marquee` | `FILE` | a picture above the frame, drawn with wings when the picture is held short of its shape or the frame leaves 20% of the width free each side; where the picture is to fill the window (or the frame leaves under 5% each side), only if the frame leaves the height free |
| `layer` | `spill rows`, `spill ambient`, `streaks` | a surround layer ("Surround layers"); may repeat |
| `lamp` | `NAME x,y,w,h COLOUR [on left\|right]` | a lamp in the art, or on a wing's picture with `on left` or `on right` ("Surround layers", "On the wings"); may repeat |
| `image` | `NAME FILE x,y,w,h [on left\|right]` | a picture placed at a box in the art (or on a wing's picture), drawn over the art and under the lamps, its opacity a bind target ("Images", "On the wings"); may repeat |
| `bind` | `TARGET[,TARGET...] SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [attack MS] [release MS] [decay MS] [pulse HZ \| flicker KIND] [after MS] [add\|sub]` | a value for a layer or lamp (or several) from a signal ("Surround layers"); may repeat |

Names and values:

- A lamp's `NAME` is letters, digits, `_` and `-`, is not `streaks` or
  `spill`, and is not used by another lamp. Its rectangle is finite, with a
  positive width and height, and every coordinate within 65536. Its colour is
  `#rrggbb` or `#rgb`; the `#` may be left out.
- An `image`'s `NAME` follows the lamp rules and shares their names: it may not
  clash with a lamp, another image, `streaks` or `spill`. Its box is read as a
  lamp's is. `FILE` is one plain name beside the frame ("Images").
- `smooth`, `attack`, `release` and `decay` take 0 to 5000 milliseconds, `pulse` 0 above to 3 hertz, each at most once in a bind,
  and a bind has `add` or `sub`, not both. A bind needs a target that is
  `streaks`, `spill`, a lamp or an image of the file (`a,b,c` is several, each once: one bind for each), and a signal from the
  list in "Surround layers".

Limits: 16 layers, 32 lamps, 16 images, 128 binds (a list of targets counts each) and 16 `keep` spans for each of the
top and bottom borders; wings and the marquee are scaled down once to 2048
pixels on a side and images to 1024. Entries past a limit are dropped and reported in one line
(`bezel: FILE.txt: N entries over the limits ... were ignored`), however many
there are.

## Picture shapes and ultra-wide displays

`remodel bezel check FRAME --placement WxH` prints where all of this puts the frame, picture and lamps in a window of a given size (docs/bezel-art.md, "Placement").

The picture is 4:3 with Screen shape "4:3", 16:9 with "16:9" (the window's
own shape in a window narrower than that, as Fill the screen), else the window's own
shape (between 4:3 and 32:9). Where it has the shape of the frame's window (within 4%) the
art is drawn as it was made. Otherwise **Frame fit** decides: **Follow picture**
(the default) widens the frame's window to the picture's shape with the art at one
uniform scale (never stretched): everything left and right of the window (the side
pieces, lamps and images in them included) moves apart as rigid pieces and stays
against the picture's edges, and the extra width comes only from the plain spans the
sidecar marks with `extend` lines, folded or tiled. In each band the extra width is
shared by its fold spans by their widths; tile spans take whole periods first and the
rest goes to the folds (a band with only tiles gets part periods: with one span at
both ends of its run, with two at the
band's two ends only, left of the first span and right of the last; with three or more the
spans between are cut too, half at each end, so that what stands between spans never jumps
as the window is resized, and `remodel bezel check` warns). A fold span under 200 px takes pixels only in pairs, so that none is stretched by
an odd one: where a band's folds cannot split what the tiles leave, it repeats one
period fewer and gives the folds the difference, and failing that the window is an art
pixel narrower than asked. `remodel bezel check` warns of any run of widths more than
two art pixels long that the frame cannot reach. A lamp or image box wholly in a rigid piece moves with it at its size; one that
holds whole spans grows by what they add. The scale fits the art's height to the window
unless the widened frame is wider than the window, then its width (a bar above and
below at 16:9 or wider, all of it above in a taller window). Screen shape 4:3 keeps the window as made; 16:9 widens it to 16:9; Fill the screen solves the
shape at which the widened frame exactly fills the window
(`(W * art_h / H - art_w + window_w) / window_h`, held to 4:3 to 32:9: about 2.18:1 on
3440x1440). A band takes at most 3 times its fold spans' width beyond its whole
tiles (or, with `extend_max`, the shape it names); past that the window stops widening
and Side fill takes the rest, with the wing and marquee rules judged on the widened
frame. A frame with no `extend` line, or none for the rows above or below the window, is
drawn as As made. `remodel bezel check` errors on a span outside the window's columns,
overlapping spans, a lamp or image box with an edge inside a span (or crossing rows whose
spans move it differently). A per-shape art file (`variant =`) is not read yet.
**As made** draws the art at its own shape, scaled to fit the window (centred, or
on the bottom edge of a window taller than 16:9), and holds the picture to the art window's shape; Side fill takes what is
left at the sides (or above and below), with the wing and marquee rules below,
and nothing is stretched;
**Plain frame** draws a generated frame in the art's colour, not the art;
**No frame when wide** draws none.

### Windows taller than 16:9

A window narrower in shape than 16:9 (a 16:10 or 3:2 laptop, a 4:3 monitor, a
portrait screen) has height to spare. There every frame, built-in or your own, **stands on the
window's bottom edge**, and all of the spare height is above it, where the Edge glow and speed
lines are drawn if the frame asks for them (else the dark backdrop). The plain generated frame
stands there too. Lamps, images, the light mask, the picture and with it the light guns' and
mouse's aim move with the frame; the area above it is off the screen. A window of 16:9 or wider
is laid out centred.

A sidecar's **`trim = N`** lets a frame be bigger there: up to N art pixels may run off the
window at each side. The frame is scaled up towards the window's height until it fills it or
the trim is used up, and then stands on the bottom edge. `remodel` has `trim = 220` and
`kind-driving` `trim = 230`, so both fill 16:10 and 3:2 windows with no gap. A trim never cuts
into the picture's window, and `remodel bezel check` errors on one that reaches it and on a
lamp or image box inside it. A frame with a trim usually leaves no room at its sides, so it has
no wings there.

A frame with see-through rows under its art stands on those rows, so it seems to float: draw
the art to the image's bottom edge.

*Screen shape 16:9 on an ultra-wide display.* The game draws its wide view at 16:9,
centred, and the window's sides (21:9, 32:9) are treated as beside a 4:3
picture: the Edge glow spill and speed lines when a
frame's layers ask for them, and lighting. Nothing is drawn into the sides
by the game, so the HUD, the light guns and the mouse see the 16:9 view as
they do under Fill the screen (the sides count as off the screen). With a frame in use,
the frame follows 16:9 as above. In a window narrower than 16:9 it behaves as Fill the screen.
Screen shape is the Aspect row of earlier versions under a new name (Fit the window is now Fill the screen, even in a window). The setting is the `wide` key (`wide = 16:9`; `true` is Fill the screen and `false`
4:3, as before) and `--aspect 16:9`.

*Ultra-wide displays.* Where the picture is held short of the shape asked for
(Frame fit As made; a frame with no `extend` lines; a frame at its widening
limit), or the frame is narrower than the display, the frame keeps its
proportions and stays centred, and a fill takes the space on each side. "Held"
below means short by more than two art pixels of the window's height. The fill is
the sidecar's **`wide`**, or the player's **Side fill** row (`bezel_fill`, see
the end of this section), which beats the sidecar:

- `dark`: the plain backdrop (with the spill on, the spill is covered
  beside the frame; the frame's top and bottom edges still feather into it).
  With lighting, the wall is lit ("Bezel lighting").
- `spill`: the surround's spill, feathered into the frame's edge. With
  Edge glow not drawing, a sidecar saying `wide = spill` turns the spill on
  beside the frame, when the display's surface can be copied (otherwise
  the fill is dark).
- `wings`: side panel pictures. `wing = both FILE` draws FILE as it is on
  the right of the frame (its left edge against the frame) and flipped on
  the left; `left FILE` and `right FILE` set one side; a trailing `mirror`
  flips what is drawn, for a file made the other way round. One copy of
  the picture is scaled to the window's height and drawn against the frame,
  with a soft shadow where they meet; its outer third fades into the dark
  wall, which is the rest of the side (as `dark`, lit by the picture with
  lighting). The wing itself is lit as the frame's art is (the room light
  and the glow, from the same formulas), so the two match in tone at the
  join; only the bare wall beyond it gets the wall's light. A trailing
  `seamless` says the picture continues the frame's art (made by
  outpainting it): it is then scaled to the frame's height and its rows
  start at the frame's top (below a marquee), so the art's rows meet
  across the join, and the join shadow is left out; above and below the frame's
  rows (under a marquee) it draws nothing, and the bare wall there goes from the
  wall's light at the wing's outer edge to the frame's light at the frame. Without it the picture is a
  panel of its own, scaled to the window's height, with the shadow. The
  picture's outer third still fades into the wall. With a spill drawn (Edge glow On, or
  Auto with a `layer = spill` line) there is no dark wall: the spill and the speed lines
  run under the wing and show through its see-through parts, as through the art's. A
  streaks-only frame with Edge glow Auto keeps the dark backdrop. A side narrower than the
  picture shows its inner part. With
  `marquee = FILE`, a sign (at most 12% of the height) is drawn above the
  frame, centred, and the frame is laid out below it. The sign is at the window's top, or in a
  window taller than 16:9 directly on the frame.

Wings and the marquee are read from any sidecar that has `wing` and
`marquee` lines (each is scaled down once to a small size when the frame is
loaded); `wide = wings` only makes Wings the Auto fill, and the Side fill row
can pick Wings on any frame that ships wing art. **Wings** are drawn when the picture is held, or when the frame
leaves at least 5% of the window's width on each side (a side narrower than
the wing shows the wing's inner part). The **marquee** keeps the stricter
rule: the picture held, or a fifth of the width each side. Where the
picture is asked to fill the window (Fill the screen, or a shape that is the
window's own) a marquee takes nothing from it: it is drawn only if the
frame leaves room for it above and below, and the same where the
frame leaves less than 5% of the width each side. With 4:3 or 16:9 on a wider
display it takes its height from the picture. (A frame on a 21:9 display
leaves from a few percent to about 12% each side, by frame, and gets its
wings where that is 5% or more, or where the picture is held.) The room is judged from the window's size alone, so a given size
always draws the same and a resize cannot flicker between two. With less
room than that the frame is drawn as without them (the fill is Glow where a
spill is drawn for it, else Dark), and nothing is reserved for the marquee. Files are PNG,
WebP or JPEG. A wing must be at most as wide as tall and at most 8 times as
tall as wide, a marquee between 1 and 12 times as wide as tall; one that
fails this or cannot be read is logged (`bezel: FILE: ...`) and left out.
With no wing loaded `wide = wings` falls back to the default fill; with one,
the other side has the default fill; with no marquee loaded none is drawn.

The **Side fill** row on the Advanced page (Auto, Dark, Glow, Wings;
`bezel_fill = auto|dark|spill|wings`, where `spill` is the Glow choice; `--bezel-fill`) picks the fill
over the sidecar's `wide`; Auto leaves it to the sidecar. Glow keeps the
rules above (it needs the surface copy with Edge glow off, else the fill is
dark, and with Edge glow not drawing the spill is turned on beside the frame). Wings needs a
wing loaded (a `wing` line in the sidecar, whatever its `wide` says), so a
frame without wing art offers no Wings; chosen anyway it acts as Auto.
A sidecar's `wide = mirror` is not a fill: it is logged as `bezel:` and ignored (the default fill is used). Changing the row draws the frame again at once. See "Bezel settings".

## Bezel lighting

On a cabinet the screen lights the plastic round it. With a frame drawn
(Frame not Off), the surround pass lights it from the game's picture. The level is the **Frame
lighting** row of the Picture page's Shape and frame group: **Subtle** (the default
once a frame is on), **Cabinet**, **Showroom**, or **Off**, which draws
exactly what was drawn before. A frame's sidecar may suggest a level
(`lighting = cabinet`); **Auto**, the default, takes it (the row shows it,
"Auto (Cabinet)", or "Auto (Subtle)"), else Subtle, and the player's own pick wins. `--lighting
auto` goes back to it. Nothing is lit where nothing is drawn (Frame Off, a same-screen link window, photo mode) or where the window surface cannot be
copied from (the glow needs the picture).

A curved CRT filter leaves the picture's corners black outside the tube. The
light and the spill are taken from the picture beside them instead (the small
copy reads the nearest place the tube shows; `crates/gpu/src/curve.wgsl`).

| Effect | Subtle | Cabinet | Showroom |
|---|---|---|---|
| **Glow**: the picture's nearest edge colour on the frame, tinted by the frame's own colour (black stays black), strongest at the window and falling off by a factor of e every ninth of the picture's height (every third over a part the light mask names); at the lip, a sheen in the picture's own colour | 0.45 | 0.80 | 1.25 |
| **Room light**: the frame's brightness follows the picture's mean, 0.7 of the strength where the frame takes light and 0.2 where it does not, so the shell stays about as it was made | 0.30 | 0.60 | 1.0 |
| **Screen shadow**: the frame's lip darkens the picture's edge, deeper at the top | 0.28 | 0.38 | 0.50 |
| **Own glow**: a part the light mask has white takes the colour and brightness of its side of the picture, and dims with it (strength as the glow's) | 0.45 | 0.80 | 1.25 |
| **Reflection**: a blurred, mirrored picture on the lip round the window (7% of the picture's height), where it takes light | none | 0.20 | 0.38 |
| **Glare**: a soft, static highlight along the glass's rim | none | 0.10 | 0.18 |
| **Wall glow**: on a dark fill beside the frame (a display wider than the frame can widen to, `wide = dark` or the default where no spill is drawn), the picture's edge colour on the wall, fading with distance from the frame (by a factor of e every 20% of the window's height); the dark fill has no room light | 0.18 | 0.38 | 0.62 |

The strengths are in `crates/play/src/bezel_light.rs`; the effects are
`surround_light.wgsl`, drawn by the surround pass.

*Light mask.* A cabinet's shell is solid: the screen should light the lip round
it, not wash over the lot. With no mask a frame takes the light fully at the
window, easing to 0.15 of it a tenth of the picture's height away. With
`light_mask = NAME` in the sidecar (called `gloss` before 0.30, which still
works), a greyscale image says it for each part:

- **black** is solid: it stays as it was made, whatever the game shows;
- **grey** catches the light, as much as it is bright: metal, speakers, trim;
- **white** (from about 0.75 up) beside the window takes all of it, and away
  from the window glows with its own side of the picture: stripes, bolts, tubes.

The mask is scaled like the art, to the art's size if it differs (half size is
plenty), and the art's see-through parts take none. What the glow shines
*behind* a frame is the art's own transparency, not the mask: leave the sky of a
scene see-through and everything standing in front of it solid. A frame cut out
by its darkness lets the glow through its dark metal too, which looks wrong.

*The picture is not touched.* The pass reads a small copy of the picture and
draws round it; it draws on the picture itself only in a thin band along its
edge (the glass's band, 3.5% of the picture's height plus 2 pixels), where
the screen shadow and the glare lie. The picture's middle is never drawn on
(the pass is scissored to the area outside it and that band), and nothing
reaches the emulated machine, so state hashes are the same at every level.

*The lit frame* is soft-clipped: as it was below 0.65 of white, then
approaching white without reaching it, so a pale frame by a white picture
keeps its detail instead of clipping flat.

How fast any of this may change is in "Flash limits", below.

## Surround layers

The surround pass (`crates/play/src/surround/mod.rs`, `surround_gpu.rs`,
`surround.wgsl`) is one wgpu pass over the window after the picture is
composed. It is render only: nothing it does reaches the emulated machine,
so state hashes are the same with the surround on, off or any style (the
benchmarks' 25 hashes match). The sidecar format here is **version 1 and
experimental**: line names, signal names and the look can change without
notice, and nothing is promised to frames made for it.

*What it draws,* back to front, outside the picture rectangle:

1. **Spill** (Edge glow On, or a `layer = spill ...` line with Auto). A copy of the picture is cut into 64 x 48
   cells and eased towards the picture, limited in how fast it can change
   ("Flash limits"). `spill rows` (the default) carries each edge row or
   column of the picture outwards, blurred more and dimmer with distance:
   sky stays sky and the road stays road. `spill ambient` is the whole
   picture, heavily blurred, as light. With several `layer = spill ...` lines
   the last wins.
2. **Streaks** (`layer = streaks`, with Edge glow Auto or On): lines leaving the
   picture's middle, drawn in the shader from the time and one rate, tinted
   by the picture's edge. The rate is the `streaks` target (below); unbound
   it is a slow crawl (0.25). The streaks, and every bound value, stand still
   while the game does (the menu open over it, photo mode). The surround is
   not drawn in a same-screen link.
3. **The frame's art** (Frame not Off), over the spill and the streaks.
4. **Lamps** (with the art): each `lamp` is a lit rounded shape at a place
   in the art (art pixels, like `window`, carried through the same slices as
   the art, so they stay on their buttons when the frame widens; the box keeps its own shape, except that one drawn across an `extend` span grows with it, so keep round lamps clear of the spans), its
   brightness the value bound to its name, drawn as light added over the
   frame with a glow round it. A plain generated frame has none. A lamp
   whose rectangle overlaps the game's picture is cut to its largest part
   outside it (a lamp wholly inside is put out); its glow can still reach
   into the picture.

### Images

`image = NAME FILE x,y,w,h` puts a picture at a box in the art, in the art's
pixels as decoded (like `window` and `lamp`). `FILE` is a PNG, WebP or JPEG
beside the frame, its alpha respected; it is scaled to the box (so give a box
of the picture's own shape) and scaled down once at load to at most 1024
pixels on a side. At most 16 per frame; extras are dropped and reported with
the other limits. Names are shared with lamps (no clash with a lamp, another
image, `streaks` or `spill`).

- **Placement.** The box is carried through the frame's pieces as a lamp's box
  is, so an image and a lamp with the same box are centred on each other at
  every window shape. Where Follow picture widens a span the box holds, a lamp
  grows with it and an image keeps its own shape, centred. Images draw only
  with art, and only outside the game's picture: the part of a box inside the
  picture's window is never drawn (the picture and the glass's band at its edge
  are untouched), so keep images in the frame. `remodel bezel check` warns on a
  box that overlaps the window.
- **Draw order.** Over the frame's art, in file order (a later image is over
  an earlier one), under the lamps' glows and under the frame's lighting.
  Images are not drawn with a plain generated frame.
- **Binds.** `NAME` is a bind target: its value is the image's opacity, 0 to
  1, 1 when no bind of it has a signal the game provides. The same words
  apply as for any target (remap, `smooth`, `attack`, `release`, `decay`,
  `pulse`, `add`, `sub`) and the same flash limit: it moves by at most 2.5
  of its range a second.
- **Lighting.** Images are part of the frame when it is lit: the glow, room
  light, reflection and shadow treat them as they treat the art, so a lit
  lamp picture and the art around it match. The light mask is the art's, read
  at the image's place (an image has none of its own).
- **Cost.** The pictures are packed into one atlas texture and uploaded once
  (at most 4096 a side; 16 images of 1024 fit). When the window's size or the
  layout changes, each image is filtered to its size in the window, with the
  art's exact area average, into a second texture: only the part outside the
  game's picture (never shown inside it), as up to four strips, packed up to the
  device's largest texture size. An image whose strips do not all fit is left out
  whole and logged once (`bezel: FILE.txt: image NAME left out: ...`).
  Each frame then costs one read and a blend for each pixel of an image's box,
  none elsewhere, and an image with an opacity near 0 is skipped. A device
  whose largest texture is 2048 (some GLES adapters) cannot hold an atlas or
  art wider than that.
- `remodel bezel check` reports a missing or unreadable file, a box leaving
  the art or overlapping the window, a name clash, a bind to a name that is
  nothing, and the limit.

### On the wings

A `lamp` or `image` line may end with `on left` or `on right`. Its box is then
in that side's wing picture's own pixels (the file as loaded, before the
player scales it down), not the art's. It is placed exactly as the wing is
drawn: scaled to the window's height (a `seamless` wing: to the frame's height, from the frame's top), measured from the frame's outer edge,
flipped where the wing is flipped (a `both` wing on the left is mirrored, so
is its box; so is `mirror`), and cut off where the side is narrower than the
wing and only its inner part shows. An image's part beyond the visible wing is
not drawn, and neither is a lamp's glow. Where the wing's outer third fades
into the wall, an image on it fades with it (a lamp does not). When the
wing is not drawn (too little room at the sides, no `wing` line for that side,
or Side fill not Wings) its lamps and images are not drawn; `bezel check` warns when
the sidecar has no `wide = wings`, since then only the player's Side fill shows them.
A lamp keeps its whole shape and is clipped by columns to the visible wing, with a
few pixels' fade at each edge. An image on a wing is drawn over the wing's shadow
next to the frame and over the marquee, not under them: the shadow and the marquee
are part of the baked frame, and an image's opacity changes each frame. Names, binds and
the limits (32 lamps, 16 images in all) are as for any other. `remodel bezel
check` makes it an error to say `on left` or `on right` with no `wing` line for
that side, and warns when a box leaves the wing's picture. Boxes on a wing
are not judged against the art or its window.

*Bindings.* `bind = TARGET[,TARGET...] SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [attack MS] [release MS] [decay MS] [pulse HZ | flicker KIND] [after MS] [add|sub]`:
`TARGET` is `streaks` (its rate), `spill` (its brightness), a lamp's name or an image's name (its opacity),
or several of them with commas (`fl1,fl2,fl3`: the same line for each, which
saves writing a flagship frame's twelve lamps out); `SIGNAL` is one of the
list below. The signal is mapped from `in_lo..in_hi`
(default `0 1`) to `out_lo..out_hi` (default `0 1`) and clamped, then
smoothed with a time constant of MS milliseconds (default 0, at most 5000).
The words after the numbers may come in any order, each once:

- `smooth MS`: the time constant, rising and falling. `attack MS` sets it
  for the way up only and `release MS` for the way down only, either over
  `smooth`'s, so a dip can fall at once and recover slowly
  (`attack 1500 release 40`, with the dip's remap running downwards).
  The rise and fall are still held to the swing limit ("Flash limits").
- `decay MS` (0 to 5000) is how long the bound value takes to fall from its
  peak back to rest: it follows the signal upwards at once and falls no
  faster than that. It defaults to 550 for a `lamp.*` signal and 600 for an
  `event.*` one (see "Flash limits" and "Events"), and to 0, no hold, for
  any other.
- `pulse HZ` (above 0, at most 3, the general flash limit) multiplies the
  value, after the decay, by a wave of that rate that runs from 0 to 1 and
  back: the target oscillates while the value is above 0, and the value is
  how high it goes (a value of 0.5 pulses to half). With no signal, or the
  value at 0, it is dark. The wave is a raised cosine on the bind's own phase,
  which counts cycles from 0 (wrapped at each, so it never jumps; it stops
  while the game does, and starts at 0 with the game and the sidecar), so the
  same run gives the same flashes. The swing limit holds it too: at 3 Hz a full-range pulse
  cannot reach its full height. There is no `blink`: a pulse is as fast as
  a blink can be. `after MS` (0 to 5000) runs the wave that much later: a row of
  lamps with the same pulse, each a little later than the last, is a running
  light (`sunburst.txt`).
- `flicker KIND` makes a light behave like an old one. The value follows an
  uneven pattern, between the bind's two ends (`out_lo` is dark, `out_hi` is
  lit), while the signal is in the upper half of the bind's range; the pattern
  starts afresh each time the signal comes up:

  | Kind | What it does |
  |---|---|
  | `tube` | a fluorescent tube starting: catches, drops out, catches again and stays lit, in about 2 seconds |
  | `old-tube` | the same, with one more try, in about 4 seconds |
  | `fault` | dark, but for a stutter of a second or so every 20 to 60 seconds; with `sub` it is a loose lamp |
  | `storm` | dark, but for a soft double swell every 10 to 30 seconds; with `add` it is lightning a long way off |

  `after MS` (0 to 5000) runs the pattern that much later, so a second light
  can answer the first. A signal that falls while the game waits is written
  the other way round: `game.playing 1 0 0 0.5 flicker fault sub`. The gaps are
  uneven but fixed, so the same run gives the same flickers; they stand still
  while the game does. A tube already lit when the frame is first drawn does
  not start again. A bind has `pulse` or `flicker`, not both, and the swing
  limit holds either, so a flicker is a soft stutter, not a strobe. Leave
  `attack` and `smooth` off a tube, or they blur it.
- `add` / `sub`: the bind is not a candidate for the value but is added to
  it (`add`) or taken from it (`sub`), as below.

Where several lines name one target, the first line without `add` or `sub` whose
signal the running game has is the target's value (and its `smooth`,
`attack` and `release` the target's), so a frame works on a game that lacks
a signal; with none, the target keeps its default (streaks 0.25, spill 1, a
lamp 0). A line with `add` is not a candidate: each one whose signal the game
has is **added** to that value, each `sub` one **taken** from it, and the
result is held to the target's range (so a `sub` dims a lamp to dark and no
further, and a dip is `sub` of the wipe-out level). An `add` or `sub` line's
own `smooth`, `attack`, `release`, `decay` and `pulse` shape only its part.
A bound value is also held
to its target's range (streaks 0 to 1, spill 0 to 1.5, a lamp 0 to 1, an image's opacity 0 to 1) and
moves by at most 2.5 of that range a second ("Flash limits"). A bind whose
target is not `streaks`, `spill`, a lamp or an image of the file is logged and does
nothing. A lamp with no usable bind stays off. The limits on layers, lamps
and binds are in "Sidecar reference". The bindings cost the game's frame
nothing measurable: a full 128 binds step in under 3 microseconds in a release build (a test
measures it), so the limit is for the author's sake.

*Signals, tier 0 (from the controls).*
`input.start`, `input.view1` to `input.view4` (0 or 1: the buttons the
game's own controls name, as the game's ports hold them, so a pad, keys or
an `--input` script count alike; a game with one `view` button, as Sega
Rally, has it as `input.view1`), and `input.gas` (the accelerator 0 to 1;
absent in games without one). The buttons of the games that have them, absent
in the rest, each from the game's own declaration of its controls
(`crates/romset/src/games/`, `signal_port::extra_controls`): `input.start2`
(the second player's start button), `input.fire1` and `input.fire2` (the
trigger of each player's light gun: a gun's `trigger`, so The House of the
Dead's `trigger1` and `trigger2` and Rail Chase 2's `shot` and `shot2`; a
shoot-'em-up's shot button is not a gun's trigger and has no `fire`),
`input.p1.btn1` to `input.p1.btn3` and `input.p2.btn1` to `input.p2.btn3`
(the player's panel buttons in the order of their bits on the player's port,
which is not always their order on an arcade stick: punch, kick and guard in
most fighters, hold, punch and kick in Dead or Alive; the shoot-'em-ups and sports
games that list panel buttons have them too), and `input.sel1` and
`input.sel2` (the two select buttons of Top Skater and Sega Ski Super G, its
`selleft` and `selright`), and `input.coin` (a coin going in, either slot). `remodel bezel check --game SET`
says whether the game has each. The picture-derived light is not a signal a
bind can name yet: it is what the spill and streaks are made from.

*Signals, tier 1 (from the game).* Each game has a short table of the
words of its memory and output bits found by running it
(`crates/romset/src/games/signals/`, one line each, with the note of how it
was found; per game in `docs/games/<set>.md`, "Surround signals"). The names
are the same for every game, so a frame is written once for a kind of game:

| Name | Value |
|---|---|
| `game.playing`, `game.playing.p1`, `.p2` | 1 while a credit is in play (the player's own for `.p1`/`.p2`), 0 in attract; absent where the game has no gate in its table |
| `game.speed` | 0 to 1 of the table's maximum (the top speed seen, rounded up) |
| `game.time_left` | 0 to 1 of the clock's starting value |
| `game.time_low` | 1 once the clock is at or under the point where the game itself turns its digits red or flashes them |
| `game.rpm`, `game.gear`, `game.lap` | the tachometer 0 to 1; the gear number; laps completed |
| `game.position` | 1 first, 0 last |
| `game.health.p1`, `.p2` | 1 full, 0 empty (`game.health` is `.p1`) |
| `game.lives.p1`, `.p2`, `game.last_life.p1`, `.p2` | the share of the starting lives; 1 on the last one |
| `game.ammo.p1`, `.p2` | 1 a full load, 0 the game's reload |
| `game.wins.p1`, `.p2` | 0 to 1 of the rounds needed |
| `game.wipeout` | a fall state word as a level, the fall at 1: Top Skater's is 0 riding, 0.1 a stumble, 1.0 a wipe-out |
| `lamp.start`, `lamp.start2`, `lamp.view1` to `lamp.view4`, `lamp.leader`, `lamp.danger`, `lamp.brake`, `lamp.winner1`, `lamp.winner2` | 0 or 1: the cabinet's lamps as the game's output register holds them |
| `out.motor1`, `out.motor2`, `out.fire` | 0 or 1: the gun motors and the fire output |
| `event.wipeout`, `event.checkpoint`, `event.overtaken`, `event.overtake`, `event.hit.p1`, `.p2`, `event.life_lost.p1`, `.p2`, `event.shot.p1`, `.p2`, `event.lap`, `event.round_win.p1`, `.p2` | moments, 0 or a strength up to 1 for the redraw they happen in ("Events") |

A bind may name any of these. A game's table
provides only what was confirmed in it; a signal the game does not have is
**absent**, and the bind is skipped (the next line for the target, or the
default). No Model 2 table has `game.rpm`, `game.gear`, `game.lap` or
`game.last_life` yet; of the Model 3 tables (this branch, below) the racers' have `game.rpm`
(Sega Rally 2, Scud Race, Daytona USA 2, Le Mans 24, Harley-Davidson) and
`game.gear` (the number the game keeps: Le Mans 24's and Harley-Davidson's
count from 0 for first; Scud Race's and Daytona USA 2's are the manual's 1 to
4, absent in neutral, and Daytona USA 2's absent with the automatic), the gun
games' `out.motor1` and `out.motor2` (The Ocean Hunter's and L.A. Machineguns'
gun reactions, from their OUTPUT TESTs), and Scud Race's and Daytona USA 2's
`game.lap` (laps finished, so `event.lap` fires as a lap ends). A bind naming
one a game lacks is accepted and does nothing there. Which games have the rest is
in "Signals by game", below. The `edge` and `tint` targets, and per-game
counters, come in 0.22.x.

**Events.** An event is a moment, which a level does not show: the surround
makes it by comparing this redraw's level with the last one, in
`romset::games::signals::EventState`, so it cannot be missed when the window
redraws less often than the game runs. An event is **0 most of the time and
jumps to a strength (1, or for a hit on a health bar the share of the bar
lost, at least 0.3) for the redraw its rule fires in**; a bind's `decay`
turns that into a shape (600 ms unless it says, and `smooth`, `attack` and
`pulse` work on it like any signal). The rules:

| Event | Fires when |
|---|---|
| `event.wipeout` | `game.wipeout` reaches 1 (from below 0.5): the fall, not the stumble |
| `event.checkpoint` | `game.time_left` rises by at least 0.4% of its range, from above 0 |
| `event.overtaken`, `event.overtake` | `game.position` gets worse, better |
| `event.hit.pN` | `game.health.pN` falls (its share lost, at least 0.3), or `game.lives.pN` falls (1); a game with only lives has hits from them |
| `event.life_lost.pN` | `game.lives.pN` falls |
| `event.shot.pN` | `game.ammo.pN` falls |
| `event.lap` | `game.lap` rises |
| `event.round_win.pN` | `game.wins.pN` rises |

Nothing fires on the first redraw a level is present (a round or a credit
starting is not an event), after the play gate closes and opens again, or
for a player whose own gate (`gate.p1`, `gate.p2`) is closed: a player's
levels and events wait for that player's own gate where the table has one.
A rise of health or lives is never a hit. Lives, ammo, laps and wins are
compared as the words the game keeps, not as the table's 0-to-1 level, so a
game set to more lives than the table's range still gives its first hits.
**The events start afresh whenever what they were compared against is not the
game just before**: a saved state loaded (from the menu, paused or not), the
frame count going back, or more than 12 frames between two redraws (the
surround switched off and on, a long hitch). A change that is still there at
the next redraw after such a break is not an event, and a peak held before it
is dropped. A game has an event only when its
table has an `event.NAME|derived|-|note` line, put there once the event was
seen to fire in a run of the game; a level alone (Daytona USA's clock, say)
gives none, so a bind to an event a game lacks is skipped like any absent
signal. `event.checkpoint` needs the clock to rise by at least 0.4% of its
range, and the level stops at 1: a clock that is within 0.4% of its top
(or already above the table's maximum, which reads 1) gives no checkpoint
when it is extended. Because the rise of a bound value is held to 2.5 of its
range a second, an event on a lamp is a swell (the peak a little under 1 for
a one-redraw event) rather than a flash; `decay 1000` or more and a remap
such as `0 1 0.3 1`, with a lamp that is lit dimly otherwise, read as a flash.
Events are the same to the picture's flash limit as any signal, and shots
repeat no faster than a trigger does.

**Signals by game.** What each game's table provides today (a game not
listed has none; the controls, `input.*`, are in every game). Each link is
the game's page, whose "Surround signals" section says where each value was
found and what is unconfirmed. This table is checked against the shipped
tables by a test (`the_signals_by_game_table_in_the_docs_is_the_shipped_tables`),
so it cannot say more or less than they do.

<!-- signals-table:start -->
| Game | Signals its table provides |
|---|---|
| [Top Skater](games/topskatr.md) | `game.speed`, `game.time_left`, `game.time_low`, `game.wipeout`, `game.playing`, `event.wipeout`, `event.checkpoint` |
| [Sega Ski Super G](games/skisuprg.md) | `game.speed`, `game.time_left`, `game.time_low`, `game.playing` |
| [Sega Touring Car Championship](games/stcc.md) | `game.speed`, `game.time_low`, `game.playing` |
| [Sega Water Ski](games/segawski.md) | `game.time_left`, `game.playing` |
| [Wave Runner](games/waverunr.md) | `game.speed`, `game.playing` |
| [Over Rev](games/overrev.md) | `game.speed`, `game.time_left`, `game.time_low`, `game.playing` |
| [The House of the Dead](games/hotd.md) | `game.lives.p1`, `game.lives.p2`, `game.ammo.p1`, `game.ammo.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `event.life_lost.p1`, `event.life_lost.p2`, `event.hit.p1`, `event.hit.p2`, `event.shot.p1`, `event.shot.p2` |
| [Super GT 24h](games/sgt24h.md) | `game.speed`, `game.time_left`, `game.time_low`, `game.playing` |
| [Dynamite Baseball '97](games/dynabb97.md) | `game.playing` |
| [Dead or Alive](games/doa.md) | `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.round_win.p1`, `event.round_win.p2` |
| [Indianapolis 500](games/indy500.md) | `game.time_left`, `game.time_low`, `game.playing` |
| [Fighting Vipers](games/fvipers.md) | `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.round_win.p1`, `event.round_win.p2` |
| [Sonic Championship](games/schamp.md) | `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.round_win.p1`, `event.round_win.p2` |
| [Virtua Striker](games/vstriker.md) | `game.time_left`, `game.playing` |
| [Last Bronx](games/lastbrnx.md) | `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.round_win.p1`, `event.round_win.p2` |
| [Sega Rally Championship](games/srallyc.md) | `game.speed`, `game.time_left`, `game.time_low`, `game.position`, `game.playing`, `event.overtake`, `event.overtaken`, `event.checkpoint` |
| [Virtua Fighter 2](games/vf2.md) | `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.round_win.p1`, `event.round_win.p2` |
| [Daytona USA](games/daytona.md) | `game.speed`, `game.time_left`, `game.position`, `game.playing`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `lamp.leader`, `event.overtake`, `event.overtaken` |
| [Virtua Cop](games/vcop.md) | `game.lives.p1`, `game.lives.p2`, `game.ammo.p1`, `game.ammo.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `event.life_lost.p1`, `event.life_lost.p2`, `event.hit.p1`, `event.hit.p2`, `event.shot.p1`, `event.shot.p2` |
| [Desert Tank](games/desert.md) | `game.health.p1`, `game.playing`, `event.hit.p1` |
| [Virtua Cop 2](games/vcop2.md) | `game.lives.p1`, `game.lives.p2`, `game.ammo.p1`, `game.ammo.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `event.life_lost.p1`, `event.life_lost.p2`, `event.hit.p1`, `event.hit.p2`, `event.shot.p1`, `event.shot.p2` |
| [Sky Target](games/skytargt.md) | `game.health.p1`, `game.playing`, `game.playing.p1`, `event.hit.p1` |
| [Manx TT Superbike](games/manxtt.md) | `game.speed`, `game.playing` |
| [Motor Raid](games/motoraid.md) | `game.speed`, `game.playing` |
| [Gunblade NY](games/gunblade.md) | `game.lives.p1`, `game.playing`, `game.playing.p1`, `event.life_lost.p1`, `event.hit.p1` |
| [Dynamite Cop](games/dynamcop.md) | `game.health.p1`, `game.health.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `event.hit.p1`, `event.hit.p2` |
| [Zero Gunner](games/zerogun.md) | `game.playing` |
| [Pilot Kids](games/pltkids.md) | `game.lives.p1`, `game.playing`, `game.playing.p1`, `event.life_lost.p1`, `event.hit.p1` |
| [Rail Chase 2](games/rchase2.md) | `game.health.p1`, `game.health.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `event.hit.p1`, `event.hit.p2` |
| [Cyber Troopers Virtual-On](games/von.md) | `game.health.p1`, `game.health.p2`, `game.playing` |
<!-- signals-table:end -->

**Model 3 sets** (this branch): each title's table is
`crates/romset/src/games/signals/model3/SET.txt`, in the same format, read
through the Model 3 board's signal port (`model3::signals`): the work RAM as
the PowerPC sees it, its words big-endian (the port says so,
`SignalPort::big_endian`, and the reader turns each word, floats too), and
the cabinet's one lamps port (0xF004_0014) as register `0x14`, its bits the
lamps. A version reads its title's table only where the table says it was
checked on that program (`games::m3_signals_text`); a version whose words
moved has a table of its own (a row of its own below: `scudj`, `scudplus`,
`srally2x`, `lostwsgo`, `spikeofe`), and the others have none until they are.
Dirt Devils, Emergency Call Ambulance, The Ocean Hunter, L.A. Machineguns and
Magical Truck Adventure have lamps (and gun outputs) only so far, named by
their OUTPUT TESTs; a lamps-only table is shared by every version whose
OUTPUT TEST lights the same bits. Checked against the shipped tables by
`the_model3_signals_table_in_the_docs_is_the_shipped_tables`.

<!-- m3-signals-table:start -->
| Game | Sets | Signals its table provides |
|---|---|---|
| [Virtua Fighter 3](games/vf3a.md) | vf3a, vf3, vf3c, vf3d | `game.time_left`, `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.hit.p1`, `event.hit.p2`, `event.round_win.p1`, `event.round_win.p2` |
| [Scud Race](games/scud.md) | scud, scuda | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.position`, `game.lap`, `game.playing`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `lamp.leader`, `event.lap`, `event.overtake`, `event.overtaken` |
| [Scud Race](games/scud.md) | scudj | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.position`, `game.lap`, `game.playing`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `event.overtake`, `event.overtaken`, `event.lap` |
| [Scud Race](games/scud.md) | scudplus, scudplusa | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.position`, `game.lap`, `game.playing`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `lamp.leader`, `event.overtake`, `event.overtaken`, `event.lap`, `event.checkpoint` |
| [Sega Rally 2](games/srally2.md) | srally2 | `game.speed`, `game.rpm`, `game.time_left`, `game.position`, `game.playing`, `lamp.start`, `lamp.view1` |
| [Sega Rally 2](games/srally2.md) | srally2x | `game.speed`, `game.rpm`, `game.time_left`, `game.position`, `game.playing`, `lamp.start`, `lamp.view1` |
| [The Lost World](games/lostwsga.md) | lostwsga | `game.lives.p1`, `game.lives.p2`, `game.ammo.p1`, `game.ammo.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `lamp.start`, `lamp.start2`, `event.life_lost.p1`, `event.life_lost.p2`, `event.hit.p1`, `event.hit.p2`, `event.shot.p1`, `event.shot.p2` |
| [The Lost World](games/lostwsga.md) | lostwsgo | `game.lives.p1`, `game.lives.p2`, `game.ammo.p1`, `game.ammo.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `lamp.start`, `lamp.start2`, `event.life_lost.p1`, `event.life_lost.p2`, `event.hit.p1`, `event.hit.p2`, `event.shot.p1`, `event.shot.p2` |
| [Virtua Striker 2](games/vs2.md) | vs2 | `game.time_left`, `game.playing` |
| [Virtua Striker 2](games/vs2.md) | vs299a | `game.time_left`, `game.playing` |
| [Harley-Davidson & L.A. Riders](games/harley.md) | harley, harleya | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.playing`, `lamp.start`, `lamp.view1` |
| [Harley-Davidson & L.A. Riders](games/harley.md) | harleyb | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.playing`, `lamp.start`, `lamp.view1` |
| [Fighting Vipers 2](games/fvipers2.md) | fvipers2, fvipers2o | `game.time_left`, `game.health.p1`, `game.health.p2`, `game.wins.p1`, `game.wins.p2`, `game.playing`, `event.hit.p1`, `event.hit.p2`, `event.round_win.p1`, `event.round_win.p2` |
| [Daytona USA 2](games/daytona2.md) | daytona2, dayto2pe | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.position`, `game.lap`, `game.playing`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `lamp.leader`, `event.lap`, `event.overtake`, `event.overtaken` |
| [Le Mans 24](games/lemans24.md) | lemans24 | `game.speed`, `game.rpm`, `game.gear`, `game.time_left`, `game.position`, `game.playing`, `lamp.start`, `lamp.view1`, `lamp.view2`, `lamp.view3`, `lamp.view4`, `lamp.leader`, `event.overtaken` |
| [Dirt Devils](games/dirtdvls.md) | dirtdvls, dirtdvlsa, dirtdvlsg, dirtdvlsj | `lamp.start`, `lamp.view1` |
| [Emergency Call Ambulance](games/eca.md) | eca, ecau, ecaj | `game.speed`, `game.rpm`, `game.gear`, `game.health.p1`, `game.playing`, `lamp.start`, `lamp.view1` |
| [Emergency Call Ambulance](games/eca.md) | ecap | `game.speed`, `game.rpm`, `game.gear`, `game.health.p1`, `game.playing`, `lamp.start`, `lamp.view1` |
| [Star Wars Trilogy](games/swtrilgy.md) | swtrilgy, swtrilgya | `game.health.p1`, `game.playing`, `game.playing.p1`, `event.hit.p1` |
| [Star Wars Trilogy](games/swtrilgy.md) | swtrilgyp | `game.health.p1`, `game.playing`, `game.playing.p1`, `event.hit.p1` |
| [The Ocean Hunter](games/oceanhun.md) | oceanhun, oceanhuna | `game.health.p1`, `game.health.p2`, `game.playing`, `game.playing.p1`, `game.playing.p2`, `lamp.start`, `lamp.start2`, `out.motor1`, `out.motor2`, `event.hit.p1`, `event.hit.p2` |
| [L.A. Machineguns](games/lamachin.md) | lamachin | `lamp.start`, `lamp.start2`, `out.motor1`, `out.motor2` |
| [SpikeOut](games/spikeout.md) | spikeout | `game.time_left`, `game.health.p1`, `game.playing`, `event.hit.p1` |
| [SpikeOut](games/spikeout.md) | spikeofe | `game.time_left`, `game.health.p1`, `game.playing`, `event.hit.p1` |
| [Magical Truck Adventure](games/magtruck.md) | magtruck | `lamp.start`, `lamp.start2` |
| [Ski Champ](games/skichamp.md) | skichamp | `game.speed`, `game.time_left`, `game.playing`, `lamp.start`, `event.checkpoint` |
| [Sega Bass Fishing](games/bass.md) | bass | `game.playing` |
| [Sega Bass Fishing](games/bass.md) | getbass | `game.playing` |
| [Sega Bass Fishing](games/bass.md) | bassdx | `game.playing` |
<!-- m3-signals-table:end -->

Where a game has `game.playing`, its table has a play gate, of one of three
kinds (each game's page says which):

- *A credit or play byte the game keeps*, one for each player: Virtua Cop,
  Virtua Cop 2, The House of the Dead, Rail Chase 2, and Dynamite Cop (a
  credit byte and a state byte). Gunblade NY, Pilot Kids and Sky Target have
  one for player 1 only; those three, and Rail Chase 2's, are bytes found by
  search, not named flags.
- *A mode, state or round word*: the fighting games (Virtua Fighter 2,
  Fighting Vipers, Sonic Championship, Dead or Alive, The Last Bronx,
  Virtual-On), Super GT 24h, Sega Ski Super G, Desert Tank, Dynamite Baseball
  '97 and Virtua Striker.
- *A credit byte with a play byte* (` & `): Zero Gunner (credit byte and mission start).
- *Derived from a clock above 0* (the game keeps no flag; the clock reads 0
  outside a race): Daytona USA, Over Rev, Sega Water Ski (above 0 and under
  its 5940 default), Sega Rally (a word that is 0 with the speed, clock and gear), the Touring
  Car, Indy 500, Manx TT and Top Skater; Motor Raid and Wave Runner also
  test a mode word, as their demo races hold the clock above 0.

A credit byte alone can open too early: it is set at the start press, so
through a character, course or stage select (Virtua Cop 2's stage select, Zero
Gunner's fighter, course and briefing screens). Those two tables AND it with a
byte that is set when play starts (` & `, above).

No shipped gate is derived from a life or health word. Gunblade NY, Pilot
Kids, Sky Target and Rail Chase 2 had one (the lives, fighters, power or
health word in a range). A no-input attract run of 30,000 frames showed the
first three open in the demos (Gunblade NY: lives at 3 through the demos;
Pilot Kids: the fighters word at 3 in three of its five demo windows; Sky
Target: power 0 or 60); Rail Chase 2's health bytes read 0 there, but its
gate shut at death. All four now use a flag. The reason to avoid such
a gate beyond the demos is the final loss: the gate shuts on the frame the
last life or the health goes, so no `event.life_lost` or `event.hit` fires for
it and the bar never reads 0. A gate has to stay open through the final
loss for that (Virtua Cop 2's credit byte is 1 to 2, the 2 being the continue
count, for this reason). Three limits remain: Rail Chase 2's player 1 health
byte leaves its range at death (0xFF, 0xFD in a duo ride) instead of reaching
0, so the killing blow shows no hit however the gate is made (player 2's does
reach 0); Zero Gunner's table has no level to lose; and for the fighting
games only Dead or Alive, Virtua Fighter 2 and Sonic Championship record the
deciding fall (rounds won rising, and Dead or Alive's health reaching 0)
inside the gate; the others' pages say what was checked. Virtua Cop's and The
House of the Dead's byte changes two frames after the last life goes (1 to 2,
5 to 4: the continue count), so their gates are the ranges 1 to 2 and 4 to 5,
and the last life's `event.life_lost` and `event.hit` fire (read every 2
frames of a one- and a two-player tour). Top Skater and Sega Rally have no
lives or health word, so there is no such case.

An attract demo moves the same words the game does (Daytona USA's speed reads
262 to 320 in its demo; the lives and power words above), so a gate is
evidenced by a long no-input attract run from power-on, read every 2 to 20
frames, demo play included, recorded in the table's note and the game's
"Surround signals" section. The clock gates need it too: "the clock reads 0 in
attract" is the claim. Every clock gate as now shipped has been read over a 30,000-frame
no-input run from power-on, every 10 frames, and stays shut through it. That
run found the demo races of Motor Raid and Wave Runner holding the clock
at 1200, so a clock above 0 was open through them; their gates are now the
clock and a mode word (Motor Raid `0x517a80` equal to 1, Wave Runner
`0x511e30` equal to 0), each shut through the whole run and open at every
sample of a played race. Over Rev's and Sega Water Ski's
clocks stayed 0 and 5940. Daytona USA's, the Touring Car's, Indy 500's, Manx
TT's, Top Skater's and Sega Rally's clocks read 0 at every sample, so their
gates need no second word; Daytona USA, Manx TT and Top Skater record demo
races moving their other words in that run, and Sega Rally's note covers its
demo, while the Touring Car's and Indy 500's runs saw no demo race at all
(their notes say so). A gate is still shown only for
the courses and stages run; a demo on another course is not covered.

**Versions of a game.** A version (a clone) may keep a value at another
address, so it shares its parent's table only where running both showed the
addresses to hold the same thing (2026-12-28: one input script on each, the
table's words read every 25 or 40 frames).

- *Confirmed (by running it), the same values at the same frames:* `topskatrj`,
  `topskatru`, `srallycb`, `vcopa`, `manxttc`, `zeroguna`.
- *Confirmed (by running it), the same clocks or lives, with other values a
  little apart because the run differs:* `daytonas`, `daytonase`, `daytonat`,
  `daytonata`, `overrevb`, `zerogunj`, `zerogunaj`, `pltkidsa`, `dyndeka2`.
- *Confirmed (by running it), though the fights go differently:* `vf2o`, `vf2a`,
  `vf2b`, `doaa`, `lastbrnxj`, `lastbrnxu`, `sfight`: the gauges have the
  parent's full value, and a win is counted as the other gauge runs out.
  `vonj`: the gate is the parent's, and the gauges start full and fall.
- *Tables of their own (confirmed by running them):* `srallyp`, the parent's
  without the place, which does not read the same there; `dayton93`, `stcca`
  and `stccb`, the parent's clock with the speed at another address;
  `indy500d`, `indy500to` and `vstrikro`, their clock or states at other
  addresses. `dayton93` has no place and no cabinet lamps yet.
- *No table, so their bezels follow the controls:* `daytonagtx`, `daytonam`,
  `dynmcopb`, `dyndek2b` and `dynmcopc`. They do not play yet
  ([variants](variants.md)), so there is nothing to read.
  A test (`every_version_has_a_table_or_is_listed_without_one`) keeps this list.

To see what a game offers, read its table in
`crates/romset/src/games/signals/<set>.txt` (one line a signal, each with the
note of how it was found), or its "Surround signals" section. A signal not
in the table is not there, and a `bind` to it is skipped.

A table line turns the game's word into its 0 to 1 with a scale: `LO HI` (or
`HI LO`, downwards), `MAX`, a test (`le 300`), `raw`, `field` for a place in a
field, or `over ADDR:WIDTH`, the word over a maximum the game keeps in a second
word, for a gauge whose full value changes with the character or the opponent
(Virtual-On's armour). An `over` level is absent while that maximum reads 0,
and `valid A B` still tests the word itself. A gate line may test up to four
words joined by ` & ` (Virtua Striker's is `gate|0x5144b0:l|eq 7 & 0x513c80:l eq 3 & 0x513c84:l ne 0`), and holds
while every one does, for a game where no one word marks play alone (Virtua
Striker: its main state says a human game, its match state says a match, and
the demo runs the match state too; Zero Gunner, Virtua Cop 2, Dynamite Cop, The Last Bronx, Motor Raid and Wave Runner also use two words). Separate gate lines still OR. The format's
full notes are at the top of `crates/romset/src/games/signals.rs`.

**The play gate.** A game's attract demo moves the same words the game
does (Daytona USA's speed reads 262 to 320 in its demo), so a table can
carry a gate: a word (or up to four, all true) and what it must be while a credit is in play. While a
game has a gate and it is closed, every `game.*` signal is absent, so a
frame falls back to the controls and the lamps in attract instead of
following the demo; `game.playing` reads 0. A gate is best a flag the game
keeps; where none was found it is derived (the race clock above 0), with the
limits above. A table with a gate line for each player also hides that player's own
`.p1` or `.p2` levels (and their events) while that player is not in. **Lamps are never
gated**: a cabinet's lamps blink in attract and the frame should too.

The signals are read on this machine, at each redraw, through the machine's
board-neutral signal port (work memory, the output lines and the controls),
as the game last left them, for display only: nothing reads back into the
game, so state hashes do not move, and the read is a few words and bytes
(not measured). The surround runs for a game played alone or over the
network, each machine reading its own game, so network play has nothing to
send; it is not drawn in a same-screen link. Every address was found in one
set and mostly one stage or course, with default settings; none is checked
in a linked game.
`remodel ram show` and `session.read` read the output registers too, as the
bytes at `0xF0000000 + N` (register N), which is how the lamp bits are found.

```
bind = streaks game.speed 0.1 0.9 0.1 1 smooth 250
bind = streaks input.gas 0 1 0.1 1 smooth 350
bind = start lamp.start
bind = start input.start 0 1 0.12 1 smooth 60
bind = spill game.time_low 0 1 0 0.3 smooth 400 add
```

A bind fed by a `lamp.*` signal holds its peak (see "Flash limits").
Binds fed by `input.*` are not held unless they say `decay`.

*Example* (a sidecar for a racing frame, art not shipped):

```
layer = spill rows
layer = streaks
lamp  = start 1200,768,160,160 #fff0c8
lamp  = view1 308,778,140,140 #ff4a4a
bind  = streaks game.speed 0.1 0.9 0.1 1 smooth 250
bind  = streaks input.gas 0 1 0.1 1 smooth 350
bind  = start lamp.start
bind  = start input.start 0 1 0.12 1 smooth 60
bind  = view1 lamp.view1
bind  = view1 input.view1 0 1 0.12 1 smooth 60
```

## Flash limits

Nothing the surround draws can strobe, whatever the game draws or the
player presses. The limits, all in `crates/play/src/surround/mod.rs` and
`surround_light.wgsl`, all held by tests:

- **The small copy** of the picture that the spill and the lighting are made
  from eases towards the picture with a 0.12 s time constant and changes by
  at most 2.5 full ranges a second (0.4 s from black to white). A picture
  flashing black and white faster than 3 Hz moves the copy by under a third
  of the range. A slower flash does swing it fully, in about 0.4 s: that is
  at most one full swing in 0.8 s, which is no more than the general limit
  of three flashes a second. The copy is made every second redraw (its ease
  covers both redraws' time), so a flash a redraw long is seen by half of
  the copies.
- **Lit frame.** Every moving lighting effect (glow, room light,
  reflection, wall glow) reads that copy. On top of that, the pass adds up
  the gains with which a frame pixel follows the copy (the room light's
  range times the pixel's brightness, the glow's strength there, the
  reflection's) and, where the sum is over 1, scales the moving parts down
  together, so a lit pixel never changes faster than the copy does, at any
  level (`the_lit_frame_follows_the_flash_limit` and
  `the_wall_glow_follows_the_flash_limit` drive a white and black flash at
  Showroom and check it; the wall glow is one term of gain at most 0.62). The
  screen shadow and the glare are static.
- **Bound values** (lamps, the spill's brightness, the streaks' rate) are
  held to their range and move by at most 2.5 of it a second, whatever the
  binding says, so a mashed button cannot make one strobe. `attack`, `release`
  and `sub` change how a value is reached, not this; a `pulse` is held to 3
  hertz and is limited by the same swing, and no `flicker` swings up more than
  three times in a second.
- **Lamps fed by the game's output** (`lamp.*`) blink as the cabinet's do:
  Daytona's chosen view lamp is 8 frames on, 8 off, 3.59 Hz at 57.5 Hz,
  which is more flashes a second than the general limit of three. A bind fed
  by a `lamp.*` signal therefore **holds its peak and lets it fall over
  0.55 s** (about two blink periods, `decay 550`, the default for a `lamp.*`
  bind; `decay` sets it for any bind), then goes through the usual smoothing
  and the 2.5-ranges-a-second cap: a blinking lamp reads as lit with a ripple
  of about a quarter of its range, and a lamp that goes off for good fades out
  in about half a second.

## Importing a RetroArch overlay

`remodel bezel import PATH [options]` converts an overlay you already have
into a frame and its sidecar (guide: [Bring a RetroArch
overlay](bezels.md#bring-a-retroarch-overlay)). reModel ships and fetches no
overlay packs; the command only reads the files you name and writes only the
output folder.

| Option | Meaning |
|---|---|
| `PATH` | An overlay `.cfg`, a game `.cfg` naming one (`input_overlay`), or a PNG, WebP or JPEG image. |
| `--game SET` | Name the output after the game (`SET.png`, `SET.txt`); the check is run for that game. |
| `--name NAME` | Name the output `NAME` (no path separators). Without `--game` and `--name` the cfg's or image's file name is used. |
| `--out DIR` | The folder to write to, given after `import` (`--out` before `bezel` is refused, exit 2). Default: `bezels/` in the data folder; the full folder is printed before anything is written. |
| `--force` | Overwrite an existing `NAME.png` or `NAME.txt`. Without it nothing is written if either exists. |
| `--dry-run` | Say what would be found and written, and where; write nothing. |
| `--fit-4x3` | Snap a window that is not about 4:3 (within 0.05) to the largest 4:3 rectangle inside it, centred. |
| `--screen WxH` | The screen size the viewport is in. Default: `video_fullscreen_x/y` of the cfg, else the image's own size. |
| `--viewport X,Y,W,H` | The game picture's area in screen pixels, over the cfg's custom viewport. |

What is read:

- Overlay cfg: `overlays`, `overlayN_overlay` (the image), `overlayN_name`,
  `overlayN_full_screen`, `overlayN_rect` (reported if not the whole image).
  Descriptors (buttons, hit boxes, `normalized`) are not read. Values may be
  quoted; `#` starts a comment. With several overlays the first one that is
  landscape (not named `portrait`/`vertical`, not taller than wide) is taken,
  and said.
- Image paths are relative to the cfg's folder, as documented; Windows
  separators (`\`) are accepted. `..` is followed, and the path the image
  was read from is printed. A drive letter or UNC path (`C:\...`,
  `\\host\...`) and `~` cannot be resolved here and are refused: copy the
  image next to the cfg. An absolute path is used as written.
- Game cfg: `input_overlay` (the overlay cfg, relative to the game cfg),
  `custom_viewport_x/_y/_width/_height` (pixels of the screen from its top
  left), `video_fullscreen_x/_y` (the screen), and `aspect_ratio_index` and
  `video_aspect_ratio` (reported only). A viewport is used when the overlay is
  `full_screen = true`, or when you give `--viewport`; otherwise the overlay
  is drawn over the game's viewport and the see-through area is used.
- The window: the viewport scaled from the screen to the image (values over
  a million pixels are refused), else the largest see-through area (alpha
  under 50%) of the image with its edges found at full size, else an error
  that says to give the viewport. If that area fills less than 95% of its
  bounding box (a see-through line out to the edge, a notch), it is not a
  clean rectangle: the largest rectangle of see-through pixels inside it is
  used instead, and said. A window covering 97% or more of the image, from
  the alpha or the viewport, is an error (no frame is left), as is one under
  32 pixels a side.

What is written: `NAME.png` (always PNG; scaled down once if over 4096 on a
side, the window with it) and `NAME.txt` with a comment naming the source file
(its name only), `window = x,y,w,h` and `lighting = off`. Then the same
report as `remodel bezel check`. Input images over 16384 pixels a side or 64
million pixels are refused, as the player refuses them. A transparent hole
read from the alpha is written as a `window` line, so its corners are square.

Not supported: shader-based bezel presets (`.slangp`, `.glslp`), overlays
without an image, descriptor-only overlays, WebP output.

Files are written without following links: an existing output is refused
without `--force`, and a symbolic link is never written through, with or
without it. The sidecar is written first and removed again if the picture
cannot be written. Anything that is not a regular file (a pipe, a device) is
refused before it is opened.

Exit codes: 0 done (dry run included); 1 nothing written or the check found
errors (a missing or unreadable image, no window, an existing output, a bad
name); 2 the command was misused.

Sources for the format: RetroArch's public documentation,
<https://docs.libretro.com/development/retroarch/input/overlay/> (the
overlay cfg keys and path rules) and
<https://docs.libretro.com/guides/libretro-overlays/> (a game's
`input_overlay`). The custom viewport and aspect keys are read as they stand
in a config file (`custom_viewport_x/_y/_width/_height`, `video_fullscreen_x/_y`,
`aspect_ratio_index`, `video_aspect_ratio`); the documentation pages used here
did not describe them, so their meaning (screen pixels from the top left) is
treated as unconfirmed.
No RetroArch source or overlay pack was consulted.

## Costs and limits

The surface is asked for `COPY_SRC` (where the GPU offers it) only while a
pass reads the picture back (the spill, the lighting, kept a little after
the last one) or `--frame-log` does, so the pass can copy the picture out of
it; a picture that fills the window, a hidden frame and Frame Off with Edge glow Off, and a frame that asks for no layers with Edge glow Auto, never
ask. Without it the spill is dark, the lighting is off and the rest still draws. The pass runs on the window only
(not in a same-screen link or the launcher's previews; it is in network
play) and the web build does not have it. The border pass is scissored to the area outside the picture (and
the thin band inside its edge), so the picture's middle costs nothing. Its
GPU time, the frame's drawing included, is in `docs/gpu.md` ("The surround pass"). Images (`image`) cost one texture and
a read in each image's box ("Images").

On a slow GPU, set Edge glow Off and Lighting Off (or Frame Off). Measured on an
NVIDIA desktop GPU at full clock, the surround pass alone is 0.15 to 0.7 ms from
1080p to 4K and 1.14 ms with wings at 7680x2160; image layers add nothing
measurable. Lighting Off alone saves only about 10 to 15%, since the frame's
own spill and streak layers keep drawing; Edge glow Off with Lighting Off costs
about 0.02 ms, and Frame Off nothing.

The pass's textures are held to what the GPU allows. A frame whose art, light mask,
wing, marquee or image picture is larger on a side than the GPU's textures (2048
on some older GPUs; the player scales pictures down to 4096 on loading) is not
drawn: one `bezel:` line says so, and the picture is drawn as without it. The images' bake (only what lies outside
the picture, at the window's size) is held to twice the window's area and 8192
pixels on a side; an image that would take it past either is left out whole,
with a `bezel:` line naming it, and the rest are drawn. With nothing to draw
(Frame Off with Edge glow Off, a picture that fills the window, a session that
draws none) the surround reads no game signals and makes no frame lookup.

## Covers

*Covers* are separate artwork: a picture of your own in place of reModel's
poster, wherever one is drawn (Showcase, the Library, the game's page). Chosen on the game's page, on the **Cover**
tab: a row of the covers there are (ours, the folder's, your photos), where A puts the lit one on. Its last tile,
**More, title and fit** (or Y), opens the Cover page:

- **Choose from the covers folder**: any PNG, WebP or JPEG in
  `<data>/covers/`, whatever its name. **Choose from your photos**: the
  pictures photo mode took of this game. **Back to ours** shows our poster
  again and leaves your picture where it is; with your picture missing or
  unreadable the same row is **Forget it**, and until then the choice is kept,
  so the picture shows again if the file comes back.
- **Title** (off to begin with) letters the game's name over your picture, as
  on our posters, on a darkened foot.
- **Fit**: **Fill** cuts the picture to the cover's 2:3 from the middle;
  **Show whole** keeps all of it over the same picture blurred and darkened.

A choice belongs to the title, so its versions share it, and is kept in
`<data>/covers/choices.txt`. Without one, a picture named
`covers/<set>.png`, `.webp`, `.jpg` or `.jpeg` is used (the set, its parent,
then its title, are tried in turn). A cover is at most 1536 pixels tall; a
picture under 16 pixels on a side, over 16384 a side or over 64 million
pixels is refused. One that cannot be read is logged as `cover PATH: reason`
and our poster shows. Pictures are read and scaled off the drawing thread. A
file changed or added by hand is picked up when the launcher's game list is
next built: at start, coming back from a game, or a scan of the ROM folder.

## The note under Screen shape

A dim line under the row, on both pages, shows only when what is drawn differs from the row's value:
a frame with no extend spans (picture held at 4:3), a 16:9 picture on a 16:9 display (the frame is
drawn smaller), Fill the screen on a display the frame as made already fills (the shape is 4:3), a stored
Frame fit of As made, and a frame at the widest picture its spans allow (it names the shape reached).
Frame Off draws no frame and no line.

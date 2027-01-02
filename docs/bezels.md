# Bezels: guide

A bezel is artwork round the game's picture, like the plastic and the panels
round a cabinet's screen. reModel draws one for every game when the window is
wider than 4:3, and you can replace it with your own, make it light up from
what the game is doing, and give the launcher your own covers.

This page is the short way through. Every rule, key and limit is in the
[bezels reference](bezels-reference.md); the links below go there. To make
artwork with an image generator and the tools that cut, wire and check it, see
[Bezel art: making frames](bezel-art.md).

## Turn bezels on

The Picture page of the Esc menu (and of System settings, for every game) has
a Shape and frame group with four rows, in this order:

1. **Screen shape** (also under Settings, Picture): 4:3, 16:9 or Fill the
   screen. A frame with `extend` spans widens to follow it; a line under the
   row says when what is drawn differs.
2. **Frame**: Off, Auto, one of your frame files or a built-in frame. Auto
   uses your own frame for the game if you have one, else a built-in frame if
   there is one for the game (Top Skater, Rail Chase 2, Virtua Fighter 2, and
   driving and light-gun cabinets: the list shows them as `built-in: NAME`),
   else the reModel cabinet (Sunburst in the Three inks look), which every other game
   has. Its value says which
   ("Auto: daytona.png", "Auto: Driving cabinet (built-in)"). All six cabinets for any
   game (reModel, Summit, Sunburst, Zap, Candy and Thunder) are at the end of the list.
3. **Edge glow**: the game's own picture carried outwards as light behind
   the frame. Auto (the default) draws what the frame's own text file asks
   for (speed streaks, a spill) and nothing for a frame that asks for none;
   On always draws the glow; Off never does.
4. **Frame lighting**: how much the picture lights the frame (Off, Subtle,
   Cabinet, Showroom). Auto takes the frame's own suggestion.

Two more rows are on the Advanced page, in the Frame group: **Frame fit**
(Follow picture, the default; As made; Plain frame; No frame when wide) and
**Side fill** (what fills the sides on a very wide display). Frames are never
stretched.

A row that cannot do anything now is dimmed and says why. Details:
[Bezel settings](bezels-reference.md#bezel-settings).

Model 3 sets have the same rows, frames, edge glow and lighting,
drawn by the same code: Auto finds the set's own frame, its title's, its
cabinet kind's (the built-in `kind-driving` frame for the driving games) or
`board-model3`, and the lamps and streaks follow the game's own signals where
its table has them: every ready title, though not every version (Sega Bass
Fishing's tells only whether it is being played, Virtua Striker 2's that and
the time left). There are no built-in strips
for a Model 3 set. Details:
[Which frame is used](bezels-reference.md#which-frame-is-used).

## Make your first frame

A frame is one PNG (or WebP) the size of your window, with a see-through
hole where the game shows. This makes one for Daytona USA at 1920x1080, with a
4:3 hole of 1200x900 pixels whose top left is at 360,90, using ImageMagick;
any image editor does the same. (ImageMagick 6 has `convert` in place of `magick`.)

1. Make the picture. Anything opaque round the hole will do for a first try:

   ```
   magick -size 1920x1080 xc:'#20242c' -alpha set \
     \( -size 1920x1080 xc:none -fill white -draw "rectangle 360,90 1559,989" \) \
     -compose DstOut -composite png32:daytona.png
   ```

   The hole is where the alpha is 0 (anything under 50% counts). The player
   finds it from the alpha: no other file is needed.
2. Put it in the `bezels` folder of the data folder: `bezels/daytona.png`.
   The data folder is `out/` when you run from the source tree, else
   `~/.local/share/remodel` on Linux, `~/Library/Application Support/remodel`
   on macOS and `%APPDATA%\remodel` on Windows ([Files](play.md#files) has the
   rest, including portable mode). The name is the game's set name: the name of its ROM zip without `.zip`
   (`daytona` for `daytona.zip`). A name
   such as `kind-driving.png` or `default.png` is used by every game it
   covers ([Which frame is used](bezels-reference.md#which-frame-is-used)).
3. Start the game. With Frame on Auto it now says "Auto (daytona.png)". Make
   the art at the size you will see it: 1920x1080 for a 1080p display,
   3840x2160 for 4K ([Frame files](bezels-reference.md#frame-files)).
4. To save a picture of the frame with the game in it, run the game for a
   fixed time and shoot the last frame:

   ```
   make play GAME=daytona PLAY_ARGS="--aspect 4:3 --no-sound --no-splash --input coin-start --seconds 20 --shot frame.png"
   ```

   This opens a window for the 20 seconds; the picture is drawn at its own
   size (1920x1080 unless `--shot-size 3440x1440` or another size says
   otherwise), whatever the window's. With an installed player, the same
   flags go to `remodel-play`.

A text file with the same name, `bezels/daytona.txt`, is optional. This one
suggests a lighting level and marks a plain span in the top and in the bottom
border that may be repeated to widen the frame for a wider picture:

```
lighting = cabinet
extend   = top 500-700
extend   = bottom 500-700
```

The keys are in the [sidecar reference](bezels-reference.md#sidecar-reference).
A frame made for 4:3 also works in a window of another shape: see
[Picture shapes and ultra-wide displays](bezels-reference.md#picture-shapes-and-ultra-wide-displays).

In a window taller than 16:9 (a 16:10 laptop, say) the frame stands on the
bottom edge and the spare height is above it. Draw your art to the image's bottom
edge; a `trim` line lets its sides run off the window so that it is drawn bigger
there ([Windows taller than 16:9](bezels-reference.md#windows-taller-than-169)).

## Light it up from the game

The same text file can make the frame react. Streaks that follow Daytona's
speed (Edge glow Auto, the default, shows them; Off hides them), and a lamp on a button that
lights with the game's own view lamp, or with the button if the game has no
lamp for it:

```
layer = streaks
lamp  = view1 300,1000,60,60 #ff4a4a
bind  = streaks game.speed 0.1 0.9 0.1 1 smooth 250
bind  = streaks input.gas 0 1 0.1 1 smooth 350
bind  = view1 lamp.view1
bind  = view1 input.view1 0 1 0.12 1 smooth 60
```

The first `bind` maps the game's speed from 0.1 to 0.9 of its maximum onto a
streak rate of 0.1 to 1 (below 0.1 it stays at 0.1, above 0.9 at 1), and
`smooth 250` eases changes over about a quarter of a second. Each `bind` line maps a signal to a target. For each target the first line
whose signal the game has is used, so the `input.gas` line takes over in a
game that has no speed. A line ending in `add` is added on top instead of
competing, and `decay` makes a value fall slowly from its peak:

```
bind = spill game.speed 0.5 1 0 0.2 add
bind = view1 lamp.view1 decay 800
```

The first adds up to 0.2 to the glow's brightness as the speed goes from half
to full; the second holds the view lamp's peak and lets it fall over 0.8
seconds. A game's clock is `game.time_low` (1 once the clock is low, as in
`bind = spill game.time_low 0 1 0 0.3 add`) in Sega Rally, Sega Touring Car
and Indy 500; Daytona USA has no such signal, and a `bind` to a signal the
game lacks is skipped.
Which games have which signals, the exact syntax and the limits on how fast
anything may change are in
[Surround layers](bezels-reference.md#surround-layers) and
[Flash limits](bezels-reference.md#flash-limits). The signals are from
the running game and only draw round it; they never change it.

### Pictures that light up

A lamp is a glow. To light a drawn button instead, give the frame's art the
button unlit, and put the lit version over it as an `image` whose opacity
follows the game:

```
image = view1 view1-lit.png 308,778,140,140
bind  = view1 lamp.view1 0 1 0 1 smooth 60
```

`view1-lit.png` is a picture beside the frame (the same size as its box in
the art, with transparency where the frame should show through). Unbound, an
image is fully shown; bound, its opacity is the value, so the unlit art
shows through at 0 and the lit picture at 1. Two images on one box
(an "off" and an "on" one) crossfade with two binds, the second with its
remap reversed (`0 1 1 0`: 1 at rest, 0 when the lamp is lit):

```
image = lamp-off off.png 308,778,140,140
image = lamp-on  on.png  308,778,140,140
bind  = lamp-on  lamp.view1
bind  = lamp-off lamp.view1 0 1 1 0
```

Images follow the frame when it widens (Follow picture), keeping their own shape, and the frame's lighting treats
them as the art. See [Images](bezels-reference.md#images).

A lamp or an image can sit on a side panel too: end its line with `on left`
or `on right`, and give its box in the wing picture's own pixels, for example
`image = badge badge.png 40,300,120,120 on right`. It follows the wing (scaled,
mirrored and cropped as the wing is) and is not drawn where the wing isn't.
See [On the wings](bezels-reference.md#on-the-wings).

## Bring a RetroArch overlay

If you already have a RetroArch overlay (a bezel for the game, with a
see-through hole where the picture goes), `remodel bezel import` turns it
into a frame. These are your own files: reModel does not ship, fetch or
list any overlay pack, and the command reads only the files you point it at.
Many packs carry logos or artwork you may not be free to share; the frame
stays in your data folder.

```
remodel bezel import ~/overlays/daytona.cfg --game daytona
```

`PATH` can be an overlay `.cfg` (the one with `overlay0_overlay = ...`), a
game's own RetroArch config that names an overlay with `input_overlay` (and
may carry a custom viewport), or just the overlay's PNG. It finds where the
game's picture goes (the custom viewport if there is one, else the largest
see-through area), writes `NAME.png` and `NAME.txt` (a `window =` line and
`lighting = off`, because an overlay has no lamps) into the bezels folder,
and runs `remodel bezel check` on the result. `--game SET` names the frame
after a game; `--name NAME` after anything else (`kind-driving`, `default`);
otherwise the cfg's own file name is used, and you are warned if the player
would not look that name up. Try `--dry-run` first: it writes nothing.

An existing frame of that name is never overwritten without `--force`. If
the window is not 4:3 it is kept and said; `--fit-4x3` snaps it to the
largest 4:3 inside it. Overlays that only paint a shader-based bezel
(`.slangp`/`.glslp` presets) are not supported; neither are
overlays with no image of their own. The full list is in
[Importing a RetroArch overlay](bezels-reference.md#importing-a-retroarch-overlay).

## Covers

A cover is a picture for a game's tile in the launcher: put
`covers/daytona.png` (or `.webp`, `.jpg`, `.jpeg`) in the data folder. It is
cut to the tile's 2:3 from the middle. It is read when the launcher builds
its list: at start, when you return to the launcher from a game, and when
the ROM folder is scanned again, so a new cover shows up then
([Covers](bezels-reference.md#covers)).

## My frame is not showing

- **Check the Frame row.** Auto with a built-in frame's name, or "Auto: none",
  means no frame of yours is in use for this game (there is none, or the one
  found could not be used: see the log). A frame you picked
  by name that is not in the folder is replaced by the automatic choice.
- **Check the name.** The file is looked for by the game's set name
  (the ROM zip's name without `.zip`: `daytona`), then `kind-driving`, a board name, and `default`, each as
  `.png`, `.webp`, `.jpg` or `.jpeg`. The whole order, and the names for
  other games, are in [Which frame is used](bezels-reference.md#which-frame-is-used).
- **Read the log.** The player logs every frame it uses or skips, in
  `play.log` in the data folder and on the terminal. `bezel: daytona uses
  daytona.png` says it worked; `bezel: skipped daytona.png: ...` says why it
  did not (a JPEG has no alpha; a PNG with no see-through hole needs a
  `window = x,y,w,h` line in its text file; a hole narrower than 1 to 5 or
  wider than 8 to 1 is refused).
- **On a slow GPU,** set Edge glow Off and Lighting Off (or Frame Off); Lighting
  Off alone saves little ([Costs and limits](bezels-reference.md#costs-and-limits)).
- **Restart the game after editing a file.** Files are read when a game
  starts or when the Frame setting changes, not when they change.
- **No frame in a same-screen link, photo mode or the web build.** Frames
  are drawn for a game you play alone or over the network (`--host`,
  `--join`): each machine reads its own game and nothing is sent. The
  launcher's Showcase shows the game's bezel art beside its preview, as a
  plain picture: no light, lamps or your own frame files (and nothing with
  Frame set to Off). Its other previews have none.
- **Very large files.** A picture over 16384 pixels on a side or 64 million
  pixels in all is refused with a message, and one over 4096 a side is
  scaled down when it loads ([Costs and limits](bezels-reference.md#costs-and-limits)).
- **Lines in the text file that did not read** are logged one by one as
  `bezel: daytona.txt: ...` and skipped.
- **Let the player's own reader look at it.** `remodel bezel check FRAME` says
  the window found, the lamps and binds, the limits and whether the file name
  is looked up ([Check it](bezel-art.md#check-it)).

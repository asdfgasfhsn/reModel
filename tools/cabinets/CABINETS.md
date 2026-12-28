# Cabinet drawings

The launcher shows a small line drawing of the cabinet a game shipped in.
The drawings are made by the two scripts in this folder and stored as
`assets/cabinets/GAME.cab.json`. They are original drawings: simple solids
rebuilt from a cabinet's proportions, with no logos, side art or lettering.

```
python3 tools/cabinets/cabs.py assets/cabinets            # all of them
python3 tools/cabinets/cabs.py assets/cabinets vcop bel   # some
python3 tools/cabinets/render.py assets/cabinets/vcop.cab.json full 900 '#0b0e14' out/vcop.png
```

Python 3 only, no packages. `render.py` needs `rsvg-convert` and is for
checking; the player draws the files itself. Never edit a `.cab.json` by hand.

## The rule: no confirmed source, no drawing

A game gets a drawing only after someone has looked at a photograph, a flyer
or a manual figure of **that game's own cabinet**. An invented cabinet is
worse than none.

One exception: a stick-and-button game with no cabinet of its own that we
know of gets the **general upright** (`upright`, or `general` with two buttons
a player) and is listed as a stand-in below. It shows no feature that would
claim to be the game's own. Any other game without a source gets no drawing
and the launcher leaves the space out.

## Finding and looking at sources

- Good places: Wikimedia Commons (photographs), and the International Arcade
  Museum's page for a game (arcade-museum.com: cabinet photographs and
  scanned flyers; the back of a flyer often has the maker's outline drawing
  and sizes in millimetres or inches).
- Not sources: emulator sites, artwork packs, other launchers' art.
- Look, do not trace. Note proportions (width against height, where the
  screen starts, how far the seat stands off) and the two or three parts that
  make the cabinet itself: a sign's shape, a rail, a seat's back. Then close
  the picture and build it from solids.
- Do not save the pictures into the repository, and do not copy logos,
  lettering or side art.
- Record what was looked at, as text, in the `GAMES` table at the end of
  `cabs.py` (and in the list below), with how sure the drawing is. Use the
  maker's sizes where a flyer gives them; say so in a comment.

## How a drawing is described

Shapes are given in centimetres in 3D: **x** across, **y** from the cabinet's
back towards the player, **z** up. `kit.py` projects them with one fixed
camera, the same for every cabinet: no perspective, turned 38 degrees and
raised 29 degrees, so the viewer stands behind the player's right shoulder
(`TH`, `PH` at the top of `kit.py`). Each drawing is then scaled to fit a
240 unit square with a 10 unit margin, standing on its bottom edge, so
cabinets are not to one scale with each other.

Parts are painted **back to front**: add the far, low parts first and the
parts nearest the viewer (high x, high y) last. A later part hides what is
behind it.

### Parts (`Cab` in `kit.py`)

| Call | What it makes |
|---|---|
| `extrude(profile, axis, c0, c1)` | A solid: a closed outline pushed along an axis. Along `'x'` the outline is in (y, z), along `'y'` in (x, z), along `'z'` in (x, y). Most of a cabinet is one side outline pushed across its width |
| `box(x0, y0, z0, x1, y1, z1, r)` | A block, edges rounded by `r` |
| `face(points, fill, fine, tone)` | A flat shape lying on the part before it: a screen (`tone=3`), a sign's face or a door (`fill=False`: outline only) |
| `line(points)` | A loose line: a cord, a seam |
| `tube(points, thick)` | A bar or rail along a path |
| `disc(centre, normal, r)`, `ball(centre, r)` | A wheel, a knob |
| `rot_x(y, z, deg)`, `rot_y(x, z, deg)`, `reset()` | Tilt what follows about a point: a seat back, a leaning bike |
| `with c.one():` | Everything inside is one object, so the edges between its pieces stay light |

A point in an outline may carry one more value: a corner radius in
centimetres, or `'s'` for a point the outline flows through smoothly.
`fine=True` marks detail that is left out of the small drawing.

`cabs.py` builds on these with shared pieces: `screen`, `wheel`, `controls`,
`seat` (kinds `bucket`, `rally`, `pilot`, `racer`), `sill`, `bike`, `pistol`,
`mounted`, `sticks`, `coin_door`, `upright_body`, and the body outlines
`HOUSE` and `TALL`. Use them before writing a new one.

### Tones and line weights

Every filled face is solid and gets one of four tones by the way it faces:
0 top, 1 towards the player, 2 side, 3 glass. A curved surface takes the tone
of its longest stretch; tones change only at a sharp corner.

Lines have three weights. `kit.py` works them out; a drawing does not set
them:

| Weight | Where | Width, full | Width, small |
|---|---|---|---|
| 0 | the outline, and edges between separate objects | 1.5 | 2.6 |
| 1 | edges inside one object | 0.85 | 1.5 |
| 2 | `fine` detail | 0.55 | left out |

Hidden lines are removed, a line stops a little short where it passes behind
another object, and lines that would run nearly on top of each other are
reduced to the heavier one.

### Checks

Parts that should sit centred on, touch, or stay within another part are
checked when the drawing is built; a failed check is printed and makes
`cabs.py` exit with an error:

```
c.centred('sign on the cabinet', sign_x0, sign_x1, body_x0, body_x1)
c.touches('board on its stem', board_bottom, stem_top)
c.within('rail feet on the stage', foot_y0, foot_y1, stage_y0, stage_y1)
```

Add one for every part whose place is meant, not accidental. Then render the
drawing at 900 and at 108 pixels and look at it: the checks do not see a part
that is in the right place and still reads wrong.

## The file format

```
{ "box": 240,
  "full":  { "widths": [1.5, 0.85, 0.55],
             "length": 1234.5,
             "faces": [[tone, x,y, x,y, x,y, ...], ...],
             "lines": [[weight, x0,y0, x1,y1, ...], ...] },
  "small": { ... } }
```

- `box`: the drawing sits in a square 0..240, y down.
- `faces`: flat triangles, six numbers each after the tone, back to front,
  opaque. The colours for tones 0 to 3 come from the launcher's look.
- `lines`: open polylines in drawing order; `widths[weight]` is the stroke
  width in box units, 0 meaning skip.
- `length`: the total length of all lines.
- `small`: the same drawing without fine detail and with heavier lines, for
  sizes around 108 pixels.

To draw: scale by size/240, paint the triangles in order, then stroke every
polyline with round joins and caps in the look's line colour, on top of all
faces. There is no clipping or depth test to do. To draw it in stroke by
stroke: stroke the polylines in order up to a running length `t * length`,
and fade the faces in over the last third.

Games that share a cabinet get identical files, one per game id.

## Adding a cabinet for a new game

1. Find and look at pictures of the game's own cabinet (above). None: a
   stick-and-button game gets the general upright, listed as a stand-in; for
   any other, stop.
2. If it shipped in a cabinet that is already drawn (the American upright,
   for one), add a line to `GAMES` pointing at that function. Done.
3. Otherwise write one function in `cabs.py` that returns a `Cab`. Start from
   the nearest existing cabinet. Give sizes in centimetres; put the body down
   first, then signs, then what stands in front, far side before near side.
4. Add placement checks, and a line in `GAMES`: title, function, what is
   drawn, what was looked at, how sure.
5. Build it, render it large and small, and look. Compare against the
   pictures for proportion; it should be recognisable from the outline alone.
6. Add the game to the list below.

## What was looked at

All pictures were looked at on the public web and not kept.

| Game id | Title | Drawn as | Looked at | How sure |
|---|---|---|---|---|
| `daytona` | Daytona USA | twin | Photographs "Daytona Twin.jpg" and "Sega Daytona USA Arcade.jpg", Wikimedia Commons | Sure |
| `srallyc` | Sega Rally Championship | twin | Photograph "Sega Rally Twin - Japanese Cabinet.jpg", Wikimedia Commons | Sure |
| `manxtt` | Manx TT Superbike | twin | Two cabinet photographs and the "Twin" flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the cabinet; the bikes are simplified |
| `hotd` | The House of the Dead | upright with gun stand | The American flyer with the cabinet in it, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one picture; the lower front is simplified |
| `topskatr` | Top Skater | stage with rails | Cabinet photograph and both flyers, the International Arcade Museum's page for the game (arcade-museum.com); the Japanese flyer's back gives the maker's outline and sizes (1,172 mm wide, 2,700 deep, 2,250 high) | Sure |
| `von` | Cyber Troopers Virtual-On | twin | The back of the Japanese flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Sure |
| `vf2` | Virtua Fighter 2 | American upright | The American flyers (which give the sizes) and one cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the American upright; in Japan the game ran in general sit-down cabinets |
| `vcop` | Virtua Cop | American upright with two holstered guns | Three cabinet photographs and the flyers, the International Arcade Museum's page for the game (arcade-museum.com) | Sure; the guns are over life size |
| `vcop2` | Virtua Cop 2 | American upright with two holstered guns | Two cabinet photographs, the International Arcade Museum's page for the game (arcade-museum.com) | Sure; same cabinet as Virtua Cop |
| `indy500` | Indianapolis 500 | twin | The twin on the Japanese flyer and one cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure; the seat shell is simplified |
| `sgt24h` | Super GT 24h | twin | One small photograph of the twin, the International Arcade Museum's page for the game (arcade-museum.com) (listed there as "Super GT 24") | Fairly sure: one small picture |
| `stcc` | Sega Touring Car Championship | twin | Two cabinet photographs and the flyers, the International Arcade Museum's page for the game (arcade-museum.com) | Sure |
| `overrev` | Over Rev | twin | The twin on the Japanese flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one picture |
| `motoraid` | Motor Raid | twin | Photographs of the twin and of one unit from the side, the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the cabinet; the bikes are simplified |
| `waverunr` | Wave Runner | sit-on watercraft | Cabinet photograph and the flyers, the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the layout; the hull is simplified |
| `skisuprg` | Sega Ski Super G | stage with poles | One cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one small picture |
| `segawski` | Sega Water Ski | stage with tow bar | The American flyer's back, which shows the cabinet and gives its sizes (52 in wide, 104 deep, 88 high), the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one picture |
| `gunblade` | Gunblade NY | upright with two mounted guns | Three cabinet photographs and the flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Sure; the guns are simplified |
| `bel` | Behind Enemy Lines | upright with two mounted guns | One cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one small picture |
| `rchase2` | Rail Chase 2 | tower, control desk and bench | Cabinet photographs and the Japanese flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the layout; details simplified |
| `desert` | Desert Tank | tower and tank hull | Cabinet photograph and the Japanese flyer's back, which gives the sizes (114 cm wide, 280 deep, 187 high), the International Arcade Museum's page for the game (arcade-museum.com) | Sure of the layout; the hull is simplified |
| `skytargt` | Sky Target | sit-down with flight stick | One small cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Not very sure: one small, soft picture |
| `fvipers` | Fighting Vipers | American upright | Cabinet photographs, the International Arcade Museum's page for the game (arcade-museum.com) | Sure it shipped in this upright in the USA |
| `lastbrnx` | Last Bronx | American upright | One cabinet photograph and the American flyer, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: the upright in the picture has a wider control panel |
| `schamp` | Sonic Championship | American upright | Cabinet photographs, the International Arcade Museum's page for the game (arcade-museum.com) | Sure |
| `dynamcop` | Dynamite Cop | American upright | Cabinet photographs, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: the pictures show uprights, one of them a converted cabinet |
| `vstriker` | Virtua Striker | American upright | One cabinet photograph, the International Arcade Museum's page for the game (arcade-museum.com) | Fairly sure: one small picture |

Sizes are the maker's where a flyer gives them and judged by eye otherwise.
The stick-and-button games share one drawing, the upright they were sold in
in the USA; in Japan they ran in general sit-down cabinets. The racing games
also came as single-seat or deluxe cabinets; the twin is drawn because it is
the one in the pictures. Hand guns are drawn over life size so that they
still read when small.

### Stand-ins: a general upright

Not a record of how these games were sold.

| Game id | Title | Why |
|---|---|---|
| `doa` | Dead or Alive | No picture of a cabinet found; sold as a kit for general cabinets. Three buttons, the same drawing as Virtua Fighter 2 |
| `dynabb97` | Dynamite Baseball '97 | No picture of a cabinet found. The bat levers the game reads are left out: how they looked is not known |
| `pltkids` | Pilot Kids | No picture of a cabinet found |
| `zerogun` | Zero Gunner | The one picture found shows a general cabinet, not one made for the game |

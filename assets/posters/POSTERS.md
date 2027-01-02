# Making a game's posters

How the launcher's posters and the Three inks frames are made, written so
that a poster for a game you have never seen comes out as one of the
family. The prompt of every picture so far is in [PROMPTS.md](PROMPTS.md).

Each game has two posters, one per look:

| Look | Folder | What it is |
|---|---|---|
| Default | `assets/posters/ID.webp` | a flat-shaded low-polygon scene from the game: its place, its light, its camera, one large subject in a moment of action; the bottom quarter is black with the cyan grid, for the title |
| Three inks | `assets/looks/three-inks/posters/ID.webp` | a screenprint on dark paper in two inks: one bold shape that reads in a glance, a quieter second read behind it; one fifth is bare paper, for the title |

Both are 600x900 WebP at quality 85, made at 1024x1536. The title is never
in the picture: the launcher sets it as text over the art ("Titles").

## Rules

These hold for every picture, and no deadline changes them.

- Original pictures only. Nothing from the game is copied: no frame, no
  texture, no screenshot goes into a picture or a prompt. You look at the
  game, then describe a new scene in your own words.
- No game characters and no likeness of one: not the face, the hair, the
  costume, the colours or the weapon that make a character theirs. People
  are plain mannequins or silhouettes. Robots, creatures and mascots are
  invented, with a different head, colours and weapon from the game's.
- No real vehicles: no car, bike, aircraft or boat that can be named. Say
  what the invented one looks like and give it one plain colour.
- No lettering of any kind: no words, numbers, logos, brands, sponsors,
  liveries, signs, flags of real countries or teams, scoreboards with
  digits. Billboards and banners are blank.
- No real person, and nothing taken from a flyer, a cabinet, a film or
  another artist's poster.
- One idea per game. No two posters of a look share an idea, least of all
  two of one kind (two racers, two fighters). The table at the end holds
  every idea used: read it before you write a new one.

## Steps

1. **Look at the game.** Take frames of it running, in play and not only
   the title screen:

       assets/posters/tools/poster-frame.sh GAME 75

   (run from the repository root, after `make release`; `PLAY=FILE` uses another build of
   `remodel-play`; a third argument names the PNG, by default
   `out/posters/frames/GAME-SECS.png`. Unseen, unheard and
   memory-capped; one run at a time on a shared machine. GAME may be a
   Model 3 set too; `ARGS` adds the player's options, as a Model 3 set's
   coin and start by `--keys` where the attract mode never plays: take
   them from `tools/m3-playthrough.sh`.) Attract modes
   differ and some loops are short: if a frame is a logo, a menu, a ranking
   or black, take another at 50, 100 or 150 seconds. Two frames in play are
   enough. Frames are for looking at and stay in `out/`. The game's own
   picture may carry real names (a real vehicle, a brand on a banner, a
   team): take the place, the light and the camera from it, never those.
   If no frame shows the opponent or the target, do not guess at the
   game's: invent one, plainly unlike anything real, or leave it out.
   Write down, in your own words: the place (what is on the horizon, what
   lines the road or ring the stage), the time of day and the sky, the three
   or four colours that carry the picture, where the camera sits, and what
   the player does most. Do not write a poster from what you remember or
   assume about a game: the frames corrected six of the first thirty-one
   (two "night" games play in daylight, a "tunnel" was an open track under
   a red sky, a "lake" was a tropical beach).
2. **Write the idea in one line** and compare it with the table at the end.
   If another game already has it (a kick coming at the viewer, a car alone
   on a road, a helicopter head-on), find another moment of the same game.
3. **Fill in the slots** for the look ("Default look", "Three inks look")
   in `posters.json`: the file is `{"note": ..., "games": {ID: {...}}}`, and
   a look's slots go in the game's entry as `"default": {...}` or
   `"ink": {...}`. Do not write `tries`: `make poster-keep` does.
4. **Make the picture:** `make poster-gen LOOK=default IDS="GAME"` (one
   image call per game; several games run at once, and both looks may run
   together). Read the prompt first
   with `make poster-print LOOK=default ID=GAME`.
5. **Look at it enlarged**, the whole picture at full size, against the
   checklist below. If it fails, change the slot that caused it and make
   another try (`tryN.png` beside the old one, each with its prompt in
   `tryN.txt`); do not hope a second run of the same words does better.
6. **Keep it:** `make poster-keep LOOK=default ID=GAME N=1`, then
   `make posters` (WebP, `titles.json`, the two sheets, `PROMPTS.md` and the
   table here). Look at the look's sheet (`out/posters/sheet-default.html` and
   `sheet-ink.html`; without a window: `chromium --headless=new
   --screenshot=OUT.png --window-size=1500,6000 file://.../out/posters/sheet-ink.html`)
   and check the title at the small tiles and the poster among its
   neighbours, in colour as well as idea.

## The command

    codex exec --skip-git-repo-check -s workspace-write "Generate an image: SUBJECT STYLE Save it as NAME.png in the current directory. Reply with the file path only."

run in an empty folder with standard input closed (`< /dev/null`;
otherwise it waits for ever). `assets/posters/tools/poster-gen.py` does this, keeps the
prompt beside each try, and builds the prompt from the entry's slots and
the look's fixed style text. Sizes: posters 1024x1536, converted with
`magick SRC.png -resize 600x900^ -gravity center -extent 600x900 -quality 85
DEST.webp` (`assets/posters/tools/poster-webp.sh`); bezels 1672x941. A picture takes two
to four minutes; eight at once is fine.

## Default look

Fixed style text (in `assets/posters/tools/poster-gen.py`; `{edge}` is the one slot in it):

> Portrait 2:3 poster, 1024x1536. Style: a flat-shaded low-polygon 3D scene
> in the manner of mid-1990s arcade hardware: crisp facets, clean saturated
> colours, no outlines, no film grain. One main subject, large, caught in a
> moment of action, in the upper three quarters of the picture. The scene
> has no hard bottom edge: toward the bottom quarter {edge}, thinning out
> into pure black, where a cyan neon wireframe grid floor runs back to a
> horizon line; the bottom quarter holds nothing else and is kept clear for
> a title to be added later. Absolutely no text, letters, numbers, logos,
> brand marks, sponsor decals, signage or stickers anywhere, and no
> recognisable characters. Original generic design, not based on any
> existing game, character, cabinet, flyer, poster, film, product or artist.

The entry in `posters.json`, under the game's `"default"`:

| Slot | What to write |
|---|---|
| `idea` | the picture in one line, for the table |
| `subject` | three to five sentences, in this order: the one large subject and what it is doing at this instant; where the camera is; the place, with three or four things that are in the game's own scenery; the light, sky and time of day; then the sentences that keep it generic (below) |
| `edge` | how this scene's ground comes apart into the black band, as a clause that follows "toward the bottom quarter": `tyre smoke and sparks trail down off the track`, `the snow falls away in powder and flying crystals`, `the deck's planks splinter and fall away`. Take it from the scene's own ground; that is enough to keep the posters from ending alike |

What makes a subject work:

- **One subject, large, and a moment.** Say "large", say where it is in the
  frame, and give it a verb that cannot be done standing still: leaping,
  thrown, sliding, swinging, bursting. A car "driving" comes out parked.
  Give a racer rivals close by, smoke, sparks or spray, and a low camera
  near it. Give a fighter the instant of the blow, coming toward the
  viewer, never two people standing apart. Give a gun game what the player
  sees: the threat lunging at the viewer, or the player's own gun in the
  foreground with its target.
- **The game's place, named by its parts.** "A closed public road along a
  town's seafront, a terrace of tall pastel-painted houses close on one
  side and a sea wall with blue railings on the other" gives the game;
  "a race track" gives any game.
- **The game's light.** Name the time of day and the sky you saw. Most of
  these games are bright: blue sky, white clouds, hard sun. Do not default
  to night, neon or sunset.
- **Camera.** Low and close makes the subject large: "seen from kerb
  level", "seen from floor level", "a very low chase camera just behind the
  rear bumper". Use the game's own camera where it has a famous one.
- **People.** Wherever a person is large enough to have a face, end with:
  "Every person is a plain low-polygon training mannequin with a smooth
  blank head, no face and no hair, in plain clothes of solid colours." Then
  say what the main figure wears, in plain colours. Bare arms and legs in a
  plain skin tone pass; a face, hair or a printed shirt does not.
- **Vehicles.** End with: "The car is an invented simple shape in plain
  solid COLOUR with no stripes, numbers or decals, not resembling any real
  car." Better still, describe the invented shape part by part (a
  wedge-nosed three-box saloon with a deep front air dam and a tall rear
  wing; a twin-boom helicopter with a ducted fan and stub wings; a blunt
  wedge of a watercraft): told only "a rally car" or "a helicopter", the
  model draws a real one. This goes for every vehicle in the picture, the
  rival and the enemy too, and for boats and aircraft as for cars.
- **A camera high above.** The grid floor needs the scene to end at a
  lower edge, so for a game seen from above write "from high above and
  behind, looking steeply down", not "from directly above".
- **Blank surfaces.** Where the place has signs, say "blank billboards",
  "blank advertising boards", "flags without emblems", "tiny faceless
  spectators".

An entry, whole:

    "manxtt": {
     "title": "Manx TT Superbike", "kind": "racing", "lines": ["Manx TT", "Superbike"], "accent": "#7fd45a",
     "default": {
      "idea": "A superbike leaned through a seafront corner past terraced houses",
      "subject": "A racing superbike and rider leaned hard over in a fast corner on a closed public road along a town's seafront, seen from low on the inside of the bend at a front three-quarter angle, the rider's knee almost on the road, a terrace of tall pastel-painted houses close on one side and a sea wall with blue railings on the other, blank advertising boards along the kerb, bright sun, blue sky with white clouds. The rider wears plain leathers and a plain helmet with a dark visor. The bike is an invented simple shape in plain solid green with no stripes, numbers or decals, not resembling any real bike.",
      "edge": "the road's stone wall crumbles into loose stones"
     }
    }

## Three inks look

Fixed style text (five slots):

> Portrait 2:3 poster, 1024x1536. Style: a rich hand-pulled screenprint
> poster on dark paper. The paper is {paper} and shows wherever nothing is
> printed; only two inks are printed on it: {a} and {b}; where the two inks
> overprint they make a third, darker tone. Light and volume come from
> halftone dots and hatched line shading in those inks, never from smooth
> gradients; visible ink texture and a slight misregistration at the edges
> of shapes. Three depths: the one bold main shape described above, which
> must still read in a glance and as a thumbnail 50 pixels wide; behind it a
> second, quieter read in halftone and thin line: {behind}; and a few small
> crisp details in the foreground. Rewarding to look at closely, but not
> cluttered: the main shape stays dominant and the palette stays strictly
> limited. The {where} fifth of the poster is plain bare paper with nothing
> printed on it, kept clear for a title to be added later. (then the same
> two closing sentences as the default look)

The entry, under the game's `"ink"`:

| Slot | What to write |
|---|---|
| `idea` | the picture in one line |
| `subject` | one or two sentences: one bold shape, named as a shape and given its ink ("as one thick band of yellow track", "one great curling wave as a single turquoise shape"), its direction across the poster, and the words "the largest shape in the picture"; then the small figure or vehicle that gives it scale, as a silhouette in the other ink. A vehicle is invented here too: say its shape in a few words and "not resembling any real ..."; a plain silhouette is safer than a detailed drawing |
| `paper` | a very dark colour from the game's own palette: `deep navy blue`, `very dark pine green`, `near-black brown`. The title is cream, so the paper must be dark (checked: 4.5:1) |
| `a`, `b` | two inks: usually one strong colour from the game (it need not be the `accent`) for the main shape, and `pale cream` for the figure and the fine drawing. Never three |
| `behind` | the second read: four or five things from the game's place, each with how it is drawn ("the grandstand as rows of halftone dots", "a pit lane in thin line"). This is what stops the poster looking sparse. Keep crowds far off and as dots: a crowd drawn close grows marks that read as writing |
| `where` | `top` or `bottom`: the fifth left bare for the title. Choose the end the main shape does not need; a shape that rises from the bottom edge wants `top` |

The ink poster is not the default poster redrawn. It is a sign for the
game: an object or a shape of the place (a rev counter's needle past the
red, a goal net bulging round the ball, tread tracks over dunes, a
windscreen with one bullet star), where the default poster is a moment
seen by a camera. The two posters of one game should not show the same
thing.

An entry:

    "ink": {
     "idea": "Two tread tracks over the dunes to a tank",
     "subject": "Two parallel tank tread tracks as one bold winding band of sand-yellow chevron marks, wide at the bottom edge and narrowing over three dune crests to a small tank in cream silhouette on the top crest, its gun raised.",
     "paper": "very dark brown", "a": "sand yellow", "b": "pale cream",
     "behind": "the dunes' shadow sides in hatched lines, wind ripples in halftone, a low sun, and distant derricks in thin line",
     "where": "top"
    }

## Titles

Titles are real text set by the launcher, in Saira (SIL Open Font
License 1.1; `assets/posters/fonts/OFL.txt`). The variable font is cut into five fixed
fonts in `assets/posters/fonts/`, one per kind of game and one for the ink look, since
the launcher's text renderer cannot pick a width from a variable font:

| Cut | File | Is | Used for |
|---|---|---|---|
| Saira Racing | `Saira-Racing.ttf` | Expanded ExtraBold (width 125, weight 800) | racing, default look |
| Saira Fighting | `Saira-Fighting.ttf` | Condensed Black (75, 900) | fighting |
| Saira Shooting | `Saira-Shooting.ttf` | SemiCondensed SemiBold (87.5, 600), tracked out 0.04 em | shooting |
| Saira Sports | `Saira-Sports.ttf` | Bold (100, 700) | sports |
| Saira Ink | `Saira-Ink.ttf` | ExtraCondensed ExtraBold (62.5, 800) | every ink title |

Per game, in `posters.json`: `title`, `kind` (`racing`, `fighting`,
`shooting`, `sports`: the nearest for anything else), `lines` (the title
broken into one or two lines of even length; never three), and `accent`, a
bright colour from the game's own picture for the small bar above the
title (3:1 against black at least). An optional `ink_title` replaces the
cream on a paper where cream reads badly.

Rules, as `titles.json` gives them to the launcher (`make poster-titles` writes
it; do not edit it by hand):

- Default look: sentence case, bottom left of the black band, margins 6%
  of the poster's width, colour `#f4f6fa`, the accent bar (14% wide, 1.4%
  high) above. The widest line fills 86% of the width at most; the block is
  at most 27% of the width high; line height 0.94.
- Ink look: capitals, upright, in the bare fifth (`where`), left, margins
  7%, cream `#f3e1b5`, the widest line 80% of the width at most, the block
  20% high at most, line height 0.9. `titles.json` also records each
  poster's measured paper colour.
- A title reads on a tile 110 pixels wide or more. Below that, two-line
  titles are about 8 pixels high: a wall of smaller tiles shows the name on
  its own line under the tile, and the poster without a title.

`titles.json`:

    {"cuts": {"racing": {"file": "Saira-Racing.ttf", "family": "Saira Racing", "tracking": "-0.01em"}, ...},
     "default": {"colour": "#f4f6fa", "case": "sentence", "fit": 0.86, "max_height": 0.27, "line_height": 0.94},
     "ink": {"case": "upper", "fit": 0.8, "max_height": 0.2, "line_height": 0.9},
     "games": {"manxtt": {"title": "Manx TT Superbike", "kind": "racing", "lines": ["Manx TT", "Superbike"], "accent": "#7fd45a",
                          "ink": {"where": "top", "lines": ["Manx TT", "Superbike"], "colour": "#f3e1b5", "paper": "#0e1a12"}}}}

## Looking at the picture enlarged

Open the PNG at full size and go over all of it, corners included. A
picture is kept only if every answer is no:

1. Any lettering: letters, digits, pseudo-writing on signs, boards,
   banners, clothes, number plates, tyres, scoreboards, dials?
2. Any logo, badge, brand shape, sponsor patch, racing number or livery
   (stripes that make a team's colours)?
3. Does a vehicle look like one that can be named? Look at the nose, the
   lamps, the grille and the roof line.
4. Does a figure look like a character of the game, or a real person: the
   face, hair, costume, colours, weapon? Has a mannequin grown a face, hair
   or a printed shirt?
5. Does an invented robot or creature share a head shape, colours or
   weapon with one of the game's? Put it beside your frame.
6. Does the picture repeat a frame of the game, or another poster's idea?
7. Is the title's space taken? In the default look the scene's edge may
   trail a little way into the bottom quarter (the first third of it); the
   lowest sixth of the poster, where the title sits, must be black and
   grid only. In the ink look the bare end must be at least 17% of the
   height.
8. Is the subject large and doing something, and is this the game's place
   and light as you saw them?
9. Ink look only: are there more than two inks and their overprint? Is
   the main shape the largest thing? Is the second read there?

On point 6: the game's camera and place are wanted; what must not come
back is a frame's own arrangement, with the same things in the same
places. Across kinds too, compare by subject (two games on tropical water
need different things happening).

Then look at it 80 pixels wide (`magick SRC.png -resize 80x OUT.png`):
can you still tell what it is?

## What went wrong, and the cure

| What happened | Cure |
|---|---|
| A real car: asked for "a rally car" or "a touring car", the model drew a known one | describe an invented shape part by part, give one plain colour, add "not resembling any real car model"; check the nose and lamps enlarged |
| A robot in the game's own colours with a horned head and a hand-held beam gun | change all three: other colours, a plain domed head with no horns or crests, another kind of weapon; write "does not resemble any robot from an existing game, show, film or toy" |
| Mannequins with hair, faces, logos on shirts | the mannequin sentence, word for word, plus the clothes in plain colours |
| Two fighters standing apart, a car on an empty road, an empty courtyard: true to the game, and dull | one subject in the instant of the action, coming toward the viewer; rivals, smoke, sparks, spray; a low close camera |
| The calmest picture in the set was the best-known game | judge each new poster beside the others on the sheet, not alone |
| Night, neon and sunset everywhere | look at the game: write the sky you saw |
| Two posters with one idea (two "sole of a foot coming at you") | the one-line table, read before writing; change the move, not only the place |
| A poster written from memory showed the wrong place or time of day | frames first; when the title screen is all you get, wait longer |
| Every poster ending in the same torn edge | the `edge` slot, taken from each scene |
| Marks like writing in a halftone crowd, on panels or on dials | take the crowd out or push it far off as dots; say "plain" panels; a dial has tick marks only |
| A realistic vehicle in the ink look, or in the background of either | every vehicle gets its invented shape; in ink, "a flat silhouette with little inner detail" |
| Ink poster sparse | the `behind` slot with four or five named things, each with how it is drawn |
| Ink poster with no room for the title, or the title over the art | say which fifth is bare (`where`) and move it to the other end if the shape needs that one; the title block is capped at 20% of the width |
| Ink subject tiny in a field of paper | "the largest shape in the picture", its direction from edge to edge, and a second object large enough to read |
| A bezel with a widescreen opening | the size in pixels and "its width is 1.33 times its height, it is not a widescreen" |
| A bright bezel that fights the game's picture | "low in contrast and mostly dark … no large light areas"; lamps drawn switched off |
| `codex exec` never returns | close standard input |

## Ideas used

One line per picture. A new game's idea must differ from every line of its
look, and plainly from those of its own kind. (`make poster-record` rewrites this
table from `posters.json`.)

<!-- ideas:begin -->
| Set | Title | Kind | Default look | Three inks |
|---|---|---|---|---|
| `daytona` | Daytona USA | racing | Three stock cars nose to tail at the wall, sparks and tyre smoke, low chase camera | The banking as one red wedge |
| `indy500` | Indianapolis 500 | racing | Slipstreaming at full speed under the start gantry, an open-wheeler filling the road | The banked corner as one sweeping band, two cars side by side |
| `srallyc` | Sega Rally Championship | racing | One rally car sideways and close, the dust as the big shape | A road ribbon up a hill and a dust cloud |
| `stcc` | Sega Touring Car Championship | racing | A saloon on two wheels over a chicane's kerb, harbour circuit, evening | Kerb stripes as one diagonal band, a saloon bouncing off it |
| `sgt24h` | Super GT 24h | racing | An endurance prototype at dusk on a mountain circuit, lamps at you, brake discs glowing | Two headlight beams cutting the night on a mountain circuit |
| `overrev` | Over Rev | racing | A coupe drifting on an expressway in bright daylight, seen from above the bend | A rev counter's needle past the red |
| `manxtt` | Manx TT Superbike | racing | A superbike leaned through a seafront corner past terraced houses | Bike and rider as one leaning diagonal |
| `motoraid` | Motor Raid | racing | A future bike rider thrusting a lance at you on a track under a red sky | A light trail S down an elevated track, the bike at its tip |
| `waverunr` | Wave Runner | racing | A watercraft in mid-air off a wave by a chevron barrier, a rival in its spray, green headlands | A floating barrier of arrow chevrons as one curving band round a bay |
| `scud` | Scud Race | racing | Two GT cars burst side by side out of a brick tunnel under a great arched stone arena | The arena's tiers of arches as one great curved wall, a GT car small at its foot |
| `srally2` | Sega Rally 2 | racing | A rally car landing nose-down off a crest between stone village houses, gravel bursting | A wooden spectators' fence as one bold diagonal of posts, gravel bursting over it |
| `daytona2` | Daytona USA 2 | racing | A stock car tumbling through the air in a red-sky canyon, the pack streaming beneath | A glass roof's steel lattice as one great arched web over the track, cars small beneath |
| `lemans24` | Le Mans 24 | racing | Two open prototypes braking side by side into a country bend in afternoon sun, an airship overhead | A clock dial with one sweeping hand, a prototype racing round its rim |
| `harley` | Harley-Davidson & L.A. Riders | racing | A cruiser leaned through a sunny city avenue, rear tyre smoking, trees along the kerb | Wide cruiser handlebars and a round headlamp head-on, a boulevard of palms behind |
| `eca` | Emergency Call Ambulance | racing | An ambulance van leaping a downtown hill crest, beacons flashing, traffic swerving | A roof beacon's fan of rays sweeping a night street |
| `dirtdvls` | Dirt Devils | racing | An open-framed buggy crashing through a canyon creek, two wings of muddy water thrown up | One huge knobbly tyre flinging clods, a small buggy on the mesa road behind |
| `magtruck` | Magical Truck Adventure | racing | Two riders pumping a handcar flat out, a steam engine bursting from the tunnel behind them | The handcar's lever as one great seesaw across the moon, a rider at each end |
| `vf2` | Virtua Fighter 2 | fighting | A flying side kick straight at you, the opponent knocked off the stone ring | The ring as a diamond, two fighters and one long shadow |
| `fvipers` | Fighting Vipers | fighting | Thrown through the cage wall on a roof at night | A body-shaped hole torn in the mesh |
| `lastbrnx` | Last Bronx | fighting | A staff swung at you on a rainy city crossing, barriers and blank billboards | A staff as one diagonal bar with its swing |
| `doa` | Dead or Alive | fighting | Thrown off a red stage by a temple gate as its edge explodes beneath | A square ring with one corner blown out |
| `schamp` | Sonic Championship | fighting | A cartoon brawl cloud in a carpet ring among gold pyramids | The brawl cloud, a boot and a fist |
| `dynamcop` | Dynamite Cop | fighting | A deck chair swung at you by a liner's pool, grey sea daylight | A liner's hull and a porthole with a fist through it |
| `von` | Cyber Troopers Virtual-On | fighting | A stocky robot skating across a platform on water, shoulder missiles away | A braced robot and a fan of six missile trails across the poster |
| `vf3a` | Virtua Fighter 3 | fighting | A low spinning sweep on a white beach, a fan of sand flung at you, the opponent toppling into the surf | A spiral of scuffed footprints in wet sand, the surf curling round it |
| `fvipers2` | Fighting Vipers 2 | fighting | Armour plates bursting off under an uppercut, flying at you, a rooftop cage at blood-red dusk | A row of spiked rooftop railings against one huge red sun, a fighter leaping over |
| `spikeout` | SpikeOut | fighting | A brawler swinging a man by the ankles through a street gang under a steel bridge | A fire escape's zigzag down a wall, a brawl on every landing |
| `von2` | Cyber Troopers Virtual-On Oratorio Tangram | fighting | A tall one-eyed machine whirling a wrecking ball on a cable over its head in a teal arena | A machine leaping up out of a great hexagonal launch hatch |
| `hotd` | The House of the Dead | shooting | A gaunt figure lunging at you in the mansion's courtyard | A door ajar and the shadow of a hand in its light |
| `vcop` | Virtua Cop | shooting | A gunman pops from behind a crate, the lock-on ring closing | The lock-on ring round a man in a doorway |
| `vcop2` | Virtua Cop 2 | shooting | Chasing a van down an avenue, a gunman at its back doors | A windscreen with one bullet star, the van ahead through it |
| `gunblade` | Gunblade NY | shooting | From the helicopter, the gun raking a city street in daylight | A street canyon and one searchlight beam |
| `bel` | Behind Enemy Lines | shooting | Through the gun's sight, a helicopter swooping over a jungle hill camp | Palm fronds parted on a hill camp and a helicopter |
| `desert` | Desert Tank | shooting | A tank nose-up over a dune crest, gun firing | Two tread tracks over the dunes to a tank |
| `rchase2` | Rail Chase 2 | shooting | A mine cart leaping a gap in the rails inside a stone ruin, blasts either side | The track's plunge as one swooping line |
| `skytargt` | Sky Target | shooting | A jet rolling through a missile's corkscrew trail over a blue sea | A contrail loop with the jet at its tip |
| `zerogun` | Zero Gunner | shooting | Seen from above, a gunship banking down an avenue between towers, rockets away | A rotor disc from above as one great ring over the street grid |
| `pltkids` | Pilot Kids | shooting | A toy biplane banking round a table leg in a sunny playroom | A toy plane through an arch of building blocks |
| `lostwsga` | The Lost World | shooting | An invented armoured beast charging through a shallow stream at you on a grassy plain, spray flying, the player's gun in the foreground | A hangar's great corrugated door buckled outward by something inside, torn half off its rail |
| `oceanhun` | The Ocean Hunter | shooting | A giant invented sea creature lunging out of a sunken ship's hull at you, a harpoon gun in the foreground | An anchor chain plunging into the deep, a huge eye glinting below |
| `swtrilgy` | Star Wars Trilogy | shooting | Two invented fighters in a twisting dogfight low through a frozen canyon, ice spray thrown up by bolts | A vast planet's rim as one great orange arc, a flight of dart fighters crossing above it |
| `lamachin` | L.A. Machineguns | shooting | A flying gun platform banking at you over a palm boulevard at night, its gunner firing, a robot blown apart | Spent cartridge cases pouring down over a night city |
| `topskatr` | Top Skater | sports | A skater in mid-air off a giant ramp, board grabbed, evening city | A skateboard from underneath, filling the sky |
| `skisuprg` | Sega Ski Super G | sports | A ski racer in a tuck bursting past a gate at you | A mountain face with one S of ski track |
| `segawski` | Sega Water Ski | sports | A water skier cutting hard off a tropical beach, a wall of spray, a dolphin, seen from the boat | A fan of spray and the tow rope |
| `vstriker` | Virtua Striker | sports | An overhead kick, the ball coming at you, a full stadium | A goal net bulging round the ball |
| `dynabb97` | Dynamite Baseball '97 | sports | A batter's full swing, the ball leaving the bat at you, night game | The ball huge over the floodlights |
| `vs2` | Virtua Striker 2 | sports | A goalkeeper flying full stretch for the top corner, seen from behind the net | A corner flag bent in the wind, the ball curling from it in a dotted arc |
| `bass` | Sega Bass Fishing | sports | A big bass leaping clear of the lake shaking a lure, a log cabin and jetty behind | A rod bent into one great arc, the line plunging into rings on the water |
| `skichamp` | Ski Champ | sports | A skier airborne off a ridge, poles out, craggy peaks behind, seen from below | A chairlift cable across the sky with one chair, peaks behind |
<!-- ideas:end -->

## Where everything is

| Path | What |
|---|---|
| `assets/posters/POSTERS.md`, `PROMPTS.md` | this recipe; every prompt, written by `make poster-record` |
| `assets/posters/posters.json`, `bezels.json` | the slots each prompt is built from |
| `assets/posters/titles.json` | what the launcher reads to set titles (`make poster-titles`) |
| `assets/posters/*.webp` | the default look's posters, 600x900, built into the player |
| `assets/posters/fonts/` | the five Saira cuts and `OFL.txt` |
| `assets/posters/tools/` | the scripts behind the `make` targets (`make help` lists them) |
| `assets/looks/three-inks/` | the Three inks posters and frames ([docs/launcher-looks.md](../../docs/launcher-looks.md)); not used by the player yet |

Tries, kept PNGs, frames and the sheets go in `out/posters/` (or `POSTER_WORK`),
which is not committed.

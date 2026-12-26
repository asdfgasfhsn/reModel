# Launcher looks

A look changes the launcher's colours, art and a few drawing styles. It never
changes layout, timings, buttons or wording. There are two: `default` and
`three-inks`, both built into the player.

This is the specification the launcher was built to. Not yet in the player:
looks read from a folder on disk, `corner` other than 0, edge widths other
than the built-in ones, and a look's own bezels (section 8). Where the player's UI kit and a default value here
differ, the kit is right and this table is corrected.

## 1. Where a look lives

```
looks/NAME/
  look.txt              name, colours, variants (section 2 to 4)
  posters/GAME.webp     2:3, art only, no lettering in the picture
  posters/titles.txt    optional: per game, where the title sits and its colour (section 6)
  bezels/GAME.webp      optional, with the usual sidecar GAME.txt
  bezels/kind-KIND.webp optional, with sidecar; KIND as the bezel code has it today
  bezels/plain.webp     optional, with sidecar: the look's bezel for anything else
```

`default` is built in (its files are the player's own assets). Other looks
are folders beside it. A user's own look would go in the data folder under
`looks/`; that is not planned yet.

The setting: Settings, System, "Launcher look" (`launcher_look` in the settings file).
Changing it takes effect at once, no restart.

## 2. look.txt

Plain `key = value` lines, like the bezel sidecars. Unknown keys are ignored
with one warning line; a missing key takes the default look's value.

```
name = Three inks
horizon = floor-dots        # grid | floor-dots
focus = keyline-block       # glow | keyline-block
plate = flat-block          # glow | flat-block
edge-light = dots           # soft | dots
sky = paper                 # poster-blur | paper
corner = 0                  # corner radius of panels and thumbnails, px at 720 high (default 6 to 12 by part)
[colours]                   # section 3
[cabinet]                   # section 4
```

## 3. Colour table

Every part takes its colours from this table by name; no part has a colour of
its own. Opacity is part of the value where given.

| Name | Used for | default | three-inks |
|---|---|---|---|
| `ground` | window background behind everything | `#04060B` | `#0e1630` |
| `panel` | header band, hint bar, side panels | `#080c16` at 97% | `#0b1228` at 97% |
| `panel-edge` | line where a panel meets the scene | white at 10% | `#f3e6c8`, 2 px |
| `text` | titles, values | `#FFFFFF` | `#f3e6c8` |
| `text-2` | body text, hint labels | `#D3DAE8` | `#f3e6c8` |
| `text-dim` | facts, counters, unlit plate text | `#9AA6BD` | `#b9b094` |
| `text-off` | unavailable items | `#6E7687` | `#7d7a6c` |
| `plate-lit` | fill or tint of the lit plate | `#22E5FF` | `#f3e6c8` |
| `mark` | progress line, version arrows, small marks | `#22E5FF` | `#e5261f` |
| `rail` | header rail | `#FF2A3D` at 55% | `#f3e6c8` |
| `rail-lit` | the rail's lit piece under the lit plate | `#FF2A3D` | `#e5261f` |
| `block` | the offset block of `keyline-block` and `flat-block` | not used | `#e5261f` |
| `on-plate` | text on a lit plate | `#FFFFFF` | `#0e1630` |
| `plate-edge` | unlit plate outline | white at 16% | `#f3e6c8` at 55% |
| `floor` | horizon floor fill | none (lines only) | `#16204a` |
| `floor-2` | floor bands | none | `#1d2a5e` |
| `floor-line` | grid or lane lines | `#22E5FF` (tinted 40% by the picture) | `#2a3a78` |
| `horizon-line` | the line where floor meets sky | `#22E5FF` at 60% | `#f3e6c8`, 2.5 px |
| `dots` | sky dots of `floor-dots` | not used | `#e5261f` |
| `screen-edge` | outline of the chosen screen | white at 23% | `#f3e6c8`, 2 px |

The player's table is in `crates/play/src/look.rs`, which also has the names
for what only the menus use: `accent` and `accent-light` (values, rings, a
selected segment), `primary` and `primary-hover` (the main button), `ink` (dark
text on a bright fill), `raised`, `head-top`, `box`, `deep`, `well`, `card` and `blank`.
The controller's button colours and the status colours (red, yellow, green) are
the same in every look.

Three inks rule: red `#e5261f` is for shapes only, never
for text (3.9:1 on the paper). Cream on paper is 14.4:1, dim text 8.3:1.

Controller button colours (A green, B red, X blue, Y yellow) are not part of a
look.

## 4. Cabinet drawings

The files are `assets/cabinets/GAME.cab.json`; the format and how they are
made are in `tools/cabinets/CABINETS.md`. A look gives five colours:

| Name | default | three-inks |
|---|---|---|
| `cab-top` (tone 0) | `#2b3447` | `#2a3a78` |
| `cab-front` (tone 1) | `#1b2231` | `#16204a` |
| `cab-side` (tone 2) | `#111620` | `#0e1630` |
| `cab-glass` (tone 3) | `#07090e` | `#0a1024` |
| `cab-line` | `#dfe5f0` | `#f3e6c8` |

A game without a drawing shows none in every look: the space is left out.

## 5. Drawing variants (a fixed set; a look picks by name)

| Part | Variant | What it draws |
|---|---|---|
| horizon | `grid` | today's backdrop shader: glowing grid, ridge line, sky gradient |
| horizon | `floor-dots` | flat `floor`; alternate bands in `floor-2` at the grid's cross-line positions, so they move at the same speed; lane lines in `floor-line` where the grid's are; hills as one flat `floor` shape; nine rows of `dots` above the horizon, radius 4.6 px falling to 0, 13 px apart, every other row offset by half, drifting sideways with the walk along the row; hard `horizon-line`. No gradients, no glow |
| focus | `glow` | 1 px `screen-edge`, soft shadow below |
| focus | `keyline-block` | 2 px `screen-edge`, and `block` as a solid shape offset 9 px right and down behind the screen. Neighbours: 1.5 px outline at 70%, no block |
| plate | `glow` | today's lit plate (tinted fill, glow) |
| plate | `flat-block` | unlit: outline only; lit: filled `plate-lit`, text `on-plate`, `block` offset 5 px behind |
| edge-light | `soft` | the picture's edge colours fading out left, right and below, added to the scene (falls off as in `bezel_light`) |
| edge-light | `dots` | the same colours and reach, but as a dot screen (8 px pitch, 1.7 px radius; floor spill 10 px and 2 px), drawn normally, not added |
| sky | `poster-blur` | the chosen poster, blurred and dimmed, behind the horizon |
| sky | `paper` | one flat colour: the chosen game's `paper` from titles.txt, else `ground`; cross-fades over the scene time (420 ms) |

Same in every look: positions, sizes, the motion table, the live picture
(never tinted), the wait line's place, reduced motion, rest when idle.
Three inks also drops the floor reflection of posters and the
dark cushion behind the seat text; both follow from `horizon = floor-dots`
(a flat floor needs neither).

## 6. Posters and titles

- A poster picture has no lettering. The title is drawn by the launcher as
  text over it, so that it is sharp at every size and can be translated.
- Not on the chosen poster while it stands in the screen: the name is in the
  seat below. Neighbours and the Wall carry it.
- `posters/titles.txt`, one line per game:
  `GAME = where:top|bottom colour:#rrggbb paper:#rrggbb lines:"First|Second"`.
  Missing game: title at the bottom in `text`, split by the launcher at the
  space nearest the middle when wider than the poster.
- Size: the widest line fills 86% of the poster's width, capped so the block is
  no taller than 27% of the width.
- default look: title in the black band at the foot (bottom 24%), a bar in the
  game's accent colour above it, set by kind of game (racing wide and heavy,
  fighting narrow and black, shooting spaced and lighter).
- three-inks: one setting for all, in one of the poster's own inks on its bare
  paper, top or bottom as given.
- Face: Saira, as fixed cuts made from the variable file (decided: no variable
  font in the player). Five cuts: wide heavy (width 118, weight 800) for racing
  titles; narrow black (70, 900) for fighting; spaced semi-bold (80, 600) for
  shooting; condensed heavy (62, 800) for ink poster titles; and (88, 700) for
  the seat title and the plates. All under the SIL Open Font License 1.1.
- Capitals (decided): upright capitals on Three inks poster titles only.
  Everything else, in both looks, is in sentence case.

## 7. Fallbacks, in order

| Wanted | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| poster for GAME | look's `posters/GAME` | default look's poster | the game's kind poster, if any | title on `panel` |
| bezel for GAME | look's `bezels/GAME` | look's `bezels/kind-KIND` | look's `bezels/plain` | default look's choice for the game (today's rules) |
| a colour | look.txt | default look's value | | |
| a variant | look.txt | default look's | | |
| title place | look's titles.txt | bottom, `text` | | |

A look with only `look.txt` is valid: default art in other colours. A broken
picture counts as missing, with one warning line in the log, never an error
screen. The user's own covers and bezels stay above any look.

## 8. Bezels in a look

Three inks draws its own in code (`crates/play/src/ink_bezel.rs`): side art in
the look's inks for each kind of cabinet, mirrored and anchored to the picture's
edge, with no live lighting. A player's own pick or file still wins.

Same picture size and sidecar as the default bezels (see `docs/bezels.md`).
Bezel lighting strength stays the user's setting in every look.

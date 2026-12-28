# Launcher looks

A look changes how the launcher and the menus are drawn: inks, faces, part
shapes, the ground behind the pages, how things move, and the bezels round a
game. It never changes where things are, what they say, or the buttons. There
are two, both built into the player: `default` and `three-inks` (a printed
page: paper, navy, red and yellow).

The setting is "Launcher look" (`launcher_look` in the settings file) and takes
effect at once. The figures and warnings drawn over a game keep
the default colours in every look. Looks are not read from a folder on disk:
another one is added in the code, as below.

## 1. What makes a look

| Part | Where |
|---|---|
| Inks and drawing styles | `assets/looks/NAME/look.txt`, read by `crates/play/src/look.rs` |
| Posters | `assets/looks/NAME/posters/` with `titles.txt` (`assets/posters/POSTERS.md`) |
| Faces | `crates/play/src/theme.rs` (`install_fonts`, `title`) |
| Part shapes | `crates/play/src/kit/` |
| Ground | `crates/play/src/backdrop.wgsl`, `backdrop.rs` |
| Motion | `kit/motion.rs`, and where each movement is drawn |
| Bezels | `crates/play/src/ink_bezel.rs` |

To add one: a `look.txt` and its posters, a variant in `look::Look`, and then
only as many of the other parts as differ. A look with other inks and nothing
else is valid.

## 2. Inks: look.txt

`key = value` lines; an unknown key is warned about, a missing one takes the
default look's value. The names are `Palette`'s fields in `look.rs`, and each
is documented there.

- `[colours]` is the page.
- `[band]` is what the header and hint bar are drawn in (navy in Three inks).
- `[lit]` is a focused row's inks (paper on navy).
- `[cabinet]` is the five colours of the cabinet drawings
  (`tools/cabinets/CABINETS.md`).

Nothing names a colour of its own: a part asks `look::pal()`. Drawing on a
band or a lit row holds `look::band()` or `look::lit(focused)` while it draws.

Every text colour must read at 4.5:1 on every ground it is set on;
`three_inks_text_reads_on_every_ground` holds the pairs, and a new look adds
its own. In Three inks red and yellow are for shapes: the text reds and
yellows are darker.

## 3. Drawing styles

```
horizon = floor-dots     # grid | floor-dots     the ground
focus = keyline-block    # glow | keyline-block  the focus
plate = flat-block       # glow | flat-block     the header's places
edge-light = dots        # soft | dots           light from the picture
sky = paper              # poster-blur | paper
corner = 0               # corner radius
```

`look::printed()` is true where the focus is the keyline and block: kit parts
ask it for their printed shape. A third look with its own shapes should add a
style to `Variants` rather than test the look's name.

## 4. Faces

Body, values and hints are Inter in every look. Three inks sets headings,
tabs and titles in Saira Ink, the cut its poster titles use: 1.2 times the
default size below 30 points, 0.9 above, so that large titles keep their
distance from the header. Sentence case.

## 5. Part shapes (Three inks)

| Part | Shape |
|---|---|
| Header, hint bar | navy bands; a double rule under the header |
| Focused row | reversed (paper on navy), a red tab, a red block 6 px off |
| Focused picture or card | navy keyline, red block, crop marks |
| Other rows | a hairline under each |
| Chosen tab | a navy box, paper letters |
| Chosen preview | a paper mount with a second hairline, red block |
| Empty slot | dashed navy keyline |
| Side panel | paper with a heavy edge |
| Facts on a game's page | a ruled box |
| Progress | a control strip of nine patches |

Print casts no light and dims nothing: no glow, no blur, no faded neighbours.

In code: a shadow or glow takes its colour through `look::soft`, which is
nothing in print. The device drawings (wheel, pad, sticks, gun) are one set
of pictures, inked from their brightness when a printed look loads them
(`figure::load`). The performance figures over a game keep the default
colours in every look.

`KIT_LOOK=three-inks make kit-gallery` draws every part of the kit in the
look; go through it before calling a look done.

## 6. Ground

`printed()` in `backdrop.wgsl` draws "dot land": one 45 degree dot screen
carries a floor that rolls towards the viewer, two ridges and a flat sun, with
the horizon made of the screen's own first two rows of dots, full size, one in
each of two inks. The screen is fixed to the paper: each dot takes its
size from the tone at its own cell's centre, so a moving tone swells and
shrinks dots where they stand and nothing crawls (tested). Under 5 real pixels
of pitch it is a flat mix. The cell and the dot are two functions of their own
(`screen_cell`, `screen_dot`), which know nothing of the scene and can screen
any rectangle. It reads the horizon's `phase` (which wraps at 2), `drift`,
`offset` and `level`, so Horizon Moving, Still and Off and reduced motion work
as they do for the lit floor, and at rest the picture is drawn once and copied.

Three inks and no fourth: the kind of game says which ink does which job
(`horizon::roles`).

| Kind | Ground | Land and ridge | Far ridge, rule | Sun |
|---|---|---|---|---|
| Racing | navy | red | paper | yellow |
| Fighting | red | navy | paper | yellow |
| Shooting | navy | yellow | paper | red |
| Sports | yellow | navy | paper | red |

On a red ground the block behind a focus is yellow.

**Cream is only behind what is read.** Showcase has the full scene, and its
words stand on slips of paper (the right one only where there is something to
say there). Library, Together, Settings, the game page and
the pause menu stand on navy with the same scene barely printed (land at 24%
of the kind's ink, sun at 20%), and set their words straight on it in paper
(`[ground]` in `look.txt`; tested to 4.5 to 1 against the brightest pixel the
moving scene can put behind them). Rows of settings, the version box, cards,
questions and toasts are slips of cream (`look::sheet`). A full page over a
game stands on a window-sized picture of the quiet scene (`look::page_ground`),
drawn when what it is drawn from changes and not otherwise. The report's steps
and the controller set-up stay on cream: they are all reading.

## 7. Motion (Three inks)

| Event | Movement | Reduced motion |
|---|---|---|
| Focus moves | the block slides out over 120 ms, 60 ms late | in place |
| Game changes | the row slides; the land slides a step, the sun shifts 16 px and settles in 180 ms, the inks fade to the new kind's; the dots stay | swaps |
| Left alone | the land rolls, and comes to rest 7 seconds after the last press | still |
| Place changes | hard cut; the double rule draws across in 160 ms | cut |
| Sheet, slip, page | slides, opaque from the first frame | appears |
| Preview arrives | put down whole | same |
| Loading | strip patches fill | same |

Parts do not fade and do not ease for longer than 180 ms; the ground moves as
the lit floor does.

## 8. Bezels

Three inks draws its frames in code (`ink_bezel.rs`): side art in the look's
inks for each kind of game, mirrored and anchored to the picture's edge, with
no live lighting. The art is 16:10 round a 4:3 window, and a side panel carries
it past 21:9. A player's own pick or file still wins; a look without frames
keeps the default ones. The frame format is in `docs/bezels-reference.md`.

## 9. Posters and titles

A poster picture has no lettering. The launcher draws the title as text over
it, sharp at every size, from `posters/titles.txt`:
`GAME = where:top|bottom colour:#rrggbb paper:#rrggbb lines:"First|Second"`.
A game with no poster in the look shows the default one.

# Controller art

The pictures on the player's Controls page (`crates/play/src/figure.rs`): a
gamepad (two layouts), a light gun, a wheel with pedals, twin sticks and an
arcade stick. Original images with no text, logos or brand marks, and not
modelled on any real product.

- `pad-1.webp`: a gamepad with offset sticks (an Xbox-style layout), shown
  for any pad that isn't PlayStation-like.
- `pad-2.webp`: a gamepad with its sticks side by side (a PlayStation-style
  layout), shown when gilrs's name or vendor for the connected pad looks
  like Sony's.
- `art-G.webp`: a light gun, side view, for light-gun games.
- `art-W.webp`: a wheel and pedals, for driving games.
- `art-T.webp`: twin sticks, each with a trigger and a thumb button, for
  twin-stick games.
- `art-S.webp`: an arcade stick with eight buttons and two menu buttons, for
  games played on a stick and buttons.
- `art-K.webp`: a keyboard and a mouse, the Players page's picture for them.

**Provenance.** Made with Codex CLI image generation (`codex exec`,
1536x1024 landscape, 2026-11-16; `art-T` and `art-S` 2026-12-23), then
resized to 1024 wide and saved as WebP (quality 90) with ImageMagick: about
21 to 32 kB each. They are drawn on pure black; the player treats a pixel's
brightness as its opacity, so the black is see-through and the pictures sit
on the page's cards. Where each button, stick, trigger and pedal is was
measured on the art at 1536x1024 and is kept in `figure.rs` as fractions of
the picture. To see the measurements over the art:
`FIGURE_OUT=DIR cargo test -p remodel-play parts_over_the_art -- --ignored`.

## Prompts

`pad-1`:

> Generate an image: A generic modern twin-stick gamepad: two analog sticks in an offset layout (left stick upper left, right stick lower right), a plain plus-shaped d-pad lower left, four plain round face buttons in a diamond upper right, two small plain oval menu buttons in the centre, and the two shoulder bumpers and two triggers visible along the top edge. Flat orthographic front view, perfectly symmetrical left to right, the whole controller centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite buttons, a thin cyan neon edge highlight around the body outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere, not on the buttons either. A generic original design, not resembling any specific real controller. Save it as pad-1.png in the current directory. Reply with the file path only.

`pad-2`:

> Generate an image: A generic modern twin-stick gamepad: two analog sticks side by side in the lower centre (symmetric layout), a plain plus-shaped d-pad upper left, four plain round face buttons in a diamond upper right, two small plain oval menu buttons in the centre, a plain flat touch-pad-free centre, and the two shoulder bumpers and two triggers visible along the top edge. Flat orthographic front view, perfectly symmetrical left to right, the whole controller centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite buttons, a thin cyan neon edge highlight around the body outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere, not on the buttons either. A generic original design, not resembling any specific real controller. Save it as pad-2.png in the current directory. Reply with the file path only.

`art-G`:

> Generate an image: A generic arcade-style light gun controller seen exactly from the side (profile view), pointing right: a chunky pistol-grip body with a plain trigger, a plain round thumb button on top behind the barrel, and a plain button on the side of the grip, no cable. Not a real firearm: toy-like rounded controller shapes. Centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite buttons, a thin cyan neon edge highlight around the outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere. A generic original design, not resembling any specific real product. Save it as art-G.png in the current directory. Reply with the file path only.

`art-W`:

> Generate an image: A generic racing wheel controller seen from the front, slightly from above: a round steering wheel with two plain paddle shifters behind it and four plain round buttons on its spokes, on a compact base, with a small two-pedal set (accelerator and brake) placed below it. Centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite buttons, a thin cyan neon edge highlight around the outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere. A generic original design, not resembling any specific real product. Save it as art-W.png in the current directory. Reply with the file path only.

`art-T`:

> Generate an image: A generic arcade-style twin-stick controller seen from the front, slightly from above: two identical tall upright joystick handles side by side, mirrored left and right, wide apart, on one plain wide compact base. Each handle is a chunky upright grip with one plain finger trigger clearly visible near its upper part, on the side facing outwards, and one plain round thumb button on its top. Nothing else on the base: no other buttons, no screen, no cable. Perfectly symmetrical left to right. Centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite sticks and buttons, a thin cyan neon edge highlight around the outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere. A generic original design, not resembling any specific real product. Save it as art-T.png in the current directory. Reply with the file path only.

`art-S`:

> Generate an image: A generic arcade fighting stick controller seen straight from above in flat orthographic view: a wide rectangular case with rounded corners, one joystick with a plain round ball top on the left, eight plain round face buttons on the right in two slightly curved rows of four, all clearly separated, and two small plain oval menu buttons near the top right edge. No other buttons, no screen, no cable, no artwork on the case. Centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite body, slightly lighter graphite sticks and buttons, a thin cyan neon edge highlight around the outline, subtle electric-blue accent. All buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere. A generic original design, not resembling any specific real product. Save it as art-S.png in the current directory. Reply with the file path only.

`art-K` (2026-12-30):

> Generate an image: A generic compact computer keyboard and a computer mouse side by side, seen straight from above in flat orthographic view: a compact rectangular keyboard with rounded corners and plain blank keys in neat rows with one long space bar on the left, taking about two thirds of the width, and a plain symmetrical two-button mouse with one small scroll wheel on the right, no cables. Centred with generous margin on a pure flat black background (#000000), 1536x1024 landscape. Crisp flat vector illustration with soft shading: dark graphite bodies, slightly lighter graphite keys and buttons, a thin cyan neon edge highlight around both outlines, subtle electric-blue accent. All keys and buttons plain and blank. Absolutely no text, letters, numbers, symbols, icons, logos or brand marks anywhere. A generic original design, not resembling any specific real product. Save it as art-K.png in the current directory. Reply with the file path only.

## Three inks (`three-inks/`)

The six controller objects and the keyboard with its mouse as printed
illustrations, for the Three inks look: cream paper, navy ink line, halftone
and hatching, red only on the gun's stripe and the wheel's hub. Made the same
day as each other with `codex exec` image generation, 1536x1024 on a real
transparent background, then resized to 1024 wide WebP (quality 80, alpha
quality 80). The player takes their transparency as it is (not brightness), so
the navy lines stay solid.

The six controller pictures were then brought to one set by script, moving no part: the outline
drawn again 9 px wide in navy (at 1536x1024) from a smoothed silhouette, every
tone mapped between the navy (`#101a3a`) and the look's cream (`#eadfc2`), the
red trim two of them had along the edge made navy, the gun's specks removed,
and the first pad's pale line inside its outline covered.

Each keeps the canvas, outline and part places of the picture above it, so
`figure.rs`'s crop and measured parts serve both: check a new one with
`FIGURE_OUT=DIR cargo test -p remodel-play parts_over_the_art -- --ignored`
(the `-ink` files).

Each of the six was given two images with `-i`: the picture above (as PNG, at
1536x1024) and a Three inks poster
(`assets/looks/three-inks/posters/daytona.webp`), for the printing technique
only. The prompt, followed by the object's line:

```
Redraw the object in the FIRST attached image as a printed two-ink illustration from a 1990s game magazine, in the printing style of the SECOND attached image (use the second image only for its printing technique: halftone dot screen, hatching, flat inks, paper grain; never its subject).
Geometry is the most important requirement: same canvas (landscape 3:2, 1536x1024), same straight front view, same outline, same size and position on the canvas, and every part (each button, stick, d-pad, pedal, lever, trigger) at exactly the same place and size as in the first image. Do not add, remove, move or restyle the shape of any part. It is used as a control diagram with labels pointing at fixed coordinates.
Colours: the body is flat cream paper (#eadfc2), lines and shadows are navy ink (#101a3a), shading is navy halftone dots and hatching, raised buttons and caps are a lighter cream with a bold navy outline so each stands out clearly. At most one small accent of red (#e2301c), only as a thin trim where the first image has its coloured glow lines; no red on buttons. No cyan, no blue glow, no gradients, no glossy 3D rendering.
Background: a real transparent background (alpha channel), nothing outside the object, no drop shadow, no frame.
Generic design: absolutely no text, letters, numbers, symbols, icons, logos or brand marks, and not resembling any specific real product.
```

| File | The object's line |
|---|---|
| `pad-1`, `pad-2` | The object is a game controller. |
| `art-G` | The object is a toy-like arcade light gun. |
| `art-W` | The object is an arcade steering wheel with pedals. |
| `art-T` | The object is a pair of arcade control sticks. |
| `art-S` | The object is an arcade joystick panel with eight buttons. |

Each line ended "Save it as NAME.png in the current directory. Reply with the
file path only."

`art-K` was made on 2026-12-31 the same way, from the `art-K` above and the
same poster, by the same prompt, with the object's line "The object is a
computer keyboard and a computer mouse side by side; every key stays plain and
blank." Every tone was then mapped between the navy and the cream by script;
the outline was not redrawn.

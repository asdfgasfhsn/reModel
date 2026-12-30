# Side panels

Original art that goes on from a game's own border in a wide view, drawn in the
game's 2D layer at its pixel size (`crates/model2/src/panels.rs`; docs/play.md,
"Side panels"). A file is `<set>.png`: the left panel, then the right one, each
384 rows high, their inner edges in the middle. Nothing in it is from the game.

## `bel.png`

Made with the Codex CLI's image generation (one 1536x1024 picture), then scaled to
210x384 a side, its greys made neutral, the strip beside the game levelled to a plain
slate, a bracket drawn on each inner edge, and the colours cut to 5 bits with an
ordered dither. The prompt:

```text
Generate one image, 1536x1024. It holds two tall machine panels for a 1997 arcade game's cockpit border, one at the far left (x 0 to 560) and one at the far right (x 976 to 1536), both the full height of the picture and cut off by its edges, with completely flat pure magenta #FF00FF filling the whole area between them (straight vertical edges at x 560 and x 976, no glow).
STYLE: mid 1990s pre-rendered sprite art, as a low resolution arcade game's border tiles: hard chunky pixels, limited grey palette, visible ordered dithering, stepped shading bands, hard small shadows. Dense and busy, like the surface of a military vehicle's electronics rack. Not smooth, not glossy, not modern, no soft gradients, no large empty areas.
MATERIAL: slate grey metal plates (about #4A4A52) broken into irregular overlapping panels in three or four close greys with a slightly green tint (#5F6B6B, #7B8484), scuffed and scratched, seams with dark gaps; over them thick bright silver pipes and bevelled rails (nearly white #E4F4FF highlights, mid grey undersides) that bend round corners at 45 degrees; slotted round screws in recesses everywhere.
LEFT PANEL, top to bottom: a box of ribbed cooling fins with cable plugs; a recessed dark radar tube (round, unlit, dark green glass, thin graticule lines) in a chunky silver ring with screws; bundles of ribbed black hoses and coloured wires (muted red, yellow, olive) running down behind rails; a block of toggle switches and small unlit round lamps; a lower hatch with a latch, vents and a hazard striped yellow and black strip.
RIGHT PANEL, different from the left but of the same weight: a hinged ammunition hatch with a hazard striped strip; two stacked round analogue gauges with plain ticks and needles in silver rings; a grille; a row of breakers; a column of small unlit rectangular lamps in red, amber and green tinted dark glass; hoses; a lower junction box with thick connectors.
BOTH PANELS: the 60 pixel wide strip along the inner edge (next to the magenta) is calmer: flat slate #4A4A52 with a few seams and small screws, and between y 435 and y 560 a lighter silver grey bracket plate (#868E8E) that crosses that strip and runs outwards. The most interesting objects sit within 250 pixels of the inner edge; the outer half continues with plates, pipes and hoses.
No text, letters, numbers, symbols, arrows, logos, insignia, flags or people.
Save it as art.png in the current directory. Do only one generation. Reply with the file path only.
```

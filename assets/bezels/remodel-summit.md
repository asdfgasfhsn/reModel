# reModel and Summit: prompts and edits

How the art of the built-in frames `remodel` and `summit` was made ([README](README.md), "Built-in frames"):
Codex CLI image generation, 1672 x 941, 2026-12-29, one generation each.

## reModel, unlit

```text
Wide 16:9 image, 1672x941: the front of an original arcade cabinet around its monitor, seen perfectly straight on, flat, no perspective, filling the whole image edge to edge. The screen opening is a 4:3 rectangle with slightly rounded corners, exactly 63 percent of the image width and 84 percent of the image height, horizontally centred, its top edge 4 percent below the image top; it is plain flat pure black and completely empty. The surround is slim so the screen dominates. Photorealistic product photograph, even soft studio light. A sleek 1990s sit-down cabinet in satin deep midnight-blue moulded plastic with a thin gloss black inner screen surround. Each side panel has a tall slim vertical smoked acrylic light tube near the screen, a slanted speaker grille of fine horizontal slots, and one crisp diagonal flash of electric blue and signal red painted across the lower corner. Centred under the screen, half the width of the opening, a low backlit glass panel, unlit, showing a faceted wireframe mountain range over a receding grid in cyan lines on black, held by four small screws. The narrow strips directly above and below the screen are plain and even along most of their length, so they can be made longer. All lamps are switched off, dark but visible. No joystick, no buttons, no control panel, no people. Absolutely no text, letters, numbers, logos, brand marks or signage anywhere. Original design, not based on any existing cabinet, game or product. Crisp and detailed.
```

## reModel, lit (the unlit picture as reference)

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). Match the artwork pixel for pixel with EXACTLY unchanged geometry, framing, crop, colours and room lighting. Switch ON only the lamps: both tall vertical smoked acrylic tubes beside the screen now glow bright cyan along their whole length, whiter in the middle, with a soft cyan spill on the blue plastic right beside them; and the small glass panel under the screen is backlit, its wireframe mountains and grid glowing bright cyan on deep blue. Absolutely NO other changes, no new lamps, no text. The black screen stays plain flat pure black. Same dimensions, wide 16:9. Save the result as lit.png in the current directory. Do only one generation. Reply with the file path only.
```

## Summit, unlit

```text
Wide 16:9 image, 1672x941: the front of an original arcade cabinet around its monitor, seen perfectly straight on, flat, no perspective, filling the whole image edge to edge. The screen opening is a 4:3 rectangle with slightly rounded corners, exactly 63 percent of the image width and 84 percent of the image height, horizontally centred, its top edge 4 percent below the image top; it is plain flat pure black and completely empty. The surround is slim so the screen dominates. Photorealistic product photograph, even soft studio light. A heavy 1990s upright cabinet in charcoal powder-coated steel with brushed aluminium edge trim and a black rubber gasket round the screen. The side art is screen-printed vinyl: faceted low-polygon mountains rising from the bottom corners in shades of blue with thin cyan edge lines, slightly worn at the edges, and three slanted red speed stripes running off the lower outside corners. A round speaker with a perforated steel cover sits high in each side panel, with a small oblong lamp lens under it. In the lower strip, left and right of centre, a small steel coin slot plate with an amber lamp lens. The narrow strips directly above and below the screen are plain and even along most of their length, so they can be made longer. All lamps are switched off, dark but visible. No joystick, no buttons, no control panel, no people. Absolutely no text, letters, numbers, logos, brand marks or signage anywhere. Original design, not based on any existing cabinet, game or product. Crisp and detailed.
```

## Summit, lit (the unlit picture as reference)

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). Match the artwork pixel for pixel with EXACTLY unchanged geometry, framing, crop, colours and room lighting. Switch ON only the lamps: both oblong amber lamp lenses under the speakers, and both amber lenses on the steel coin plates, now glow warm amber from a bulb behind them, hotter at the centre, with a soft amber spill on the steel right beside them; and the thin cyan edge lines of the printed mountains on both sides glow softly cyan as if lit from behind. Absolutely NO other changes, no new lamps, no text. The black screen stays plain flat pure black. Same dimensions, wide 16:9. Save the result as lit.png in the current directory. Do only one generation. Reply with the file path only.
```

## Edits

Both pictures were resized to 2560 x 1440. The black opening was made see-through (Summit's as a clean 4:3
rounded rectangle over its ragged edge). The lit parts are boxes of the lit picture, see-through where it equals
the unlit one. reModel's panel was made 0.7 times its size, with plain plastic where it was, so the cabinet can
widen. The light masks were drawn from the unlit art's colours: the painted flashes white, Summit's
mountains, speakers, coin plates and edge trim grey, the rest black.

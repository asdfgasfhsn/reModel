# Sunburst and Zap: prompts and edits

How the art of the built-in frames `sunburst` and `zap` was made ([README](README.md), "Built-in frames"):
Codex CLI image generation, 1672 x 941, 2026-12-29, one generation each.

## Sunburst, first picture

```text
Wide 16:9 image, 1672x941: the front of an original arcade cabinet around its monitor, seen perfectly straight on, flat, no perspective, filling the whole image edge to edge. The screen opening is a 4:3 rectangle with slightly rounded corners, exactly 63 percent of the image width and 84 percent of the image height, horizontally centred, its top edge 4 percent below the image top; it is plain flat pure black and completely empty. The surround is slim so the screen dominates. Photorealistic product photograph, even soft studio light. A real 1990s arcade cabinet in warm cream textured moulded plastic with a navy blue plastic screen surround and rounded shoulders. The artwork is large die-cut vinyl stickers applied to the cabinet, printed in only four flat inks (cream, navy, signal red, golden yellow) with bold navy outlines and visible halftone dots, like 1990s video game magazine art; each sticker has a thin cream die-cut border, a faint raised edge and soft contact shadow, a few tiny bubbles, and slightly scuffed or lifting corners, so it clearly sits on the real surface. On each side panel: a big red and yellow sunburst sticker fanning up from the lower corner, partly running behind a real round speaker with a navy perforated metal cover and four screws. A small real round red lamp lens sits high in each side panel. In the strip under the screen, a real recessed red plastic light bar with a row of small round yellow bulbs, half the width of the opening, centred. The narrow strips directly above and below the screen are plain and even along most of their length, so they can be made longer. All lamps are switched off, dark but visible. No joystick, no buttons, no control panel, no people. Absolutely no text, letters, numbers, logos, brand marks or signage anywhere. Original design, not based on any existing cabinet, game or product. Crisp and detailed.
```

## Sunburst, with a bigger screen (the first picture as reference)

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). It is a photorealistic cream arcade cabinet front with sunburst stickers. Keep the style, materials, colours, stickers, speakers, red lamps and light bar. ONLY change the layout so the screen is bigger: the black screen opening becomes exactly 63 percent of the image width and 84 percent of the image height, a 4:3 rectangle with slightly rounded corners, horizontally centred, its top edge 4 percent below the image top, plain flat pure black and empty; its navy surround becomes a thinner band around it; the side panels with their stickers, speakers and lamps become narrower to fit, complete and not cut off; the red light bar with its row of small round yellow bulbs sits centred in the thin cream strip under the screen, 40 percent of the image width, and the cream strip left and right of it is completely plain. All lamps stay OFF. Save the result as big.png in the current directory. No text, letters, numbers or logos. Same dimensions, wide 16:9. Do only one generation. Reply with the file path only.
```

## Sunburst, lit (the bigger one as reference)

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). Match the artwork pixel for pixel with EXACTLY unchanged geometry, framing, crop, colours and room lighting. Switch ON only the lamps: both round red lamps high on the side panels glow bright red, hotter orange-red at the centre, with a soft red spill on the cream plastic right beside them; and every small round yellow bulb in the red light bar under the screen glows bright warm yellow, near white at its centre, with the red plastic round it glowing. Absolutely NO other changes, no new lamps; the stickers are not lit. The black screen stays plain flat pure black. Save the result as lit.png in the current directory. No text, letters, numbers or logos. Same dimensions, wide 16:9. Do only one generation. Reply with the file path only.
```

## Zap, unlit

```text
Wide 16:9 image, 1672x941: the front of an original arcade cabinet around its monitor, seen perfectly straight on, flat, no perspective, filling the whole image edge to edge. The screen opening is a 4:3 rectangle with slightly rounded corners, exactly 63 percent of the image width and 84 percent of the image height, horizontally centred, its top edge 4 percent below the image top; it is plain flat pure black and completely empty. The surround is slim so the screen dominates. Photorealistic product photograph, even soft studio light. A real 1990s upright arcade cabinet in satin navy blue painted wood with cream plastic edge moulding and a black rubber gasket round the screen. The artwork is large die-cut vinyl stickers applied to the cabinet, printed in only four flat inks (cream, navy, signal red, golden yellow) with bold navy outlines and visible halftone dots, like 1990s video game magazine art; each sticker has a thin cream die-cut border, a faint raised edge and soft contact shadow, a few tiny bubbles, and slightly scuffed or lifting corners, so it clearly sits on the real surface. On each side panel: a jagged red and yellow action burst sticker near the middle, a cream lightning bolt sticker overlapping it, and a few small separate stickers of rings and triangles placed by hand at slightly different angles. A real slotted cream speaker grille sits at the top of each side panel. In the lower corners, a real worn steel coin slot plate with a round red lamp lens. The narrow strips directly above and below the screen are plain and even along most of their length, so they can be made longer. All lamps are switched off, dark but visible. No joystick, no buttons, no control panel, no people. Absolutely no text, letters, numbers, logos, brand marks or signage anywhere. Original design, not based on any existing cabinet, game or product. Crisp and detailed.
```

## Zap, lit (the unlit picture as reference)

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). Match the artwork pixel for pixel with EXACTLY unchanged geometry, framing, crop, colours and room lighting. Switch ON only the lamps: the two round red lamp lenses on the steel coin slot plates now glow bright warm red from a bulb behind them, hotter orange-red at the centre, with a soft red spill on the worn steel right beside them; and a warm yellow light shines out softly from behind the slots of both cream speaker grilles at the top. Absolutely NO other changes, no new lamps; the stickers are not lit. The black screen stays plain flat pure black. Save the result as lit.png in the current directory. No text, letters, numbers or logos. Same dimensions, wide 16:9. Do only one generation. Reply with the file path only.
```

## Edits

Both pictures were resized to 2560 x 1440. The black opening was made see-through (Zap's as a clean 4:3 rounded
rectangle), and the wall behind Sunburst's corners was painted black. The lit parts are boxes of the lit picture,
see-through where it equals the unlit one; each bulb's is round. The light masks were drawn from the unlit art's
colours: stickers, Sunburst's speakers and Zap's coin plates grey, the rest black.

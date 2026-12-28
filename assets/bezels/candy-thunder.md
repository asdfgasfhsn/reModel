# Candy and Thunder: prompts and edits

How the art of the two built-in frames for any game was made
([README](README.md), "Built-in frames"). It was generated
with ChatGPT's image generation; the record below is the one that came with it.
What was done to it here afterwards is at the end.

These are the prompts submitted to ChatGPT Image Generation, with the cabinet names and material choices expanded as sent. All seven calls used `transparent_background: false`. The cabinet edits each used one reference image. The two original reference prompts are included at the end. The black screen became transparent during export.

## Candy and Thunder v2

### Candy — unlit

Reference: `source/candy.png` from v1. Output: 1672 × 941.

```text
Edit this exact candy cabinet image. Preserve the same photorealistic artwork, speaker design, colours, framing and proportions. Output a high resolution 2560x1440 or larger 16:9 image. Precise layout changes required: SHRINK the framed lower decorative insert INCLUDING its screws to only HALF the width of the black gameplay opening, positioned exactly in the centre under the screen. Leave wide absolutely empty plain matching cabinet plastic to its left and right with no bolts or features. Above the screen must be an entirely blank uninterrupted strip of plain ivory material with no lamps, graphics or screws. Make the two horizontal oval lamp lenses above the speakers very dark smoked charcoal glass clearly switched OFF. Keep exactly the two lamps. The small decorative panel below the screen should have much darker dim PRINTED artwork as if unpowered with no backlighting. Keep the scene evenly studio lit. No writing, no numbers, no branding. Black game screen. Do not crop. 
```

### Candy — lit

Reference: the raw unlit output immediately above, before resizing or cutting the window. Output: 1672 × 941.

```text
Switch ON the cabinet lamps only. Match this artwork pixel for pixel with EXACTLY unchanged geometry, crop and room lighting. Both small black oval diffuser lenses ABOVE speakers now illuminated with luminous soft warm-white milky light, both oval speakers remain black. Switch on the fluorescent backlight of the small graphic insert at bottom centre so it glows luminous ivory and turquoise with plum graphics, preserve screw heads. Absolutely NO other changes. Black screen, no text, no new lamps, no illuminated header. Same dimensions.
```

### Thunder — unlit

Reference: `source/thunder.png` from v1. Output: 1672 × 940.

```text
Edit this exact thunder cabinet image. Preserve the same photorealistic artwork, speaker design, colours, framing and proportions. Output a high resolution 2560x1440 or larger 16:9 image. Precise layout changes required: SHRINK the framed lower decorative insert INCLUDING its screws to only HALF the width of the black gameplay opening, positioned exactly in the centre under the screen. Leave wide absolutely empty plain matching cabinet plastic to its left and right with no bolts or features. Above the screen must be an entirely blank uninterrupted strip of plain black material with no lamps, graphics or screws. Remove the red lamp above the screen entirely. Make lightning artwork dark cobalt ink, not glowing, switched off. The small decorative panel below the screen should have much darker dim PRINTED artwork as if unpowered with no backlighting. Keep the scene evenly studio lit. No writing, no numbers, no branding. Black game screen. Do not crop. 
```

### Thunder — lit

Reference: the raw unlit output immediately above, before resizing or cutting the window. Output: 1672 × 940.

```text
Switch ON the cabinet lamps only. Match this artwork pixel for pixel with EXACTLY unchanged geometry, crop and room lighting. Both cobalt blue zigzag lightning BOLTS on side art now light up brightly electric blue with luminous ice white core and soft cyan halo, keep exactly same shape. Switch on the small lower marquee with brilliantly lit orange sunset and glowing blue lightning, backlit translucent printed artwork. Absolutely NO other changes. Black screen, no text, no new lamps, no illuminated header. Same dimensions.
```

### Cabinet export notes

ImageMagick Lanczos-resized both states to exactly 2560 × 1440. The exporter cleared the 1360 × 1020 rectangle at (600, 87) to transparent black in `off.png` and split that base into four pieces. It isolated the three brightened regions per cabinet from the lit render and composited those overlays onto the unlit base to make `lit.png`. This kept non-lighting details fixed.

Each box below is (x, y, width, height) from the top left. Inside each box, alpha was the largest RGB channel increase minus 9, divided by 48, clamped to 0–1 and capped by a 10 px edge fade. The overlays use straight alpha.

| Cabinet | Left | Right | Lower insert |
|---|---|---|---|
| Candy | 113, 36, 318, 124 | 2129, 36, 318, 124 | 912, 1192, 736, 216 |
| Thunder | 77, 274, 437, 821 | 2046, 274, 437, 821 | 889, 1147, 782, 278 |

## Grille wings v1

One text-only generation produced `source/mesh.png` (1254 × 1254). Both wings came from that texture.

```text
Create a square seamless repeatable photographic material texture for the extension wings of a 1990s arcade machine. Exactly straight-on macro of a flat sheet of near-black charcoal powder-coated perforated speaker grille metal. Tiny very regular round black holes (about 85 holes across) aligned in perfectly even staggered rows edge to edge on softly textured satin black metal. Very dark understated, faint catch light on the lip of each hole. Flat uniform diffuse studio light, equal brightness everywhere, no falloff, no vignette, NO border, objects, speakers, letters or logos, just perforated black metal. Neutral black. Photorealistic.
```

### Wing export notes

The v1 build took the top-left 960 × 941 crop. For each source column x from 0 to 959, it multiplied RGB by `0.65 × (1 − 0.7 × exp(−x / 24)) × (1 − 0.6 × x / 960)` and rounded each channel. It kept the right wing in source orientation and mirrored the left horizontally. Both PNGs are opaque.

## Original v1 cabinet references

### Candy — source/candy.png

Text-only generation.

```text
Create a photorealistic original universal Japanese candy arcade cabinet MONITOR BEZEL, a beautifully preserved 1995 sit-down coin-op machine. 1672x941 wide 16:9 edge to edge artwork for an emulator overlay. This is a perfectly square-on orthographic close-up of the physical monitor fascia itself. No room, no outer silhouette, no scene behind it, no external borders, no perspective. Everything outside the gameplay cutout is physical cabinet shell filling the image to all four edges.
CRITICAL GEOMETRY: a HUGE perfectly rectangular 4:3 gameplay aperture, near the top centre. Its left edge is 23% across and right edge 77%, top edge 5% down, bottom edge 77% down. Exact target x384 y47 width905 height679. NO reflections, images, scanlines or artwork inside this black rectangle. Thin stepped graphite rubber monitor gasket, square interior corners. Thin straight horizontal top strip in warm ivory plastic. 
The cabinet's visual signature: beautifully sculpted warm pearl-ivory injection-moulded ABS, generous rounded bevels, fine pebbled surface, a little honest hand wear with precise inset panel gaps. Strong, joyful mid-90s Japanese industrial design. Substantial ivory wings at left and right. In upper part of each wing one big recessed vertical rounded capsule speaker grille in dark charcoal perforated metal, extremely detailed circular hole pattern, slim sea-glass mint trim ring. A single narrow frosted opal diffuser tucked above each speaker, completely switched off, for game-reactive light later. Beneath the speakers gorgeous bold authentic 90s abstract screenprinted graphics wrap up from the lower outer corners of both side panels: saturated turquoise swooping broad bands, a slim plum-purple arc, a small punch of coral pink, a scattering of halftone dots tapering off. Crisp flat inks printed directly on the sculpted shell. Confident intentional graphic design with lots of calm ivory negative space. No letters or symbols. Beautiful understated colour separation.
BOTTOM 23%: a horizontal moulded ivory cabinet chin, with a long recessed horizontal tinted smoked acrylic instruction card holder centred beneath the screen, authentic clear edge clips and two small JIS screw heads, containing ONLY abstract nonfigurative retro turquoise and purple geometric printed shapes on a subtle silver halftone paper ground with no typography. Long plain ivory stretches between holder and wings for horizontal extension. Thin charcoal vent seam at the bottom. Do NOT show joysticks, buttons, control deck or coin slots. Keep everything flat to camera and convincing like a pristine product photograph of actual vintage hardware. Neutral soft studio light, realistic ambient occlusion, subtle satin highlights and slight aging. All lamps OFF. No glow. No logos, NO WORDS, no numbers, no brands, no lettering, no characters, no game art, no indicators or gauges. Original design, no copying an existing machine. Charming, premium, instantly recognisable as an arcade machine.
```

### Thunder — source/thunder.png

Text-only generation.

```text
Single photorealistic front-on American coin-op arcade cabinet bezel artwork, full bleed 1672x941 wide 16:9. This is the monitor surround of a premium early-to-mid 1990s American upright arcade machine in a pizza parlour, photographed straight on, orthographic elevation. Frame filled edge to edge by the actual cabinet, no room, no background outside it. Bold American rock-and-roll arcade graphic design. Absolutely NO text, no letters, no numbers, no brands, no logos, no people, no characters.
GEOMETRY: A huge perfect solid black rectangular game window with 4:3 proportions dominates the image, from x 23% to 77% of width, from y 5% to 77% down the image, i.e. x384 y47 width905 height679. Crisp square inside corners. The entire window is featureless pure flat black with no reflection or illustration. Thin stepped satin-black vacuum formed monitor shroud. Top edge very slim black horizontal header with a single horizontal dark smoked acrylic light strip. Nothing enters gameplay area.
Cabinet materials: heavy black pebbled vinyl laminate on wood, continuous glossy cherry-red rounded plastic T-moulding on extreme left and right cut edges running straight down the sides, minor scuffs and fine nicks showing age. Substantial black side wings. Each wing has a single round recessed black speaker with actual fine perforated black steel grille, dark metal rim and four black Phillips head screws, near the upper outer corners. Below speakers a stunning pair of mirrored vintage silkscreen side-art compositions: jagged tapered airbrushed electric blue lightning bolts slicing down through a fan of hot vermilion and tangerine speed streaks, popping out of a black ground with deep indigo halftone shadows, authentic bold hand-inked early 90s American arcade illustration. Strong graphic shapes and long areas of textured black, not busy. Illustrations feel printed ON the cabinet, NOT actual glowing effects, no light emission. 
BOTTOM section below game: a wide handsome horizontal replaceable translucent marquee panel in black powder coated metal rails with visible screws, underneath the screen, running across the central 54 percent of the width. A spectacular original airbrushed graphic of a glowing-in-print orange sun sinking behind black angular mountain silhouettes with purple halftone shadows and a few long scarlet rays on dark indigo, a cobalt lightning fork at each end harmonising with the side art. NO writing whatsoever. Marquee designed for fluorescent backlighting but currently SWITCHED OFF, print is richly coloured and visible by reflected studio light. Long stretches of plain textured black laminate either side for ultrawide expansion. Small authentic round metal carriage bolts. No controls, no joystick, no coin door, no modern RGB lighting, no neon strips, no HUD. Soft grazing studio lights show gloss on the curved red T moulding, the tactile leather grain texture of laminate, subtle wear. Convincingly real, not a vector mockup. All lamps OFF. Classic imposing US arcade hardware, dramatically distinct from white Japanese candy cabinets.
```

## Edits made here

- **Thunder's opening.** The painted opening is a little wider than 4:3, so the inner edge of the
  surround was stretched towards the picture (columns 545-576 to 545-600 on the left, 1986-2017 to
  1960-2017 on the right, rows 62-1135). The window itself is unchanged.
- **Candy's lit lamps.** Made warmer, so they stand out from the cream shell: green times 0.92 and
  blue times 0.70 in the two lamp overlays.
- **The grille.** One picture for both sides: the right wing, its inner 936 of 960 columns, which
  the player flips for the left.
- All saved as WebP at quality 84. The boxes above are the ones in `frames/candy.txt` and
  `frames/thunder.txt`; the bindings there are the source.

## The lower band: Codex

What stands either side of the panel under the screen was added here with the Codex CLI's image
generation (`codex exec`, 1672x941), one edit of the frame above and then one lit version of the
result for each cabinet.

### Candy, unlit

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). It is a photorealistic front-on cream 1990s Japanese candy arcade cabinet monitor surround. Keep the framing, geometry, speakers, lamps, side graphics, black screen and the small smoked panel in the bottom centre exactly as they are, same size and place. ONLY add details to the plain cream plastic band along the bottom, left and right of the centre panel, so it feels lived in and charming:
- Bottom LEFT, between 6% and 23% of the image width: a clear acrylic instruction card holder screwed to the shell with two small screws, holding a slightly yellowed paper card printed only with simple abstract diagrams (coloured circles, arrows, a joystick outline), no writing. It is unlit.
- Bottom RIGHT, between 77% and 94% of the width: a small round recessed metal ashtray dish moulded into the shell, seen front-on, clean and empty with worn brushed metal, and beside it a small headphone socket with a chrome ring.
- Three or four small faded, scuffed vintage stickers near those items at slight angles, one with a peeling corner: a smiling star, a cherry pair, a lightning cloud, a little rocket. Original simple 90s designs.
Leave the cream plastic from 25% to 33% and from 67% to 75% of the width in the bottom band completely plain. Everything added must sit fully between 82% and 97% of the image height. Same soft neutral studio light, same cream colour. No writing, letters, numbers, logos or brands anywhere. No joystick or buttons. Do not crop. Wide 16:9.
Save the result as unlit.png in the current directory. Do only one generation. Reply with the file path only.
```

### Candy, lit

```text
Edit the image unlit.png in the current directory (reference image). Switch ON the backlights only, matching the artwork pixel for pixel with EXACTLY unchanged geometry, crop and room lighting:
- the instruction card holder at bottom left now has a small old fluorescent tube behind it: the paper card glows warm ivory from behind, slightly brighter along its top edge, its printed circles and arrows staying clear and saturated; soft light only within the clear holder.
- the four stickers (star, cherries, cloud, rocket) glow softly pale green like phosphorescent glow-in-the-dark ink, keeping their exact outlines and position.
Absolutely NO other changes: lamps above the speakers stay dark, centre panel stays dark, screen black. No text. Same dimensions.
Save the result as lit.png in the current directory. Do only one generation. Reply with the file path only.
```

### Thunder, unlit

```text
Edit the image ref.png in the current directory (pass it as the reference image to image generation). It is a photorealistic front-on black 1990s American upright arcade cabinet monitor surround. Keep the framing, geometry, speakers, red edge moulding, side art, black screen and the small sunset panel in the bottom centre exactly as they are, same size and place. ONLY add details to the plain black textured band along the bottom, left and right of the centre panel:
- Bottom LEFT, between 7% and 23% of the image width: a compact heavy steel coin mechanism plate, wider than tall, black powder coat worn to bare metal at the edges, four carriage bolts, a vertical coin slot in a chrome bezel, and a square translucent red plastic coin reject button, switched OFF and dark, with a tiny plain coin symbol and no writing. Small coin return flap beneath.
- Bottom RIGHT, between 77% and 93% of the width: the matching second coin plate, mirrored, plus a small round chrome cam lock.
- Around the slots: honest scuffs, fine scratches and rubbed paint from years of coins, and one scuffed original round sticker of a simple flaming eight-pointed star on one plate.
Leave the black laminate from 25% to 33% and from 67% to 75% of the width in the bottom band completely plain. Everything added must sit fully between 81% and 98% of the image height. Same soft studio light. No writing, letters, numbers, logos or brands anywhere. No joystick or controls. Do not crop. Wide 16:9.
Save the result as unlit.png in the current directory. Do only one generation. Reply with the file path only.
```

### Thunder, lit

```text
Edit the image unlit.png in the current directory (reference image). Switch ON only the two square red coin reject buttons, matching the artwork pixel for pixel with EXACTLY unchanged geometry, crop and room lighting: both translucent red buttons now glow bright warm red from a small bulb behind them, hotter orange-red at the centre, coin symbol glowing cream, with a soft red spill on the metal plate, the chrome slot edge and return flap right beside them.
Absolutely NO other changes: lightning and centre sunset panel stay dark, screen black. No text. Same dimensions.
Save the result as lit.png in the current directory. Do only one generation. Reply with the file path only.
```

Only the added parts were taken: each result was resized to 2560 x 1440, and boxes of it (Candy
56,1182 to 652,1412 and 1922,1182 to 2490,1412, with the cherries and the cloud at four fifths their
size just inside those, which leaves plain plastic enough to widen; Thunder 170,1160 to 676,1424 and 1890,1160 to
2392,1424) were laid over the frame with an 8 px soft edge, their brightness matched to the plastic
round them. The lit parts are cut from the lit versions, see-through where they equal the unlit one.
The bottom `extend` spans are the plain plastic left between the additions and the panel.

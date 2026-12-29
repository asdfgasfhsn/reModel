# Draft bezels

Source art for bezels that are not built yet (the plan is
[docs/bezels-motion.md](../../../docs/bezels-motion.md)). Nothing here goes
into the player: `crates/play/build.rs` reads `assets/bezels/` and
`assets/bezels/frames/` only.

Original art, made on 2026-12-29 with the Codex CLI's image generation
(`codex exec`), one generation each, as lossless WebP. The open sky and the
screen opening are flat magenta (`#ff00ff`), to be cut by that colour. The
first two had a `ref.png` beside them: a plain grey 1672x941 picture with a
magenta rectangle from (385, 47) to (1287, 724).

| File | For |
|---|---|
| `waverunr-lagoon.webp` | Wave Runner: a boat-plank frame in a lagoon, cut away under the water |
| `waverunr-dolphins.webp` | the dolphin, six poses of one leap |
| `segawski-park.webp` | Sega Water Ski: a water park |

## `waverunr-lagoon`

> Use ref.png in the current directory only for the position of the screen opening. With image generation, draw a full bezel for an arcade water-bike racing game, 1672x941, wide 16:9, perfectly straight on, photorealistic render, rich texture, bright tropical midday sun from the upper left.
>
> KEY COLOUR: the open sky at both sides (the whole upper part of the picture outside the objects) and the whole screen opening are one completely flat pure magenta #FF00FF, no gradient, no glow, no haze, no clouds, no magenta light on any object. Everything else is a solid opaque object with a crisp clean edge against the magenta. No magenta seen through small gaps anywhere. Use no pink, purple or violet in any object.
>
> SCREEN OPENING: exactly the magenta rectangle in ref.png: 23% to 77% of the width and 5% to 77% of the height, square corners, nothing overlapping it.
>
> SCENE: a beach shack arcade cabinet standing in a tropical lagoon. The screen frame is built of thick sun-bleached boat planks, flaking turquoise and cream paint, corners lashed with real rope, a few brass ship bolts, a small starfish and two barnacles stuck to it. Along the top bar hang seven small round unlit glass bulbs in brass ship-lamp cages.
>
> LEFT of the frame: a wooden lifeguard watch tower with a small thatched roof on solid timber legs, a red and white rescue ring hung on it, one round unlit amber lamp on its roof. RIGHT of the frame: two solid coconut palms leaning outwards, three upright surfboards with bold plain stripes (yellow, red, turquoise) leaning together at their foot, one round unlit amber lamp on a short wooden post. Clear flat magenta sky between these things and the frame.
>
> WATERLINE: the sea surface runs across the whole width at 66% of the height, passing behind the frame at both sides, a crisp gently wavy surface with small foam crests against the magenta sky. Below it, down to the bottom edge, is a cutaway view under the clear turquoise water, like an aquarium: sun rays, white sand, colourful coral in orange, yellow and red, sea grass, a few small striped reef fish, a half buried old brass treasure chest at the lower left, and at the lower right a coral-encrusted old steel arcade coin door with two coin slots, each with a small rectangular unlit amber window. Leave open clear water, with nothing in it, at both sides beside the frame and in the middle under the screen: dolphins will be added there later. No dolphins in this picture.
>
> The middle parts of the frame top bar and of the band under the screen are plain and repeating, so they can be stretched sideways. All lamps switched off. No joystick, no control panel, no buttons. No people, no text, letters, numbers, logos or brands.
>
> Save it as art.png in the current directory. Do only one generation. Reply with the file path only.

## `segawski-park`

> Use ref.png in the current directory only for the position of the screen opening. With image generation, draw a full bezel for an arcade water skiing game, 1672x941, wide 16:9, perfectly straight on, photorealistic render, rich texture, bright summer afternoon sun from the upper right, a slightly worn 1990s water park.
>
> KEY COLOUR: the open sky at both sides (the whole upper part of the picture outside the objects) and the whole screen opening are one completely flat pure magenta #FF00FF, no gradient, no glow, no haze, no clouds, no magenta light on any object. Everything else is a solid opaque object with a crisp clean edge against the magenta. No magenta seen through small gaps anywhere. Use no pink, purple or violet in any object.
>
> SCREEN OPENING: exactly the magenta rectangle in ref.png: 23% to 77% of the width and 5% to 77% of the height, square corners, nothing overlapping it.
>
> SCENE: a water park built round the screen. The screen frame is thick glossy moulded fibreglass in royal blue with a yellow inner lip, stainless bolts, fine scuffs, water droplets and a few drips running down. Along the top bar are nine round unlit light bulbs in chrome cups, fairground style.
>
> LEFT of the frame: two fat twisting water slide flumes, one yellow and one red-orange, that spiral round one solid white steel column from the top of the picture down into the pool, their open ends pouring white water. RIGHT of the frame: a tall solid turquoise steel tower with a plain platform and a giant yellow and red striped tipping bucket hanging in a sturdy yoke at the top, upright, and below it a big round water wheel with coloured scoops. Clear flat magenta sky between these things and the frame.
>
> BOTTOM: from 80% of the height to the bottom edge, a swimming pool seen from the front: at its top bright blue rippling water with light patterns and splashes where the slides end, three floating rubber rings with bold stripes (red and white, yellow and blue, green and white), one cheerful blue inflatable whale at the right of the centre, and at the very bottom a pool edge of small glossy blue and white mosaic tiles in a wave pattern, with four round chrome underwater pool lights, unlit, evenly spaced, and at the lower left a small steel coin door with two coin slots set into the tiles, each with a small rectangular unlit red window.
>
> The middle parts of the frame top bar and of the band under the screen are plain and repeating, so they can be stretched sideways. All lamps switched off. No joystick, no control panel, no buttons. No people, no text, letters, numbers, logos or brands.
>
> Save it as art.png in the current directory. Do only one generation. Reply with the file path only.

## `waverunr-dolphins`

> With image generation, draw a sprite sheet, 1536x1024, photorealistic render, bright tropical sun from the upper left, on one completely flat pure magenta #FF00FF background, no shadow, no glow, no water surface, no magenta or purple light on the animals. The same bottlenose dolphin, wet, glossy grey-blue back and pale belly, friendly face, always seen from the side facing RIGHT, in six separate poses of one leap, in a grid of 3 columns and 2 rows, each fully inside its cell with wide empty margins, all at the same scale:
>
> row 1: 1 rising steeply nose up, body slightly curved; 2 climbing at 45 degrees; 3 at the top of the leap, level, body arched;
>
> row 2: 4 tipping over, nose 45 degrees down; 5 diving steeply nose down; 6 swimming level and relaxed.
>
> A few small water droplets may trail close to the tail. No text, letters, numbers or logos.
>
> Save it as art.png in the current directory. Do only one generation. Reply with the file path only.

# Game posters

The launcher's poster art, one per ROM set, built into the player
(`crates/play/src/art.rs`) and used by the browser landing page, plus
`placeholder.webp` for games without one. A clone uses its parent's poster.

**How to make one is [POSTERS.md](POSTERS.md)**: the rules (original pictures
only; no lettering, logos, game characters or real vehicles), the steps, the
`make` targets and what went wrong with each kind of prompt. Every picture's
prompt is in [PROMPTS.md](PROMPTS.md), including the ones for the Three inks
look in `assets/looks/three-inks/`.

The pictures were made with the Codex CLI's image generation and contain no
artwork from the games, their cabinets or their flyers. Titles are not part
of a picture: the launcher letters them on (`titles.json`).

`placeholder.webp`, the earlier style: an empty cyan wireframe grid floor and
mountains with a few floating flat-shaded shapes, no people or vehicles.

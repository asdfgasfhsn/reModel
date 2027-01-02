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

## Model 3 posters

Every Model 3 title has a poster in each look: those ready for release (`vf3a`,
`scud`, `srally2`, `daytona2`, `lemans24`, `harley`, `vs2`, `fvipers2`, `bass`,
`lostwsga`, `swtrilgy`, `eca`, `oceanhun` and `skichamp`) and the experimental
ones (`dirtdvls`, `lamachin`, `spikeout`, `von2` and `magtruck`, added
2027-01-02). They are made as the Model 2 games' are: entries in
`posters.json`, frames of the set taken in play with `tools/poster-frame.sh`
(which takes a Model 3 set by the same `GAME`; `swtrilgy`'s attract mode never
plays, so its frames came from a coin and a start by `ARGS="--keys ..."`), and
every prompt in `PROMPTS.md`. A version of a title uses its title's (`vf3c`
`vf3a`'s). The first seven had posters in an earlier style (one call each, a
cyan wireframe horizon) until 2026-12-31; the new ones replaced them under the
same names.

# Release videos

A release with visible changes gets a 20 to 30 second video made from reModel's own
renders and the release's CHANGELOG text. The owner uploads it to YouTube by hand
before the tag; the release notes and the site show a poster that links out. The
tooling is in `tools/release-video/` (Node with no packages, ffmpeg, ImageMagick) and
the process for an agent is in `.claude/skills/release-video/SKILL.md`. It runs on the
build machine only and is not part of any release archive or of `make check`.

## Commands

| Command | Does |
| --- | --- |
| `make release-video-doctor` | checks node, ffmpeg and ImageMagick; fetches a pinned chrome-headless-shell and three OFL fonts (Barlow Condensed, IBM Plex Mono) into `out/release-video/cache/`, hashes verified (`tools/release-video/pins.json`). Plain GETs of the pinned URLs; nothing about the project is sent |
| `make release-video-claims VERSION=x.y.z` | the claims check alone |
| `make release-video-stills VERSION=x.y.z` | page, about a dozen frames, automatic layout check, `sheet.png`, `sheet-phone.png` |
| `make release-video VERSION=x.y.z` | stills check, then every frame into ffmpeg: `reModel-x.y.z.mp4`, poster (`.webp`, `.png`), a sheet cut from the MP4, `youtube.txt`, `report.txt` |
| `make release-video-test` | unit tests of the claims check, layout check, timeline, shots file and YouTube text; a second, no network |

Options: `DATA=FILE` (default `tools/release-video/releases/VERSION.json`), `SHOTS=FILE`
(default: the data file's name with `.shots.json`), `RV_OUT=DIR` (default
`out/release-video/VERSION`), `REF=GITREF` and `UNRELEASED=1` (read the CHANGELOG section
and docs at that ref, and take `## Unreleased` as the version's section, for a video made
on a branch before the heading exists), `ART=DIR` (replaces `$ART` in asset paths),
`ALLOW_PLACEHOLDER=1`, `MAX_MB`, `CRF`. `MUSIC=1` is refused: videos are silent until the
owner has approved music.

`make release-video-test` is not in `make check`: it is fast, but it needs node, which no
other part of the gate needs.

## The data object

One JSON object per release (see `tools/release-video/examples/synthetic-0.22.0.json`,
a synthetic one built from the 0.22.0 Unreleased text). Every string a viewer reads is
`{ "text": ..., "src": [...] }`. Each `src` is `"FILE: fragment"` (the fragment must occur
word for word, white space aside, in the version's CHANGELOG section for
`CHANGELOG`, or in a docs file at the ref), `"=version"`, or `"=fixed"` (the fixed credit
line). The build fails when a fragment is missing, is shorter than 12 characters or 2 words,
or names a file other than `CHANGELOG.md`, `README.md` or `docs/**` (no `..`, no absolute
paths); on phrases about unannounced work (refused by a hashed list in
`tools/release-video/lib/claims.mjs`); on any `remodel` that is not exactly `reModel` or
`remodel` (in any case); on a comparative ("faster", "best", "first", ...), every one in the
string, that none of its own sources states; on a game name (the titles in `crates/romset`)
that neither the version's CHANGELOG section nor a cited source carries; and on a signal,
`remodel` command or flag in visible text that the section does not mention. All visible
text is checked (there is no way to exempt a string). The table is written to `claims.txt`.

**`claims.txt` still needs a human read.** A fragment proves the words exist in the
source, not that the source supports the claim: read each string against its sources
before a video goes up. Placeholder terminal lines and menu labels are not checked at all
(they are stand-ins, refused without `ALLOW_PLACEHOLDER=1`); real terminal output comes
from a captured file.

- `template`: `release` (hook in the frame art's window, chips) or `fixes` (a blue card
  with the version and the subject; footage, compare and list beats only, two or three).
- `hook`, `beats` (`footage`, `compare`, `menu`, `terminal`, `list`), `end`; `bars` per
  part (1 bar = 120 frames = 4 beats of 30 frames; 115 BPM).
- `safe.bottom`: pixels at the bottom of a footage beat that captions must stay out of
  (the frame's lamps). Required when any beat is footage; the stills check fails if a
  caption element enters it.
- `assets`: original frame art, scaled to the stage once at build time.

Layout rules the stills check enforces: no element crosses its panel, the frame window or
the frame's edge; headlines 84 px or more, text 44, chips and detail 30; the brand reads
`reModel` after CSS (a headline is upper-cased, the brand is not); three frames recaptured
in a second browser are byte-identical. Chips wrap, and hook text shrinks (never below its
minimum) to fit its panel.

## Footage

A shots file lists what to capture (`tools/release-video/lib/shots.mjs` documents it):

```json
{ "shots": [ { "name": "ts-bail", "game": "topskatr", "input": "inputs/jump2.txt",
  "from": 4520, "count": 300, "size": "1920x1080", "flags": ["--aspect", "4:3"], "ext": "png" } ] }
```

A footage stage (not built yet) runs each shot with `remodel-play --shot-frames
DIR:FROM --frames N --fast --no-sound --shot-size WxH` on `tools/headless-sway`, through
`tools/lock render` and `tools/capped`, into `out/release-video/VERSION/footage/NAME/`
as `000000.png` upward. The build refuses a shot whose folder is incomplete or whose
frames are not the stated size (they are shown 1:1). Until then a shot may carry
`"placeholder": {"kind": "art", "asset": KEY}` or `{"kind": "solid", "color": "#223355"}`;
the build draws stand-in frames, stamps the video "Placeholder footage" and requires
`ALLOW_PLACEHOLDER=1`. Menu stills and terminal text work the same way (a `file`, or a
placeholder).

Frames, stills and videos are never committed.

## Upload

`youtube.txt` holds the title and a description with the CHANGELOG link at the release's
tag. The description's link line is this template (the code carries the same label):

    Everything in this release: https://github.com/OWNER/REPO/blob/vX.Y.Z/CHANGELOG.md

There are no chapters: YouTube needs at least three, each 10 seconds or longer, and a 20 to
30 second video cannot hold them. The owner uploads the MP4; the release notes and site
then link the poster to the video page.

## Browser

Frames are captured by the pinned chrome-headless-shell over `--remote-debugging-pipe` (no
TCP port) with software GL, with the browser's own sandbox on (no `--no-sandbox`: on the build machine chrome-headless-shell runs without it; `RELEASE_VIDEO_NO_SANDBOX=1` adds it for a machine that cannot) and without `--allow-file-access-from-files` (the page loads its own folder fine). `RELEASE_VIDEO_OUT_ROOT` must stay inside `out/`. The tools
are re-hashed on use: the fonts against `pins.json`, the browser against the hash the
doctor stored after unpacking it.

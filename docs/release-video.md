# Release videos

A release with visible changes gets a 20 to 45 second video made from reModel's own
renders and the release's CHANGELOG text, with a short narration. The owner uploads it to
YouTube by hand before the tag; the release notes and the site show a poster that links
out. The tooling is in `tools/release-video/` (Node with no packages, ffmpeg, ImageMagick)
and the process for an agent is in `.claude/skills/release-video/SKILL.md`. It runs on the
build machine only and is not part of any release archive or of `make check`.

The look is annotated footage: the game's picture full-bleed, white on near-black, Archivo
and IBM Plex Mono, thin lines. A frame's own `bind =` lines are listed on a plate on the frame's floor, each
starting with a number that the lamps it drives carry too (a three-ply outline and a number disc, no leader lines); `remodel bezel check` is shown as its real output
beside a numbered key. There is no accent colour, no per-word highlight, no pill or chip,
no glowing text, no all-caps italic type and no "01 · LABEL" eyebrows.

## Commands

| Command | Does |
| --- | --- |
| `make release-video-doctor` | checks node, ffmpeg and ImageMagick; fetches a pinned chrome-headless-shell and the OFL fonts (Archivo, IBM Plex Mono) into `out/release-video/cache/`, hashes verified (`tools/release-video/pins.json`). Plain GETs of the pinned URLs; nothing about the project is sent. Says whether `TTS_URL` answers |
| `make release-video-claims VERSION=x.y.z` | the claims check alone |
| `make release-video-stills VERSION=x.y.z` | footage and narration if missing, page, about a dozen frames, automatic layout check, `sheet.png`, `sheet-phone.png` |
| `make release-video VERSION=x.y.z` | stills check, then every frame into ffmpeg, the narration muxed in: `reModel-x.y.z.mp4`, poster (`.webp`, `.png`), a sheet cut from the MP4, `reModel-x.y.z.srt`, `youtube.txt`, `report.txt` |
| `make release-video-test` | unit tests: claims check (say lines too), layout check, timeline and speech timing, TTS cache, footage shots and command lines, frame text, subtitles, audio filter, spec checks, YouTube text; no network, a second |

Options: `DATA=FILE` (default `tools/release-video/releases/VERSION.json`), `SHOTS=FILE`
(default: the data file's name with `.shots.json`), `RV_OUT=DIR` (default
`out/release-video/VERSION`), `REF=GITREF` and `UNRELEASED=1` (read the CHANGELOG section
and docs at that ref, and take `## Unreleased` as the version's section, for a video made
on a branch before the heading exists), `ART=DIR` (replaces `$ART` in asset and frame
paths), `TTS_URL` (narration, below), `SILENT=1` (skip narration even when `TTS_URL` is
set), `NO_FOOTAGE=1` (do not run the footage stage; the folders must be there),
`REMODEL_BIN` and `REMODEL_PLAY_BIN` (the release binaries the footage stage runs; the
Makefile passes its own), `ALLOW_PLACEHOLDER=1`, `MAX_MB`, `CRF`. `MUSIC=1` is refused:
a video carries narration only, until the owner has approved music; there is no game audio.

`make release-video-test` is not in `make check`: it is fast, but it needs node, which no
other part of the gate needs.

## The data object

One JSON object per release (see `tools/release-video/examples/0.22.0.json`, the 0.22.0
video). Every string a viewer reads or hears is `{ "text": ..., "src": [...] }`. Each `src`
is `"FILE: fragment"` (the fragment must occur word for word, white space aside, in the
version's CHANGELOG section for `CHANGELOG`, or in a docs file at the ref), `"=version"`, or
`"=fixed"` (the fixed credit line). The build fails when a fragment is missing, is shorter
than 12 characters or 2 words, or names a file other than `CHANGELOG.md`, `README.md` or
`docs/**` (no `..`, no absolute paths); on phrases about unannounced work (refused by a
hashed list in `tools/release-video/lib/claims.mjs`); on any `remodel` that is not exactly
`reModel` or `remodel` (in any case); on a comparative ("faster", "best", "first", ...),
every one in the string, that none of its own sources states; on a game name (the titles in
`crates/romset`) that neither the version's CHANGELOG section nor a cited source carries;
and on a signal, `remodel` command or flag in visible text that the section does not mention.
The `say` lines are checked exactly like visible text (they are also the captions). The
table is written to `claims.txt`.

**`claims.txt` still needs a human read.** A fragment proves the words exist in the
source, not that the source supports the claim: read each string against its sources
before a video goes up. The frame's `bind` lines and the output of `remodel bezel check`
are real text from the frame file and the command, not claims. Placeholder terminal lines
and menu labels are not checked at all (stand-ins, refused without `ALLOW_PLACEHOLDER=1`).

- `template`: `release` (the hook sits in the frame art's window) or `fixes` (a plain dark
  card with the version and the subject; footage, compare and list beats only, two or three).
- `hook` (`version`, `headline`, `say`; the `say` line is the lead under the title), `beats`
  (`footage`, `compare`, `menu`, `terminal`, `list`), `end` (`logo`, `title`, `rows` of
  label and value, `say`, `limits`, `credit`).
- Length: a beat's `bars` (1 bar = 120 frames = 4 beats of 30 frames; 115 BPM) is a minimum.
  With a `say` line the beat lasts at least 0.3 s + the speech + 0.5 s, rounded up to whole
  beats; a beat with neither `bars` nor `say` is 2 bars (hook 1.5, end 1). Without a speech
  server the speech is estimated from the words (2.6 a second). The video must be 20 to
  45 seconds and every cut on a beat (the first videos were held to 30; 0.22.0's, with five
  built-in frames and the screen shapes to show, is 40).
- `safe.bottom`: pixels at the bottom of a footage beat that captions must stay out of.
  Required when any beat is footage; a beat may set its own `safe: { bottom }` (the
  annotated beats use 0 because the lamp check below is exact for them). The stills check
  fails if a caption or annotation enters the band.
- `assets`: original frame art (and the logo, `assets/reModel-logo.png`), scaled to the
  stage once at build time.
- `annotate` on a footage beat: `{ frame: ASSET, plate: {x, w, bottom}, cols, rows: [{ bind: "fl1,fr1 game.speed" }] }`.
  The frame's `.txt` beside the asset's image is read. Each row names the lamps and a signal; every
  lamp must have exactly one `bind = LAMP SIGNAL ...` line and the rest of those lines must be word for
  word alike (they are shown as one `fl1,fr1 game.speed ...` row); a line that names the lamps together
  is used as written. Rows follow the `.txt`'s order, outer lamp first, and rows with the same lamps share a
  number (1, 2, 3 in first-appearance order), which starts the row and sits on the lamps as a disc beside
  or below them. Each driven lamp has a black, white, black outline (inset 1 px and thinner where lamps
  sit within 8 px of each other). More than three rows go in two columns (`cols` overrides). The markers
  fade in with the caption and do not move.
  Where the lamps are is asked of the player: the build runs `remodel bezel check IMAGE --placement WxH
  --wide W [--aspect A]` (the player's own layout code; `W` and `A` are the shot's `--bezel-wide` and
  `--aspect`, and a shot under an annotation must pass `--bezel-wide` itself so that the player's default
  cannot change the video) and uses the lamp boxes it prints, saved as `ui/placement-ID.json`. It fails
  where the player would draw a plain frame or wings. The placement now reports `wings`, `marquee` and the
  marquee's `top` offset by the player's own rule (with `--fill` the Side fill row, default Auto), and the lamp
  boxes it prints are laid out below that offset; the wings and marquee themselves are still not given as
  rectangles, so the refusal stays for now. The plate (`x`, `w`, `bottom` from the foot, its
  height follows the text; its caption 28 px, its rows 20 px) must stay off the game picture and off every
  driven lamp; the stills check fails otherwise, and when an outline is not on its lamp's box.
- A footage beat without `annotate` may give `plate: {x, w, bottom}` to put its line on the frame's
  floor as an annotated beat does, and may show `parts` in place of one `shot`: two to four
  `{ shot, label }`, cut one after another at equal lengths on the beat grid (each part plays its
  shot from its first frame; shots of one size). A label is a claim like any other text. On a
  full-bleed shot the label is a row of the plate; a shot smaller than the stage (a wider screen,
  for instance 1920x804) sits centred at its own size with a thin outline, the label in the bar
  above it and the spoken line in the bar below. Lamps side by side that share a number (a pair
  bound by one line) carry one disc, on their outer side, and a square lamp box gets a round outline.
  A row that folds lines together must name every lamp those lines drive.
- `terminal` beat: `command`, `output` and a `key`. `output.capture: { frame, game }` runs
  `remodel bezel check NAME.ext --game G` in the frame's folder (through `tools/capped`)
  and shows its report, which must end `0 errors, 0 warnings`; the shown command must be
  exactly that command. `output.elide` is a list of `[first, last]` output line numbers
  left out (each gap shows `...`); the full report is saved as `ui/bezel-check.txt`. Each
  `key` entry `{ line, term, text }` numbers the first output line that starts with `line`
  and adds a row to the key beside the terminal.

Layout rules the stills check enforces: no element crosses its panel, the frame window or
the frame's edge; headline 84 px or more, text 40, caption 34, detail 30, annotation (bind
rows, terminal text) 24; the brand reads `reModel` after CSS; three frames recaptured in a
second browser are byte-identical. Hook text shrinks (never below its minimum) to fit its
panel.

## Narration

Text-to-speech from a local Kokoro server (voice `am_puck`, `"narration": { "voice", "speed" }`
in the data object may change voice and speed). The server is OpenAI-style:
`POST $TTS_URL/v1/audio/speech` with `{ model: "kokoro", voice, input, response_format: "wav", speed }`.
The address comes only from the environment (`TTS_URL=http://HOST:PORT`); no host is built
into the tooling, and the doctor reports whether it answers. Each line is cached in
`out/release-video/cache/tts/` under the sha256 of (text, voice, speed, server model), so a
rebuild asks for nothing it already has. A `say` line is spoken, shown as the caption, and
written to the `.srt` and the description in `youtube.txt` with the same timings. The mix
is narration only, normalised to -16 LUFS, AAC 48 kHz, one audio stream in the MP4 (none
when the build is silent). Without `TTS_URL` the build is silent, captions stay, and
`report.txt` says so. Write `say` lines plain and dry, one factual sentence a beat, from the
CHANGELOG; avoid dotted signal names in them (the voice spells the dots).

## Footage

A shots file lists what to capture (`tools/release-video/lib/shots.mjs` documents it):

```json
{ "shots": [ { "name": "ts", "game": "topskatr", "tour": "expert", "from": 3240, "count": 300,
  "size": "1920x1080", "frame": { "dir": "$ART/topskatr", "name": "topskatr" } } ] }
```

The footage stage (`shoot.mjs`, run by the build for any shot whose folder is incomplete)
makes a recording of the game, then plays it in the player and writes a picture of every
game frame from `from`:

- the recording is `remodel --game G --rom rom recording from-tour TOUR --file F` for a
  built-in tour (`crates/romset/src/games/tours/`), or `--input SCRIPT` with a length, or an
  existing `.rmrec` named by `recording` (the owner's own, for instance);
- the frames come from `tools/lock render -- tools/headless-sway -- tools/capped remodel-play
  --replay F --replay-here --fast --frames N --shot-frames DIR:FROM --shot-size WxH --bezel NAME
  --lighting subtle --edge-glow auto --no-splash` (a built-in frame: `--bezel auto --lighting auto`) with the frame's files copied into the
  run's private `$XDG_DATA_HOME/remodel/bezels/` (never the real data folder);
- into `out/release-video/VERSION/footage/NAME/` as `000000.png` upward, with a marker that
  records the command, the recording, the player and the frame files: an unchanged shot is not
  run again.

A frame that is built into the player is shot as a new install shows it: `"frame": { "dir": "$ART",
"name": "kind-driving", "builtin": true }` copies nothing (the run's data folder stays empty), passes
`--bezel auto` and `--lighting auto`, and reads the files in `dir` (the frame's art and `.txt` from
`assets/bezels/frames/` at the player's commit) only for the annotations and the placement. A shot
with `"input": SCRIPT, "live": true` makes no recording: the player runs the game itself with
`--input SCRIPT` (the CLI cannot record a light-gun game's aim, which is read through counters).

The build refuses a shot whose folder is incomplete or whose frames are not the stated size
(they are shown 1:1). Pick a stretch from the picture itself: scout a long range at low
resolution and cut a sheet. Until a video has real footage a shot may carry
`"placeholder": {"kind": "art", "asset": KEY}` or `{"kind": "solid", "color": "#223355"}`;
the build draws stand-in frames, stamps the video "Placeholder footage" and requires
`ALLOW_PLACEHOLDER=1`. Menu stills work the same way (a `file`, or a placeholder).

The game's picture can carry third-party marks (a sponsor board, the music ticker in Top
Skater); they are in real frames and the video adds none of its own.

Frames, stills, audio and videos are never committed.

## Upload

`youtube.txt` holds the title and a description with the CHANGELOG link at the release's
tag. The description's link line is this template (the code carries the same label):

    Everything in this release: https://github.com/OWNER/REPO/blob/vX.Y.Z/CHANGELOG.md

There are no chapters: YouTube needs at least three, each 10 seconds or longer, and a video
this short reads better without them. The owner uploads the MP4; the release notes and site
then link the poster to the video page.

## Browser

The page's frames are captured by the pinned chrome-headless-shell over `--remote-debugging-pipe` (no
TCP port) with software GL, with the browser's own sandbox on (no `--no-sandbox`: on the build machine chrome-headless-shell runs without it; `RELEASE_VIDEO_NO_SANDBOX=1` adds it for a machine that cannot) and without `--allow-file-access-from-files` (the page loads its own folder fine). `RELEASE_VIDEO_OUT_ROOT` must stay inside `out/`. The tools
are re-hashed on use: the fonts against `pins.json`, the browser against the hash the
doctor stored after unpacking it.

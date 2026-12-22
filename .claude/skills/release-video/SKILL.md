---
name: release-video
description: Make the release video for a reModel release with visible changes (20 to 45 s, 1920x1080, 57.5 fps, narrated or silent) from the CHANGELOG section, reModel's own renders and the tools in tools/release-video/. Use when asked to make, check or redo a release video, its stills, or its YouTube text.
---

# Release video

Read `docs/release-video.md` first (commands, data object, footage interface). The
idea (an HTML page that can draw any moment on request, captured frame by frame by
headless Chrome) comes from the feature-video skill in n8n's nod repository; the code
here is our own.

Rules that do not bend:
- Made before the tag, only for a release with visible changes. A fixes-only patch gets
  text notes, not a video. A video never delays a release; if a check fails after one
  fix attempt, stop and report.
- 16:9 only, 57.5 fps, one video frame per game frame. Narration only: text-to-speech from
  the local speech server named by `TTS_URL` (never a host written into the code or docs),
  voice `am_puck`; without `TTS_URL` the build is silent and says so. `MUSIC=1` is refused
  until the owner has approved music; no game audio.
- Style is annotated footage (owner's choice): game picture full-bleed, white on near-black,
  Archivo and IBM Plex Mono, no accent colour, no highlight colour, pills, chips, glow,
  all-caps italic type or "01 · LABEL" eyebrows. Do not bring them back.
- Hosted on YouTube. The owner uploads by hand: you produce the MP4 and `youtube.txt`
  (title, description with the CHANGELOG link; no chapters), the `.srt` of the narration. Release notes and the site
  show the poster linking out. No embeds.
- Nothing generated is committed: `out/release-video/` and your scratch are git-ignored,
  and game frames, audio and fonts never go on main. Only the data object and shots file are committed.
- Phrases about unannounced work are refused (hashed list in lib/claims.mjs); never
  "Remodel"/"ReModel". Every on-screen or spoken string (`say` included) has a `src`. The claims check proves a
  fragment exists, not that it supports the claim: read `claims.txt` yourself.
- Scratch in `out/scratch/`, never `/tmp`. Render with the CLI; no visible player windows.

## Steps

1. **Facts first.** Read the release's CHANGELOG section (`## x.y.z`, or `## Unreleased`
   on a branch) and the docs it points at. Pick 3 to 5 visible things; write what each
   shows in the CHANGELOG's own words. Leave out what is not a picture. Say limits the
   release states (for 0.22.0: frames draw for a game played alone or over the network, not
   for same-screen link play; the format is experimental).
2. **Doctor.** `make release-video-doctor` once per machine (fetches the pinned browser
   and fonts into `out/release-video/cache/`).
3. **Data object and shots.** Copy `tools/release-video/examples/0.22.0.json` (and its
   `.shots.json`) to `tools/release-video/releases/VERSION.json`. Beat kinds: footage (with
   `annotate`: the frame's real `bind =` lines and leaders to the lamps), compare, menu,
   terminal (the real `remodel bezel check` report and a numbered key), list; use
   `template: "fixes"` for a patch release that has a visible fix. Each beat has an optional
   `say` line: one plain, dry, factual sentence from the CHANGELOG, which is spoken and shown
   as the caption. Beat length follows the speech (rounded up to whole beats); the total must be
   20 to 45 s. Run `make release-video-claims VERSION=x.y.z` until it passes.
4. **Footage.** The build runs the footage stage for any shot whose folder is missing: it
   needs release builds of `remodel` and `remodel-play` from the release's code (build into
   your own target dir; `REMODEL_BIN`, `REMODEL_PLAY_BIN`), the ROMs, the frame art (`ART=DIR`)
   and a render lock. Pick the stretch by looking: scout a long range at 480x270 with
   `node tools/release-video/shoot.mjs SHOTS --out DIR`, cut a sheet, choose where the
   signal visibly changes. Use the built-in tours; the owner's own recordings only read-only.
   Players run only on `tools/headless-sway` under `tools/lock render` and `tools/capped`.
   Run `remodel bezel check` on every example frame shown (0 errors, 0 warnings; the terminal
   beat does it for the frame it shows). Pick frames without surprises (the game's own third-party
   boards and music ticker are in the picture; say so in the report).
5. **Template and stills check.** `make release-video-stills VERSION=x.y.z` and read
   `sheet.png` and `sheet-phone.png` yourself. The automatic check covers layout (nothing
   crosses its panel, the frame window or the caption safe area; minimum text sizes;
   brand case, nothing on a lamp; recapture is identical). You still judge: each caption is true of the
   frames under it (look at the cue frames), no empty frame in a transition, the poster
   (frame 0) is a complete picture, and everything that must be read is legible at 390 px.
6. **Render.** `make release-video VERSION=x.y.z`. Minutes. It re-runs the stills check
   first, then checks the file with ffprobe (size, rate, frame count = 120 x bars, 20 to
   45 s, exactly one AAC 48 kHz audio stream when narrated and none when silent, under `MAX_MB`).
7. **Finish.** Look at `reModel-VERSION-sheet.png` (cut from the finished file) and the
   poster. Read `report.txt`, `youtube.txt` (no chapters: YouTube needs three of 10 s or more) and the `.srt`.
8. **Report.** Say what was looked at, what failed and was fixed, what is placeholder, whether it was narrated,
   and give the paths. Do not publish. The owner uploads the MP4 by hand, then the release
   notes and site get the poster with a link to the YouTube page.

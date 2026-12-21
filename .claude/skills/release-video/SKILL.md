---
name: release-video
description: Make the release video for a reModel release with visible changes (20 to 30 s, 1920x1080, 57.5 fps, silent) from the CHANGELOG section, reModel's own renders and the tools in tools/release-video/. Use when asked to make, check or redo a release video, its stills, or its YouTube text.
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
- 16:9 only, 57.5 fps, one video frame per game frame, silent. `MUSIC=1` is reserved
  until the owner has listened to a synth track and approved it.
- Hosted on YouTube. The owner uploads by hand: you produce the MP4 and `youtube.txt`
  (title, description with the CHANGELOG link; no chapters). Release notes and the site
  show the poster linking out. No embeds.
- Nothing generated is committed: `out/release-video/` and your scratch are git-ignored,
  and game frames never go on main. Only the data object and shots file are committed.
- Phrases about unannounced work are refused (hashed list in lib/claims.mjs); never
  "Remodel"/"ReModel". Every on-screen string has a `src`. The claims check proves a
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
3. **Data object and shots.** Copy `tools/release-video/examples/synthetic-0.22.0.json`
   (and its `.shots.json`) to `tools/release-video/releases/VERSION.json`. Beat kinds:
   footage, compare, menu, terminal, list; use `template: "fixes"` for a patch release
   that has a visible fix. Lengths: 10 to 14 bars (a bar is 120 frames), every cut on a
   beat. Run `make release-video-claims VERSION=x.y.z` until it passes.
4. **Captures.** Footage frames and menu stills are made by the footage stage
   (not built yet): fill each shot's folder `out/release-video/VERSION/footage/NAME/`
   with `NNNNNN.png` from `remodel-play --shot-frames` on a headless sway through
   `tools/lock render` and `tools/capped`, and keep the input script in the shots file.
   Until then use `placeholder` shots with `ALLOW_PLACEHOLDER=1`; such a build is a pipeline
   test, stamped "Placeholder footage", never a release video. Where a clean moment
   exists, pick frame ranges without sponsor boards or the music ticker. Run
   `remodel bezel check` on every example frame shown (0 errors, 0 warnings).
5. **Template and stills check.** `make release-video-stills VERSION=x.y.z` and read
   `sheet.png` and `sheet-phone.png` yourself. The automatic check covers layout (nothing
   crosses its panel, the frame window or the caption safe area; minimum text sizes;
   brand case; recapture is identical). You still judge: each caption is true of the
   frames under it (look at the cue frames), no empty frame in a transition, the poster
   (frame 0) is a complete picture, and everything that must be read is legible at 390 px.
6. **Render.** `make release-video VERSION=x.y.z`. Minutes. It re-runs the stills check
   first, then checks the file with ffprobe (size, rate, frame count = 120 x bars, 20 to
   30 s, no audio, under `MAX_MB`).
7. **Finish.** Look at `reModel-VERSION-sheet.png` (cut from the finished file) and the
   poster. Read `report.txt` and `youtube.txt` (no chapters: YouTube needs three of 10 s or more).
8. **Report.** Say what was looked at, what failed and was fixed, what is placeholder,
   and give the paths. Do not publish. The owner uploads the MP4 by hand, then the release
   notes and site get the poster with a link to the YouTube page.

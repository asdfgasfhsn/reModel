# The settings kit

reModel's settings screens and in-game menus are built from one closed set:
**4 layouts, 8 rows and 21 parts** (`crates/play/src/kit/`). A page is data;
it holds no drawing code. The kit draws it, moves the focus, writes the hint
bar, handles pad, keys and mouse, and reports what the player did. The
existing pages move onto it step by step.

**A new layout, row or part needs the owner's approval.** The request says
which existing item was tried first and why it does not fit.

`make kit-gallery` draws every item in every state at 1024x768, 1280x720,
1920x1080, 2560x1080 and 3440x1440 into `out/scratch/kit-gallery/`, with a
contact sheet per size (`KIT_SCENE=NAME` for some of them). It needs a GPU,
but no window and no ROM.

## Layouts

| Layout | Use it for | Not for |
|---|---|---|
| Side panel (`Layout::Side`) | the Esc menu and its short pages; up to 12 rows in 3 blocks | help text, tuning |
| Settings page (`Layout::Page`) | every setting; `stage` widens the detail side for devices | a task with an order |
| Live dock (`Layout::Dock`) | tuning judged on the full picture; 6 cells a tab, 3 actions | anything the picture does not show |
| Step by step (`Layout::Steps`) | set-up, calibration, reports; 5 steps, 3 buttons | settings a player comes back to |

## Rows

| Row | Use it for |
|---|---|
| Stepper | 3 to 6 named choices |
| Switch | any two choices, each half named |
| Slider | a number over 7 or more steps; one named stop at the low end ("Auto") |
| List | 7 or more choices, or names found at run time |
| Link | go to a page or a task (chevron), or act now; a destructive one arms first |
| Binding | one game input and what is set to it |
| Text | a typed value (keyboard only) |
| Info | a read-only fact |

Any row can be changed here (`changed`), the same for every game
(`every_game`) or unavailable with its reason (`unavailable`). Leave out a row
that can never apply to the game; show one that could as unavailable.

## Parts

Section tabs, sub-tabs, group heading, preset cards, detail panel, live
meter, device card, hint bar, key cap, button, attention mark, toast, overlay
list, question, slot card, text block, busy, step header, dock cell, dock bar,
dock chip. The hint bar, key caps and marks are the kit's own: a page cannot
set them.

## Rules for choosing

- A group holds 1 to 6 rows; a page or sub-tab at most 12 rows in 4 groups.
  A tab of game inputs is the exception: one row per input.
- Preset cards come first; the rows they set go one level down.
- A sub-page only past 12 rows, or for tuning most players never open. One
  level only.
- Help goes in the detail panel: four lines, two at 4:3, plain words.
- Limits: a Stepper value 20 characters; a Switch's two names 24 together; a
  group heading 20; a sub-tab 18. Row names are never shortened, so keep
  them short (the tests fail if one does not fit).

## Adding a page

1. Build a `kit::Screen` from your own state, each frame: a layout, its
   groups and rows (`Row::stepper(...)`, `.saved_per_game()`, `.help(...)`).
   Ids are yours; the kit never reads them.
2. Give it to `Kit::show` with the pad's presses (`kit::Input`; the kit reads
   the keyboard and mouse from egui itself).
3. Apply the returned `Event`s. The kit changes nothing of yours: a toggled
   switch shows toggled when your next `Screen` says so.
4. Add a scene to `crates/play/src/kit/gallery/sample.rs` if it shows a state
   the gallery lacks, and look at it.

A page module calls no painter, takes no screen space, builds no frame and
names no colour or font size: `make kit-check` (part of `make check`) fails
if it does. The pages that predate the kit are listed in
`tools/kit-baseline.txt`, which only ever shrinks
(`tools/kit-check.sh --update` after removing drawing code).

## Alignment

All positions come from `kit/grid.rs`: row names, group headings and card
titles share one left edge, marks have their own column, every value ends on
one right edge, and a row's text sits on one baseline. Change a number there,
not in a part.

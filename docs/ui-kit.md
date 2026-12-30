# The settings kit

reModel's settings screens and in-game menus are built from one closed set:
**7 layouts, 8 rows and 24 parts** (`crates/play/src/kit/`). A page is data;
it holds no drawing code. The kit draws it, moves the focus, writes the hint
bar, handles pad, keys and mouse, and reports what the player did. No page
of the player uses it yet; they move onto it step by step.

**A new layout, row or part needs the owner's approval.** The request says
which existing item was tried first and why it does not fit.

`make kit-gallery` draws every item in every state at 1024x768, 1280x720,
1280x800, 1920x1080, 2560x1080 and 3440x1440 into `out/scratch/kit-gallery/`, with a
contact sheet per size (`KIT_SCENE=NAME` for some of them). It needs a GPU,
but no window and no ROM.

## Layouts

| Layout | Use it for | Not for |
|---|---|---|
| Side panel (`Layout::Side`) | the Esc menu and its short pages; up to 13 rows in 3 blocks | help text, tuning |
| Settings page (`Layout::Page`) | every setting; `stage` widens the detail side for devices | a task with an order |
| Game page (`Layout::Game`) | a game from Showcase or the Library: picture, actions, version, a shelf of up to 4 tabs; 5 buttons | settings |
| Live dock (`Layout::Dock`) | tuning judged on the full picture; 6 cells a tab, no buttons of its own | anything the picture does not show |
| Step by step (`Layout::Steps`) | set-up, calibration, reports; 5 steps, 3 buttons | settings a player comes back to |
| Start page (`Layout::Start`) | before there are games: the logo, a heading, two or three lines, a few rows or a progress bar | anything once games are there |
| Players (`Layout::Seats`) | who plays: 1 to 4 cards where the pictures are, the devices in none, a foot with up to two buttons and a choice | anything that is not a seat |

`Layout::Under` is no page: the caller draws what is there and the kit lays
only its overlay and hint bar over it (the launcher's "Quit reModel?").

Steps judged on what is behind them (the first look) set `Steps::behind`: no
ground, header or columns, but a panel along the foot with the step names, the
prompt, the lead (two lines at 4:3), a `StepBlock::Choice` and pointer-only
buttons at the right, over a picture that fills the window
(`Behind::picture`, or whatever the caller drew) with `Behind::busy` said in
the middle while there is none. `StepBlock::Choice` is a Switch or Stepper row
drawn with its two or three choices side by side: left and right or a click
change it, A follows it (`Activate`), and `Row::accept_hint` names that in the
hint bar. `StepBack::Skip` is for steps nobody has to take.
LB, RB and a click on a step's name go to it (`Section`), stopping at the ends.

A step that a press on any gamepad answers sets `Steps::answers`: no pad moves
the page (the caller takes their presses), B held is Back, and the hint bar
says so. `Steps::warn` puts the attention mark before the lead.

## Rows

| Row | Use it for |
|---|---|
| Stepper | 3 to 6 named choices |
| Switch | any two choices, each half named |
| Slider | a number over 7 or more steps; one named stop at the low end ("Auto") |
| List | 7 or more choices, or names found at run time |
| Link | go to a page or a task (chevron), or act now; a destructive one arms first |
| Binding | one game input and what is set to it |
| Text | a typed value (a keyboard; a pad too where the row asks for the on-screen one) |
| Info | a read-only fact |

Any row can be changed here (`changed`), one no game has a value of its own for
(`every_game`, not said on screen) or unavailable with its reason (`unavailable`). Leave out a row
that can never apply to the game; show one that could as unavailable.

## Parts

Section tabs, sub-tabs, group heading, detail panel, live
meter, device card, hint bar, key cap, button, attention mark, toast, overlay
list, question, slot card, text block, busy, step header, dock cell, dock bar,
dock chip, progress bar (`Progress`, on the start page: for work whose end is
known; `busy` is for the rest), on-screen keyboard. The hint bar, key caps and marks are the kit's own: a page cannot
set them. The **Poster tile**
(`kit/poster.rs`) is a game's cover at 2:3, with its title where it has no
cover of its own; `poster::fit` packs a wall of them.

The launcher's places are drawn by `kit/front.rs` from data, under the
Marquee header, with the sub-tabs, hint bar and Poster tile. They are not a
layout: a page cannot ask for them, and their focus is the launcher's chosen
game, not a widget.

## The on-screen keyboard

`kit/keyboard.rs`. A Text row built with `Row::keyboard(limit)` brings it up on
a pad's A; a click, a tap or Enter types in the row as before. Done gives the
row's `Set` with what was typed (trailing space cut, possibly empty: the page
chooses what that means); B and Esc give nothing. A page does nothing else but
pass the pad's presses on, Start included, while `Kit::keyboard_up`, and read no
keys of its own then.

- A sheet over the page: the row's name, the text with "n of limit", ten keys a
  row (four rows of characters, then Capitals, Space, Delete, the next page and
  Done) and its own hint bar. The keys that a pad button presses show its cap.
- Three pages of keys, the same size: letters and digits, symbols, accented
  letters. Every character is one `linknet` keeps and the menus' fonts draw
  (tested); add one only where both hold.
- It is meant for names: the first letter and one after a space are capitals by
  themselves. A row of paths would have to say otherwise first.

## Rules for choosing

- A group holds 1 to 6 rows; a page or sub-tab at most 12 rows in 4 groups.
  A tab of game inputs is the exception: one row per input.
- A row that sets others (Picture style) comes first; the rows it sets go one level down.
- A sub-page only past 12 rows, or for tuning most players never open. One
  level only.
- A Page with no sections is a chooser: the heading stays at 4:3. The folder
  chooser's list is as long as the folder, so the row and group limits do not
  apply to it. `Page::actions` names what the page does besides its rows (X or
  S, Y or T); they stand in the hint bar and come back as `PageAction`.
- Help goes in the detail panel: four lines, two at 4:3, plain words.
- Limits: a Stepper value 20 characters; a Switch's two names 24 together; a
  group heading 20; a sub-tab 18. Row names are never shortened, so keep
  them short (the tests fail if one does not fit).

## Adding a page

A page is a function from your state to a `Screen`, and a function that
applies the events. This one is complete:

```rust
use crate::kit::spec::*;
use crate::kit::{Event, Input, Kit, Layout, Screen, Toast, Value};

struct Sound {
    music: f32,
    mute: bool,
    output: usize,
}

fn screen(s: &Sound) -> Screen {
    let volume = Slider { min: 0.0, max: 100.0, step: 5.0, value: s.music, unit: "%".into(), ..Slider::default() };
    let rows = vec![
        Entry::Row(
            Row::new("music", "Music volume", Control::Slider(volume))
                .saved_per_game()
                .help("How loud the game's music is."),
        ),
        Entry::Row(Row::switch("mute", "Mute", ["Off", "On"], s.mute as usize).every_game().help("No sound at all.")),
        Entry::Row(
            Row::stepper("output", "Output", &["Stereo", "Mono", "Swapped"], s.output)
                .saved_per_game()
                .help("Which speaker gets what."),
        ),
    ];
    let page = Page {
        heading: "Settings".into(),
        sections: vec![Tab::new("Picture"), Tab::new("Sound")],
        section: 1,
        who: "Every game".into(),
        groups: vec![Group::new("Volume", rows)],
        ..Page::default()
    };
    Screen { layout: Layout::Page(page), over: None }
}

/// One frame; false: leave the page.
fn frame(kit: &mut Kit, ctx: &egui::Context, s: &mut Sound, pad: &[(crate::launcher::Nav, bool)]) -> bool {
    let shown = screen(s);
    let input = Input { pad, ..Input::default() };
    for event in kit.show(ctx, &shown, &input).events {
        match event {
            Event::Set(id, Value::Number(v)) if id == "music" => s.music = v,
            Event::Set(id, Value::Index(i)) if id == "mute" => s.mute = i == 1,
            Event::Set(id, Value::Index(i)) if id == "output" => s.output = i,
            Event::Remove(id) => {
                let toast = Toast { id: "saved".into(), word: "Removed".into(), text: id, button: Some("Undo".into()) };
                kit.toast(ctx, toast);
            }
            Event::Back => return false,
            _ => {}
        }
    }
    true
}
```

Then add a scene to `crates/play/src/kit/gallery/sample.rs` if it shows a state
the gallery lacks, look at it, and hold the page to the limits with
`kit::limits::problems(&[screen], &[])` in a test. Only the pages a test gives to
`limits::problems` are checked for names and choices that fit; the settings
screen's are in `pages/tests.rs`, which also checks that nothing is cut short.

## Shapes

Boxes have corners of 4 (`grid::RADIUS`), small parts under 24 high of 2
(`grid::SMALL`), and anything slanted or running edge to edge none. Nothing is
round but the pad's A B X Y, which picture round buttons. `tools/kit-check.sh`
refuses a larger number.

- **Focus**: a 2 wide outline in the part's own shape, standing outside it,
  with a glow round it (`Pen::focus`).
- **Values** end on one edge in every row. The 18 after it (`grid::SLOT`) holds
  a list's or link's mark and the chosen stepper's right arrow, so nothing
  moves as the focus does. A stepper shows its arrows only while chosen.
- **Switch**: a box with 2 padding, the chosen side white with dark text.
- **Slider**: a track 4 high, filled in white, and an upright bar 6 by 18.

## The Players page

`Layout::Seats` (`kit/seats.rs`, filled by `launcher/players.rs`) has, from
the top: the settings bar; a lead of up to three lines; the cards; a strip of
the devices that are in no card; the foot; the hint bar.

- **A card**: a small square in the seat's colour, the player and the place;
  the device's name and line, with a square that lights while it is pressed
  (an empty seat: what it asks for); its picture at the right where there is
  room; a dim line about it; named lines (`SeatInfo`, "And N more" where they
  don't all fit); and its rows. Three rows are closed up, and in a window too
  low for them a card with `spare` set leaves out its first. One card is large, two stand side by side,
  three or four two by two with their rows stacked at the right. Below 760
  design points wide they stand in one column.
- **The strip** (`strip_title`, `strip`): 4, 3 or 2 cards a row by width,
  further rows where the cards above don't need the height, else "And N more";
  in a window too low for the cards, one row of names alone.
- **The foot**: the button (`Button(0)`, `seats::GO`), a second one
  (`Button(1)`, `seats::SECOND`) and at the left either a line (`status`) or a
  choice (`keep`, a stepper drawn with its choices side by side). Where they
  don't fit, the choice stands over the buttons, and its name over it.
- A click on the page's ground is `Activate(seats::PAGE)`.
- `joins` puts Join in the hint bar.

Elsewhere the kit's own parts carry it: a `Row::link` in the pause panel and on
the game page (`GameView::players`), a `Toast` with a button and a hint for a
new controller in the launcher, and an `Over::Question` under `Layout::Under`
for a lost controller (`lost.rs`).

The page is scaled by the window's height, and by its width where that is the
smaller (720 design points across), so a tall window has one column. Left and
right go to the card beside, up and down through a card's rows, then to the
card above or below and on to the foot. The caller's overlay (a list) asks
where to move. A kit drawn over another kit's screen is `Kit::on_top()`.

## Events

The kit changes nothing of yours: a toggled switch shows toggled when your
next `Screen` says so.

| Event | When |
|---|---|
| `Set(id, value)` | a row changed: `Index` of its choice, `Number`, or `Text` |
| `Activate(id)` | a Link followed, or an action confirmed |
| `Listen(id)`, `CancelListen(id)` | a Binding wants an input; the wait was cancelled or ran out |
| `Option(id, i)` | a Binding's option |
| `Back` | one level back; on the top page, close |
| `PreviousStep` | Back on a step whose `back` says so |
| `Section(i)`, `SubTab(i)` | a tab (in the dock, `SubTab` is its tab) |
| `Remove(id)` | Del, or X or S, on a marked row: the game's own value is handed back to what it follows |
| `Undo`, `Find` | View or Ctrl+Z (Cmd+Z on a Mac); "/" |
| `Slot(id)`, `Device(id, i)` | a save slot; a Device card's button |
| `Button(i)` | a step's or a Question's button |
| `PageAction(i)` | a Page's own action, by key, pad or its hint |
| `Choose(i)`, `Close`, `Query(text)` | your own overlay: an item, Back, Search's words |
| `ToastButton(id)` | that toast's button |
| `DockHidden(bool)`, `DockAction(i)` | the dock hidden or shown; an action, however it was pressed |

## Overlays, toasts, figures

- A List and a Binding open their own overlay. For search, set
  `Screen::over` to `Over::List`, or `Over::Question` for a destructive
  action, until you get `Close` or act on a choice. A `Question` with
  `close`, a second paragraph, is a welcome instead (the first look's): a
  wider box, and Back says what its other button does. A row inside a list can
  only be a Switch, a Stepper or a Slider (`OverRow`). A list starts on its
  ticked choice, else its first; `List::start` names another (the safe one of
  a question). Search keeps its words
  in `List::query`; the field is the kit's, and `Query` tells you what it
  holds. Matching is yours.
- `Kit::toast` shows one (three at most). The same id replaces it; a click
  puts it away. On a page they stand at the foot, over the hint bar (at 4:3
  over the help); while the focused row is there, at the top.
- `Page::figure` keeps room at the detail panel's top; what you gave
  `Kit::set_figure` draws there. It is absent at 4:3. `Page::meters_folded`
  leaves the meters out of the panel, `Page::meters_folded_narrow` out of the
  foot at 4:3 (set it for a whole tab, or the list moves with the focus). On a
  window too short to show four rows above them they give way by themselves,
  unless `Page::meters_needed` says the player is waiting on them.
- `Kit::set_picture` gives the kit the textures that a preview or a save slot
  names by number. A preview given as taller than wide
  (`Kit::set_picture_part`, a cover) is drawn tall, and at 4:3, where there is
  no detail panel, stands beside the rows.
- `Kit::focus(id)` focuses a row, device card or slot when its page is next
  shown, across a change of page.

## The page frame

A page and a step page stand in one frame with one left and one right text
edge (`grid::frame`). The bar's heading (at 4:3 its first tab), the sub-tabs,
group headings, row names, the 4:3 help and the first hint share the left
edge. The game's name and the detail panel share the right edge, and at 4:3
values end on it, so the list fills the frame. Rows, cards and focus rings
reach `grid::NAME_PAD` outside the text edges. On an ultrawide window the
whole frame is centred, the bar's and hint bar's text included; only their
backgrounds and lines run the full width. `kit/tests.rs` checks the edges at
all six sizes from what was painted.

## What goes on a page

- **A section only where it has a job.** From the launcher there is no Game
  unless the game plays linked; the rows for testing then stand at the foot of
  System.
- **Hide what can't apply here** (link play rows outside a link game, frame
  rows with no art). Grey out only what the player can make available from the
  settings, and say how ("Needs Shimmer reduction").
- **Order rows by use**, the most used first.

## The settings screen's sections

The settings screen (`crates/play/src/pages/`) is one Page with a tab per
section, and each section is a file: `picture.rs`, `screen.rs`,
`controls.rs`, `sound.rs`, `speed.rs`, `game.rs`, `system.rs`. A section has
one function, `build(cx, out)`:

- `cx.s` is the settings being edited and `cx.view` what the menu knows about
  the game and the machine.
- `out.row(row, act)` makes an entry of a kit row and says what it does:
  `act` gets the settings to change (or an `Action` to ask of the player)
  when the player changes or follows the row.
- `out.group(title, entries)` adds the group; `out.page` is the kit's `Page`
  for the rest (sub-tabs, devices, meters, the preview).

`pages/mod.rs` fills in the heading, the sections and who the settings are
for, shows the page, passes the events to the rows and closes on
`Event::Back`. To replace a section, replace its file. A section that needs
an event no row carries (`Listen`, `Option`, `Button`), an overlay or state of
its own gets it in `Pages`: keep the state in a field there, and handle the
event beside `Set` and `Activate`.

Controls is the one with state of its own (`pages/controls.rs`): it makes its
whole screen, the set-up steps included, and `Pages::show` lends it the
devices, the bindings and the settings, passes it every event, and carries
out what it answers (`Outcome`). While a binding listens, the player hands
keys and pad inputs to `Pages::caught` instead of the menu.

## The Esc panel

A Side panel over the game (`pages/esc.rs`): Resume, Quick save, Quick load,
Save slots; Photo mode, Volume, Game settings; Settings, Help, Back to games,
Quit: eleven rows (twelve with a wheel's force), 4 apart so the focus ring
stays off their text. Save slots and Help are pages of the same panel. Quit
asks over it. A side panel may hold up to 13 rows.

- Volume is the settings' own row, borrowed, so it changes the same way in
  both places.
- A on a slot's card opens the overlay list titled by the slot: **Load** and
  **Save over this slot**, or for an empty slot **Save here** alone (Load is
  left out, not greyed). Focus starts on the first of them. Saving over a
  used slot does not ask.

## The live dock

One component (`Layout::Dock`) for photo mode (`photo/dock.rs`) and for
tuning over the game (`pages/tune.rs`, whose cells are the settings screen's
own rows).

- Top to bottom: the tab line (LB, the tabs, RB; at its right what a change
  applies to, or what View takes back), the cells, a line of help about the
  focused one, and the hint bar. Its text starts and ends on the page frame's
  edges, and its height is the same on every tab.
- Only cells take the focus, and they read as a row: left and right walk them
  and stop at the ends; up and down change the focused one (up: more, or the
  next choice) and stop at its ends; A opens a long list, steps a short value
  round, or does `Dock::accept` (photo mode: the shutter). (A page or a side
  panel stacks its rows, so there up and down move and left and right change.)
- Six cells a line; at 4:3 two lines of three, filled and walked line by line.
  A cell has one width, alone on its tab or not.
- The panel is the least solid at which its text reads over a white picture:
  4.5:1, and 3:1 for symbols and the reason a cell is off. The focused cell's
  dim text is a step lighter for it, and an off cell's reason is `TEXT_DIM`,
  not `OFF`. A test in `kit/dock.rs` holds this, for the hint bar and
  Compare's labels too.
- The hint bar has six entries at most. Hidden (Y), the dock is its hint bar:
  "Show the settings" and `Dock::back`.
- `Dock::sweeps` makes the triggers Compare's: a tap is `Compare(None)` (on or
  off), a hold `Compare(Some(by))` each frame (move the divider).

## Who has the keys

- While a kit screen is up, Esc and Start are the kit's. Close your menu on
  `Event::Back`, never on the key: Esc also closes overlays and fields.
- While `Kit::holds_keys()` is true (an overlay, a field, a wait, an armed
  action), act on no key at all, your own shortcuts included.
- The first frame a screen comes up takes no input, so the press that opened
  it, and anything left over from the game, does nothing there. The kit sees
  that it was not shown from egui's frame count; if you run no egui frames
  while it is away, call `Kit::hide()`.
- Pass the pad's presses as they come, not through `Nav::view_as_back`, or
  View cannot undo. Each press in `Input::pad` says whether it is a held
  direction repeating, so lists and steppers stop at their ends.
- While a Binding listens, the input wanted is yours to read from the device
  (B too, where `hold_back`). Pass the key's press on to egui as well (the
  kit ignores it while listening), so that a held key's repeats do not count
  as new presses and start the wait again.
- A Binding that listens with `Ends::Never` only shows what is pressed: it
  does not stop by itself, and only B held or Esc ends it ("Try the pad").

A page module calls no painter, takes no screen space, builds no frame, adds
no widget of its own and names no colour or font size: `make kit-check` (part
of `make check`) fails if it does. The lines that the pages older than the kit
draw with are listed in `tools/kit-baseline.txt`, and lines only leave it
(`tools/kit-check.sh --update` after removing drawing code).
`figure.rs`, the device pictures, is watched too: what it draws today is
listed, and a page gets a picture through `Page::figure`.

## Alignment

A side panel too full to fit (the pause menu with a stopped wheel force) closes
up instead of scrolling: the gaps at the rules first, then between rows, then
the version line goes.

The game page (`kit/game.rs`, filled by `launcher/gamepage.rs`) keeps the
Showcase scene behind it: the horizon, the picture's light beside it and on the
floor, and the header band, with "Games › Title" where the plates stand. The
picture is at the left from 76 points down, 396 high (336 in a narrow window);
the title, facts, a row of 44-point buttons, the version and where the player
stands are beside it, with the cabinet's drawing at the right on the picture's
foot line (the poster where there is no drawing; both from 1500 points wide).
Below is the shelf. The Cover tab's covers (`Shelf::tall`) are a row of the
same kind: 2:3 pictures with their words beside them and a dashed tile of words
at the end, scrolled by the focus or the wheel; Y is the tile, and
`Kit::shelf_near` says which want pictures. Saves are one row of 4:3 pictures that scrolls to keep the
lit one near the middle. The picture grows from where the player came from
(`GameView::from`) as a `Scene` and goes back there on leaving; the words come
in from the right and the shelf from below; reduced motion shows it all in
place. LB and RB, and LT and RT, turn the shelf's tabs, clamped. The version is
a stepper however many releases there are (the one stepper outside 3 to 6
choices). Playing together is the side panel over it.

Headings are one face everywhere: Inter Bold in sentence case, 22 points in a
page's bar, 24 in the side panel (18 where a game's title would not fit) and 30
on the start page. Group headings are small capitals.

One other face, in two places only: a game's title in the Showcase view (and
where else it names the game large) and the header's plates are Saira Semi
Condensed Bold (`Face::Title`), upright, in sentence case. Everything else
stays Inter.

## The Marquee header

`kit/marquee.rs`, 64 points high: the logo, then a plate for each of
`marquee::PLACES` (Showcase, Library, Together, Settings) between LB and RB, and
at the right what is shown ("3 of 96") or who is hosting. The chosen plate is
lit; the logo's red bar runs along the foot and is bright under it. The
places stand side by side in `marquee::pane` and slide (`Shift`). At rest
only the chosen one is drawn: the ones beside show, taking no input, while a
slide is under way, and fade in and out with it. LB and RB go one place along
and stop at the ends.

Settings is the menu's own page, started below the header
(`Kit::set_below_header`): it has no heading of its own, its tabs are its
top row, LB and RB walk them and stop at the last, and LB on the first goes
back to the place before. B and Start close it, to where you came from.

## Showcase

The inside of the Showcase place is `kit/channel.rs`: the screen (372 points
of the 608 between header and hint bar, 4:3), the posters (260 and 200 points
high, turned 30 and 38 degrees), the light and the title block. Light is
added with egui's premultiplied blending (a colour with no alpha adds) from a
small eased copy of the picture (`glow.rs`), and lies beside the picture,
never over it. Text stands on the shade `pen::POOL`, which keeps the dimmest
text at 4.5:1 over white (tested). Every colour is named in `kit/pen.rs`.

## Together

`kit/together.rs` draws the Together place from `Together` (hosts, two
shelves, the focus): three parts of its own besides posters, the shelf's
heading line, the host card and the quiet line with its light. Sizes and the
rules are at the top of that file; the focus is the launcher's
(`launcher/together.rs`).

## Motion

One system, `kit/motion.rs`. A part never times anything itself.

| Pace | ms | Easing | Used for |
|---|---|---|---|
| `Quick` | 90 | linear | focus ring, key caps, colours; every fade under reduced motion |
| `Flick` | 120 | out | Showcase's row under presses closer than 260 ms |
| `Move` | 160 | out | tile growth, the end of a row's give, a version change, toasts, the pause panel |
| `Shift` | 240 | in and out | a section's slide, the rail, a wall re-flowing, a step between games, a page's fade |
| `Scene` | 420 | out | a picture growing into the game page, coming back from a game, start-up steps |
| `Launch` | 640 | in and out | the picture pushing to full screen on Play |

- A `motion::Value` is kept in the part's state. Each frame give it its
  target (`travel` for anything that moves or grows, `fade` for opacity and
  colour) and draw `drive(ctx)`. A new target goes on from where the value
  is; the same target again changes nothing.
- Input is never blocked by motion. Act on a press at once and let the
  picture follow.
- Under reduced motion (`motion::reduced(ctx)`) `travel` is there at once and
  `fade` takes `Quick`. A part that moves something by other means must ask.
- At the end of a row, `motion::Bump` gives 10 points and springs back.

Layout positions come from `kit/grid.rs`: row names, group headings and card
titles share one left edge, marks have their own column, every value ends on
one right edge, and a row's text sits on one baseline. Change a number there,
not in a part.

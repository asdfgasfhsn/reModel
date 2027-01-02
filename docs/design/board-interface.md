# One player, many boards

*A direction, agreed in outline. Only "What holds now" is built.*

**The goal.** reModel is one launcher and one project. Every board it runs has
the same functionality, through one code path, and adding a game or a board
does not mean wiring play time, menu sounds or the gun border again.

**The problem.** There are two players. `Play` (`crates/play/src/main.rs`) runs
Model 2 games and `m3::Session` (`m3.rs`, `m3/`) runs Model 3 sets. They share
libraries, but each calls them from its own code. A feature added to one is
missing from the other until somebody notices.

## What holds now

Rules for any change to the player:

1. **The logic goes in a file both boards use** (`gunborder.rs`, `sight.rs`,
   `playtime.rs`, `menusound.rs`); each player has only the few lines that
   call it.
2. **Ask about the set, not the board.** A page reads `View::entry()`, which is
   either board's set. `View::game` is a Model 2 game only, and a page that
   asks it leaves Model 3 out without a word.
3. **A difference is written down with its reason**, in the place that checks
   it:

| What | Where a difference is listed | What checks it |
|---|---|---|
| A setting's row | `MODEL2_SETTINGS`, `MODEL3_SETTINGS` (`pages/tests.rs`) | `both_boards_have_every_setting` builds the Game settings and Esc pages of every set of both boards and compares them |
| A row of Controls | `MODEL2_ROWS`, `MODEL3_ROWS` (`pages/controls/tests.rs`) | `both_boards_have_every_controls_row` compares the sets with the same sorts of control (a wheel, pedals, sticks, guns); the kit's limits and "every input has a row" run over both boards' sets |
| A key of the player's (Esc, F5 to F9, F11) | nowhere: there is one table, `shortcuts::of` | the compiler: each player answers every `Shortcut` |
| A command-line option | `MODEL2_ONLY`, `MODEL3_ONLY` (`args.rs`) | the parser refuses it with the reason |
| A menu action | `Session::act` (`m3/menu.rs`) names every one | the compiler: a new action does not build until it is answered |
| Anything else | the table in [play.md](../play.md), "On a Model 3 board" | nobody: it is kept by hand |

Not covered by a check: whether a row that is there does anything.

## Where it goes

- A board supplies its **core** (run a frame, take inputs, save, load, reset,
  say what it links with) and its **painter** (draw this picture there). It
  has no window, menu, settings or controllers of its own.
- The player owns all of those, once, and never lends them to a board.
- Every feature is one entry in a list, and every board answers each entry:
  yes, not for this set, not yet, or the hardware differs, with a reason. A
  test drives the feature on every board that says yes.
- A small **test board** with no ROMs says yes to everything, so the shared
  code always runs on a board that is neither of the real ones.

## In what order

Each step is worth having alone, and the work can stop after any of them.

1. **Footing.** Recorded hashes of inputs, pictures and sound on both boards to
   compare against; `main.rs` and `m3.rs` split into files by concern; the
   list of features, the interface's types and the test board.
2. **One area at a time, both boards together:** inputs, then saves, then the
   picture, then the thread that runs the board and link play.
3. **Close-out:** one menu, one photo mode, one performance overlay, and the
   second player deleted.

Not during a release candidate. The split of the two big files is done in one
go, straight after a release, because every other branch has to cross it.
Steps 2 and 3 are decided once step 1 is in and its cost is known.

## Adding a board, when this is done

Its core and painter, its list of sets, its answers to the feature list, and
one line registering it. The tests then name whatever it has not answered.

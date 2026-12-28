# reModel on a Steam Deck

**Untested on a Deck.** The steps below come from the player's own options
and Steam's Add a Non-Steam Game. Nobody has run them on a real Deck yet.
If a step is wrong or something doesn't work,
[open an issue](https://github.com/asdfgasfhsn/reModel/issues): Esc menu >
Settings > System > Report a problem saves a zip with the logs and system details to
attach (or attach `play.log`, under "Files" below).

The Deck runs the Linux AppImage from the
[releases](https://github.com/asdfgasfhsn/reModel/releases), the same build
as any Linux desktop. Each game can have its own entry in the Steam library,
and that entry boots straight into the game.

## 1. Install (Desktop Mode)

1. Download `remodel-<version>-linux-x86_64.AppImage` from the releases page
   and keep it somewhere it will stay, such as `~/Applications/`.
2. Make it executable: right-click, Properties, Permissions, "Is
   executable", or `chmod +x remodel-*.AppImage` in a terminal.
3. Put your ROM sets in `~/.local/share/remodel/roms/`, as MAME keeps them:
   `daytona.zip` or a `daytona/` folder. No game data is included
   ([roms.md](roms.md) lists the sets).
   - **ROMs on an SD card or elsewhere:** start the AppImage once and pick the
     folder on its start screen (**Choose a folder**; the card is under
     **Places**); it is remembered.
     `--rom DIR` in an entry's Launch Options also works.
   - **Everything beside the AppImage:** an empty `portable.txt` next to it
     makes reModel keep its files (ROMs in `data/roms/`, saves) in a `data/`
     folder there instead ([play.md](play.md), "Files").
4. Run the AppImage once from the file manager. The start screen should list
   your games. If none show, it says where it looked.

## 2. An entry for each game

In Steam (still in Desktop Mode):

1. Games, Add a Non-Steam Game to My Library, Browse, pick the AppImage,
   Add Selected Programs.
2. In the new entry's Properties, set **Launch Options** to
   `--game daytona --fullscreen --no-splash`, and rename the entry after the
   game.
3. Repeat for each game, adding the AppImage again each time.

The ID after `--game` is the set name from the
[README's games table](../README.md#games): `srallyc`, `vf2`, `hotd` and so
on. For a game with several versions (`manxtt` and `manxttc`), the set name
picks the version.

An entry with no Launch Options opens the start screen (the launcher) for
every game.

## 3. Playing (Game Mode)

| What | How |
|---|---|
| Play | the Deck's sticks, d-pad and buttons, as a gamepad |
| Open the menu (pauses) | Start and Select pressed together, or held together for half a second. The Steam button belongs to Steam, so the Guide button doesn't reach reModel |
| Quit back to Steam | **Back to games** in that menu, then B and **Quit**; or Steam's own Exit game. Either way the player writes the EEPROM (settings, records) and a resume state (Continue, in the launcher) before it ends |
| Go to the launcher | **Back to games**, the menu's last row |
| Remap | the menu's **Controls** page, per game |
| Photo mode | hold **View** (the Deck's Select) and press **Y** |
| Quick save, quick load | hold **View** and press **R1** (save) or **L1** (load) |
| Operator (test) menu | hold **View** and press **X** twice (it ends the game in progress), or **Test menu** under Game settings, Cabinet. d-pad down is next, A is choose, B is done; see [play.md](play.md), "Operator (test) menu" |
| Factory settings | the menu's **Settings**, More page, **Factory settings** (twice) |

View alone is still the game's (the coin on most games), when you let go of
it: the shortcuts above are never also a coin. The Deck's View is the pad's
Select, and Menu is Start. The table of shortcuts is in
[play.md](play.md), "Gamepad shortcuts".

Each game's pad layout is in [play.md](play.md) ("Keys"). The light-gun
games (The House of the Dead, Behind Enemy Lines) aim with a crosshair the
sticks move, so a mouse isn't needed.

Rumble is on in the games that have it ([play.md](play.md), "Rumble"). Under
Steam the pad reModel sees is usually Steam's virtual one (`Steam Virtual
Gamepad` in the log). Versions up to 0.23.0-rc2 refused it as having no force
feedback; later ones ask only for plain rumble. Not yet confirmed on a Deck:
if there is none, try **Test rumble** (Settings > Controls > Pad), then send
Help > Report a problem, whose `Pad` line says what the pad lists.

## Speed

Not measured on a Deck. On a desktop CPU every game runs above full speed with
the JITs, and the Model 2B games (`lastbrnx`, `fvipers`, `schamp`, `sfight`,
`gunblade`, `pltkids`, `zerogun`, `von`, ...) are the heaviest. If a game
stutters, turn off run-ahead and smooth motion under the menu's **Speed and
latency**.

## Files

Settings, EEPROMs, save states and the log are in `~/.local/share/remodel/`.
`play.log` is the last session's output; Help > Report a problem puts it in
the zip for a bug report.

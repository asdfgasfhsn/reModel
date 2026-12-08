reModel @VERSION@ (@TARGET@)
===========================

remodel-play runs Sega Model 2 arcade games in a window: the game's own
code on an emulated board, drawn on the GPU, with both sound boards live.
Supported so far: Top Skater (topskatr), Sega Ski Super G (skisuprg),
Sega Touring Car Championship (stcc), Sega Water Ski (segawski),
Wave Runner (waverunr), Over Rev (overrev), Super GT 24h (sgt24h), The
House of the Dead (hotd), Behind Enemy Lines (bel), Dynamite Baseball
'97 (dynabb97), Dead or Alive (doa), Indianapolis 500 (indy500),
Fighting Vipers (fvipers), Sonic Championship (schamp) and its
Japanese release Sonic The Fighters (sfight), Virtua Striker (vstriker), Last Bronx (lastbrnx), Sega Rally Championship
(srallyc), Virtua Fighter 2 (vf2), Daytona USA (daytona), Virtua Cop
(vcop), Desert Tank (desert), Virtua Cop 2 (vcop2), Sky Target
(skytargt), Manx TT Superbike (manxtt, manxttc), Motor Raid
(motoraid), Gunblade NY (gunblade), Dynamite Cop (dynamcop), Zero Gunner (zerogun), Pilot Kids (pltkids), Rail Chase 2 (rchase2) and Cyber Troopers Virtual-On (von).
This build runs the game code on its interpreter and JIT (no recompiled
game code is included).

Bring your own ROMs
-------------------
No game data is included. Put the sets as MAME keeps them, topskatr.zip or
a topskatr/ folder (likewise skisuprg, stcc, segawski, waverunr,
overrev, sgt24h, hotd, bel, dynabb97, doa, indy500, fvipers, schamp,
vstriker, lastbrnx, srallyc, vf2, daytona, vcop, desert, vcop2, skytargt, manxtt, manxttc, motoraid, gunblade, dynamcop, zerogun, pltkids, rchase2, von), in
the ROM folder, roms in the data folder (see Files):

    Linux     ~/.local/share/remodel/roms ($XDG_DATA_HOME/remodel/roms)
    macOS     ~/Library/Application Support/remodel/roms
    Windows   %APPDATA%\remodel\roms

or start the player: with no supported set found, its start screen says
where it looked, and another folder can be typed in there (Scan).
`remodel-play --rom DIR` sets the folder from the command line.

    ./remodel-play            the start screen: choose a game (arrows or
                              d-pad, Enter or A plays, Tab or Y settings)
    ./remodel-play --game ID  straight into a game
    ./remodel-play --help     all options

Starting one game
-----------------
--game ID skips the start screen and boots that game; ID is the set
name in brackets above (daytona, srallyc, vf2, ...). Add --fullscreen to
start fullscreen and --no-splash to leave out the logo. --rom DIR names
the ROM folder, if it isn't the one above or the one chosen last.

    Linux (AppImage)  ./remodel-<version>-linux-x86_64.AppImage --game daytona
    Linux (archive)   ./remodel-play --game daytona
    Windows           remodel-play.exe --game daytona
    macOS             open -a reModel --args --game daytona

A shortcut, menu entry or front-end entry for one game is that command.
On a Steam Deck, in Desktop Mode: Steam, Games, Add a Non-Steam Game to
My Library, Browse to the AppImage (chmod +x it first), Add Selected
Programs. Then in the new entry's Properties, set Launch Options to
--game daytona --fullscreen and rename it after the game. Add the
AppImage once for each game you want its own entry for. The Deck's
controls drive the game; Start and Select pressed together open the
menu (Esc on a keyboard). A game started with --game has Quit reModel
in that menu, which saves and goes back to Steam; Back to games below it
opens the start screen instead.

Keys
----
Top Skater:
    C, Enter     coin, start
    arrows       steer (Down slides)
    Z, X         jump front, jump tail
    Q, E         select

Sega Ski Super G (two coins a credit):
    C            coin
    Enter or A   blue panel button (starts a game; left choice)
    S, D         red, green panel buttons (middle, right choice)
    arrows       Left/Right turn the skis, Up/Down push (unconfirmed)
    Q, E, W      select left, right, decide

Sega Touring Car Championship:
    C, Enter     coin, start
    arrows       Left/Right steer, Up gas, Down brake
    A, Z         shift up, shift down (manual gearbox: hold brake while
                 choosing the car)
    V, B         view buttons

Sega Water Ski (two coins a credit):
    C            coin
    Enter or S   set (starts a game, confirms)
    W, X         select up, down
    arrows       Left/Right slide (steer)
    Q, E         pitch left, right (unconfirmed)

Wave Runner (three coins a credit):
    C, Enter     coin, start
    arrows       Left/Right steer, Up throttle (Z too; it also picks
                 the course)
    V            view
    A, D         lean the body (roll; no effect seen yet)

Over Rev:
    C, Enter     coin, start
    arrows       Left/Right steer, Up gas (it also confirms on the
                 menus), Down brake
    A, Z         shift up, shift down (manual gearbox: pick MT with the
                 wheel on the gear select screen)
    V            view (chase, cockpit, bumper)

Super GT 24h (Model 2B: below full speed in races without recompiled code):
    C, Enter     coin, start
    arrows       Left/Right steer, Up gas (it also confirms on the
                 menus), Down brake
    A, Z         shift up, shift down (manual gearbox: pick MT with the
                 wheel on the gear select screen)
    V            view

The House of the Dead (two coins a credit; light gun):
    mouse        aim; left button fires, right button reloads (or
                 fire off the picture)
    C            coin
    Enter, 2     start player 1, player 2
    Space, R     fire, reload

Behind Enemy Lines (mounted guns):
    mouse        aim; left button fires, right button fires a missile
    C            coin
    Enter, 2     start player 1, player 2
    Space, X     fire, missile

Dead or Alive (Model 2B: below full speed on this build):
    C, Enter     coin, start (2 starts player 2)
    arrows       stick (picks the character)
    Z, X, V      hold, punch (it also confirms), kick

Indianapolis 500 (Model 2B: below full speed on this build; two coins
a credit):
    C, Enter     coin, start
    arrows       Left/Right steer, Up gas (it also confirms on the
                 menus), Down brake
    A, Z         shift up, shift down (manual gearbox: pick MT with the
                 wheel on the transmission screen)
    V, B         view in, view out

All games:
    Esc          menu (pauses): save slots, sound mix, display, back to
                 the games
    F5, F9       quick save, quick load
    F11          fullscreen

Gamepads work too; the one used last drives the game. Top Skater: left
stick steers, right trigger or B slides, A / X jump, Start, Back coins,
shoulders select. Ski Super G: left stick turns, triggers push, X / B / A
are the blue / red / green buttons (Start is blue too), Back coins,
shoulders and Y select and decide. Touring Car: left stick steers, right
and left triggers are gas and brake, shoulders (or B / X) shift up and
down, Y / A are the view buttons. Water Ski: left stick or d-pad
left/right slides, Start or A is set, d-pad up/down select, shoulders
pitch. Wave Runner: left stick steers, right
trigger or A is the throttle, right stick leans, Y is view. Over Rev:
left stick steers, right and left triggers are gas and brake, shoulders
(or B / X) shift up and down, Y is view; Super GT 24h the same, and
Indianapolis 500 too, with A the second view button. House of the
Dead: either stick moves a crosshair (player 2's once the mouse has
moved over the window), right trigger or A fires, left trigger or B
reloads. Behind Enemy Lines: the same, with the left trigger or B firing
a missile. Dead or Alive: d-pad is the stick, X / A / B hold, punch
and kick.

Files
-----
Settings, EEPROMs, save states and the session log go in the data folder:
~/.local/share/remodel on Linux ($XDG_DATA_HOME/remodel),
~/Library/Application Support/remodel on macOS, %APPDATA%\remodel on
Windows:

    play-settings.txt           settings, as key = value lines
    <set>/eeprom.bin            the game's EEPROM (settings, records)
    <set>/saves/*.save          save states (quick, slot1 ... slot4)
    play.log                    what the last session printed (play.prev.log
                                the one before): send it with a bug report

Needs a GPU with Vulkan, Metal (macOS) or Direct3D 12 (Windows) drivers
and a sound device.

On macOS, drag reModel to Applications. On Linux the AppImage runs as
it is (chmod +x it first); this archive's remodel-play is the same
player.

The builds aren't signed with a developer certificate. On macOS, the
first time reModel won't open ("can't be verified"): System Settings,
Privacy & Security, Open Anyway; or clear the download's quarantine:

    xattr -dr com.apple.quarantine /Applications/reModel.app

On Windows, SmartScreen may ask: More info, then Run anyway.

Licence
-------
reModel is MIT licensed (LICENSE). THIRD-PARTY-NOTICES.txt lists the
crates built into remodel-play and their licences. Game software and data
remain the property of their respective owners.

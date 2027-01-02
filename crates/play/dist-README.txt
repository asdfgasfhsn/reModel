reModel @VERSION@ (@TARGET@)
===========================

remodel-play runs Sega Model 2 and Model 3 arcade games in a window: the game's own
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
Model 3: Virtua Fighter 3 (vf3a), Scud Race (scud), Sega Rally 2
(srally2), Daytona USA 2 (daytona2), Le Mans 24 (lemans24),
Harley-Davidson & L.A. Riders (harley), Virtua Striker 2 (vs2), Fighting
Vipers 2 (fvipers2), Sega Bass Fishing (bass), The Lost World
(lostwsga), Star Wars Trilogy (swtrilgy), Emergency Call Ambulance
(eca), The Ocean Hunter (oceanhun) and Ski Champ (skichamp), each with
its versions; more are listed with Settings > System > Show
experimental games.
This build runs the game code on its interpreter and JIT (no recompiled
game code is included).

Bring your own ROMs
-------------------
No game data is included. Put the sets as MAME keeps them, topskatr.zip, topskatr.7z or
a topskatr/ folder (likewise skisuprg, stcc, segawski, waverunr,
overrev, sgt24h, hotd, bel, dynabb97, doa, indy500, fvipers, schamp,
sfight, vstriker, lastbrnx, srallyc, vf2, daytona, vcop, desert, vcop2, skytargt, manxtt, manxttc, motoraid, gunblade, dynamcop, zerogun, pltkids, rchase2, von), in
the ROM folder, roms in the data folder (see Files):

    Linux     ~/.local/share/remodel/roms ($XDG_DATA_HOME/remodel/roms)
    macOS     ~/Library/Application Support/remodel/roms
    Windows   %APPDATA%\remodel\roms

or start the player: with no supported set found, its start screen asks
where your games are (Choose folder), by pad, keyboard or mouse.
`remodel-play --rom DIR` sets the folder from the command line.
Model 3 sets (vf3a.zip, scud.zip, ...) go in the same folder, or in a
model3/ folder inside it; merged and split zips both work.

    ./remodel-play            the start screen: choose a game (arrows or
                              d-pad, Enter or A opens, Tab or the pad's
                              menu button settings)
    ./remodel-play --game ID  straight into a game
    ./remodel-play --help     all options

Portable mode
-------------
Create an empty file named portable.txt next to remodel-play.exe (next to
the .AppImage on Linux, next to reModel.app on macOS) and reModel keeps
everything in a data folder named data beside it: settings, saves, the
ROM folder (data/roms), photos, logs. Without the file it uses the
folders above. The graphics driver's own shader cache stays where the
driver puts it.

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
To leave, open the menu (Esc, or Start and Select together on a pad)
and choose its last row. For a Steam Deck, a Steam entry per game:
https://github.com/asdfgasfhsn/reModel/blob/main/docs/steam-deck.md

Picture too bright or too dark
------------------------------
Esc, then the Picture page: its Light rows adjust the finished picture
for the screen you play on. Brightness (-5 to 5), Gamma (0.80 to 1.40;
higher darkens the mid-tones) and Black level (As the game, Deeper, Deepest:
for screens that show the game's black as grey). A strip of grey steps
shows the effect while a row is chosen. Set in System settings they apply
to every game; from a game's menu, to that game. For one run:
--brightness N, --gamma X, --black-level 0|32|64.

Operator (test) menu
--------------------
The cabinet's test menu: coins, difficulty, free play, records. Choose
Test menu on the Cabinet page of Game settings, or press Select + X twice on a pad, or
press F2 (the cabinet's Test switch) in the attract screens. A bar along
the bottom says how to move in it: on a pad d-pad down is Next, A is
Choose, B is Done; on the keyboard F1 (Service), F2 (Test), Esc. What is
changed there is kept between sessions. Leave the gun calibration, link
and cabinet settings alone: a changed link setting can stop a game
starting on its own. Factory settings (on the same page; it asks
first) puts a game's settings and records back to how it left the
factory and restarts it; save slots and controls are kept.
More: https://github.com/asdfgasfhsn/reModel/blob/main/docs/play.md#operator-test-menu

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

Super GT 24h:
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

Dead or Alive:
    C, Enter     coin, start (2 starts player 2)
    arrows       stick (picks the character)
    Z, X, V      hold, punch (it also confirms), kick

Indianapolis 500 (two coins a credit):
    C, Enter     coin, start
    arrows       Left/Right steer, Up gas (it also confirms on the
                 menus), Down brake
    A, Z         shift up, shift down (manual gearbox: pick MT with the
                 wheel on the transmission screen)
    V, B         view in, view out

All games:
    Esc          menu (pauses): save slots, sound mix, picture,
                 display, back to the games
    F1           service (cabinet switch)
    F2           test: opens the game's operator menu from the attract
                 screens
    F5, F9       quick save, quick load
    F8           photo mode
    F11          fullscreen

Gamepad shortcuts: hold Select (Back, View) and press a second button.
Select alone is still the game's (the coin).
    Select + Start   menu (Start and Select together also open it)
    Select + Y       photo mode
    Select + R1      quick save
    Select + L1      quick load
    Select + X       operator menu (press twice: it ends the game in
                     progress)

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
Windows (or data beside the player in portable mode):

    play-settings.txt           settings, as key = value lines
    <set>/eeprom.bin            the game's EEPROM (settings, records)
    <set>/io-settings.bin       operator-menu settings for daytona and
                                desert (kept on the I/O board)
    <set>/sram.bin              backup RAM: operator-menu settings for
                                vcop, vcop2, vf2, fvipers, schamp, sfight,
                                vstriker, von and sgt24h
    <set>/saves/*.save          save states (quick, slot1 ... slot4)
    play.log                    what the last session printed (play.prev.log
                                the one before): send it with a bug report

If something hangs or crashes, choose Help, Report a problem in the Esc menu
(from the launcher: Settings, System, Report a problem). It saves one zip to
attach to a report at https://github.com/asdfgasfhsn/reModel/issues.
If the player can't get that far, attach play.log and play.prev.log.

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
crates and fonts built into remodel-play and their licences. Game software and data
remain the property of their respective owners.

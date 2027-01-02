# Changelog
reModel uses [semantic versioning](https://semver.org/). Before 1.0 a minor
version marks a milestone (new games, boards or features) and a patch
version a fix. Saved formats (save states, the settings file, texture
packs) and the documented `make` targets and CLI may still change between
minor versions; 1.0 comes when they are stable. Versions up to 0.6.0 were
tagged after the fact on the commit that reached each milestone.

Cutting a release: add a `## x.y.z (date): title` section here (the tag's
message is its text), set `version` in the root `Cargo.toml`, commit, then
`make release-tag VERSION=x.y.z`, which checks the tree, runs `make check`,
`make release` and `make bench-all` against `tools/expected-hashes.txt`, and
creates the annotated tag `vx.y.z` without pushing. Details in
[docs/usage.md](docs/usage.md), "Versions and releases".

## 0.33.3-rc3 (2027-01-02): Sega Model 3

The first release candidate for 0.33.3 (there is no rc1 or rc2). Some of the Model 3 games have been played by hand, on Linux; the rest have only been checked by script. None has been tried on Windows or a Mac yet.

### Sega Model 3

reModel now plays Sega Model 3 games, on both the first and the later Model 3 boards, in the same launcher, menus and settings as the Model 2 games.

- **Fourteen games:** Virtua Fighter 3, Scud Race, Sega Rally 2, Daytona USA 2, Le Mans 24, Harley-Davidson & L.A. Riders, Virtua Striker 2, Fighting Vipers 2, Sega Bass Fishing, The Lost World, Star Wars Trilogy, Emergency Call Ambulance, The Ocean Hunter and Ski Champ, with their versions (Virtua Striker 2 '99, Get Bass, Daytona USA 2 Power Edition and more).
- **Where the zips go:** in your ROM folder, or a `model3/` folder inside it. Zips or 7z files, merged or split, and a missing chip or parent is named when you press Play.
- **Link play for the racers:** Scud Race and Daytona USA 2 race up to 8 cabinets; Sega Rally 2, Le Mans 24, Harley-Davidson and Ski Champ up to 4. On one split screen or over your network (Ski Champ on one screen only), from Play together, as with the Model 2 racers. Linked games are on free play unless you turn that off in Game settings > Cabinet.
- **The same keys as the Model 2 racers:** A and Z change gear, V, B, N and M are the views, and Q, W, E, R and X are the gear lever's places in Scud Race, Daytona USA 2 and Sega Rally 2.
- **Cabinet settings** in each game's own words: difficulty, laps, coins and credits, free play and the rest from its test menu.
- **Widescreen** from 4:3 to 32:9, with the HUD moved to the edges in Scud Race, Sega Rally 2, Daytona USA 2, Le Mans 24 and Fighting Vipers 2.
- **Sides that belong there.** Virtua Fighter 3's skies go on past the edges as the artists painted them, and pages drawn for a 4:3 screen have black beside them.
- **Rumble** on a pad for hits and crashes in the racers, Dirt Devils, Harley-Davidson and Magical Truck Adventure, and for Sega Bass Fishing's rod, Star Wars Trilogy's lever and The Ocean Hunter's guns.
- **Wheel force previews** for Scud Race, Daytona USA 2, Le Mans 24, Sega Rally 2, Dirt Devils and Emergency Call Ambulance, with the same test, stop key and Strength as the Model 2 games.
- **Named wheels, pedals and H-shifters** work as they do for Model 2: set a device up once and every racer reads it, with analog pedals.
- **Light guns** aim with the mouse or a pad's sticks in The Lost World and The Ocean Hunter (and L.A. Machineguns, one of the experimental games), with the same crosshair settings and **Stick aim** (move the crosshair, or point it) as the Model 2 gun games. **Gun border** works there too, for camera guns such as the Sinden; it hasn't been tried with one.
- **Most of what the Model 2 games have:** cheats, save states and quick resume, run-ahead, smooth motion, photo mode, record and replay (`--record`, `--replay`), picture styles and screen filters, bezels whose lights follow the game, live previews in the launcher, and posters in both looks.
- **In RecompLauncher**, each of the fourteen games has its own tile beside the Model 2 games.
- **Five experimental games** (Dirt Devils, L.A. Machineguns, SpikeOut, Virtual-On Oratorio Tangram and Magical Truck Adventure) are shown only with Settings > System > **Show experimental games** on. None is finished: pictures are missing or wrong, and Virtual-On goes no further than its logo after a coin.

Known issues:

- Ski Champ can't be linked over a network yet, only on one screen.
- Model 3 games have no texture packs.
- On a 21:9 screen a few pages show where the game's own artwork ends: the corners of Sega Bass Fishing's SEGA logo, the sides of The Ocean Hunter's painted story, and a road number beside Harley-Davidson's map.
- Steering wheel force feedback in Model 3 games hasn't been tried on a real wheel. It's off until you turn it on for a game, under **Settings > Controls > Wheel force > Previews**; start at 20 to 25% Strength.
- Every one of the fourteen has been run by script from a coin to the end of a game; please tell us how they play by hand.
- One dump of Magical Truck Adventure's `epr-21433.18` (CRC `60aa9d76`) is bad: reModel warns and plays it, but its HOW TO PLAY demonstration is black ([docs/roms.md](docs/roms.md#model-3)).

### Speed

- **Fewer stutters when a game gives your graphics card little to do.** A card with little work lowers its own clock, then takes up to a second to speed up again when a busy scene starts. While you play, reModel now gives a separate graphics card a small, steady amount of extra work. On an RTX 2080 Super that costs 10 to 20 W. To turn it off, start reModel with `REMODEL_GPU_WARM=0` set.

- **Speed has its own page in a game's settings,** with **Exact arcade speed**, **In-between frames** and **Variable refresh** together. On a display faster than 60 Hz, a new install asks once whether it's a G-Sync or FreeSync one.

### Library

- **Filter** picks which boards' games are shown, and a game you only have other versions of has one card.

### Fixes

- **Report a problem** includes the game's newest performance log from an earlier run. Before, it only found the log of the run you were in.
- **No crash on a display that reports a refresh rate of 0 Hz,** as some virtual ones do.

## 0.31.2 (2027-01-02): wheel force in five more games

- **Wheel force previews** for five more games: Sega Touring Car Championship, Daytona USA, Sega Rally Championship, Super GT 24h and OverRev. Each is off until you turn it on under **Wheel force > Previews**. One player has tried all five on a real wheel, and they feel much like Indy 500. Start at 20 to 25% Strength and go up until you feel it. (#25)
- **Wheel force no longer fades out while you're just driving fast.** The safety check for a wheel that's the wrong way round mistook quick turns, and holding the wheel hard over, for one. If the direction test saw your wheel move, the force now fades only when the wheel runs to the very end of its turn, and it always comes back. On other wheels it stays off only after two such runs within 20 seconds. (#25)

Read [docs/wheel-force.md](https://github.com/asdfgasfhsn/reModel/blob/main/docs/wheel-force.md) before your first try, because a powered wheel can hurt your hands.

## 0.31.1 (2027-01-01): crosshairs, and wheel force in Indy 500

- **Crosshair settings** for light gun games: turn it off, set its size, and give each player a colour. Pause and choose **Tune the picture**, or look for **Crosshair** in the game's settings. The mouse now aims with the same crosshair. (#58)
- **Force feedback on a steering wheel**, in Indy 500, on Windows and Linux. It's experimental and off until you turn it on. It works with Logitech's G29, G27, G25, Driving Force GT and Driving Force Pro. Read [docs/wheel-force.md](https://github.com/asdfgasfhsn/reModel/blob/main/docs/wheel-force.md) before your first try, because a powered wheel can hurt your hands. (#25)
- **Easier wheel set-up** for driving games: many wheels, pedals and shifters are recognised by name, and a guided set-up takes you through the rest.
- **Pressing Enter (A) on a game in the launcher always starts it from the beginning.** To pick up where you left off, open the game's page and choose **Continue**, or press C (Y) for the last game you played.

Wheel force has been tried on one real wheel, a G29 on Windows. There's none yet for direct drive wheels, the G920 or the G923.

## 0.31.0 (2026-12-31): who plays, and light guns

- **You're player 1 with whatever you pick up.** On your own, the mouse, keyboard and every controller all play player 1, and the one you last used is in charge.
- **A new Players page** for playing together. Each player joins in turn, and you can swap players, take one out, or keep a setup for next time. It's in the pause menu and on every game's page.
- **A lost controller pauses the game** when players are set. Turn it back on, use another, or play on without that player.
- **Stick aim**, for light guns that show up as a gamepad: set it to **Points** and the crosshair goes where the gun points. (#58)
- **Gun border**, a white border round the picture for camera guns such as the Sinden. (#59)
- With a PlayStation controller, button hints show its own symbols.

Players and the rumble controller chosen in earlier versions aren't carried over, so set them again on the Players page. Both light gun settings are off unless you turn them on. Two guns together and the Gun border haven't been tried on real hardware yet, so please tell us how they go.

## 0.31.0-rc2 (2026-12-31): who plays

A test build of the new Players page, with the light gun options from rc1 and the sound fixes from 0.30.2.

- **You're player 1 with whatever you pick up.** On your own, the mouse, keyboard and every controller all play player 1, and the one you last used is in charge. Nothing makes you player 2 unless you ask for it.
- **A new Players page** for playing together. Each player joins in turn: hold both shoulder buttons on a controller, fire a light gun, or press Space or click for the keyboard and mouse. You can swap players, take one out, and keep a setup for one kind of game or for every game.
- **Players is easy to find:** it's in the pause menu and on every game's page, and Play together opens it for two player cabinets.
- **A lost controller pauses the game** when players are set. Turn it back on, take its place with another, or play on without that player.
- A new controller is named when you connect it, and a game that starts with players set says who plays.
- With a PlayStation controller, button hints show Cross, Circle, Square and Triangle, L1 R1, L2 R2 and Options.

Players and the rumble controller chosen in earlier versions aren't carried over, so set them again on the Players page. A button press no longer joins a split screen game; join on the Players page.

One light gun with a stick has been tried with **Stick aim** and points well (#58). Not tried yet: two guns together, a camera gun with the border, two identical controllers over Bluetooth on a Mac, and set players in a network game.

## 0.31.0-rc1 (2026-12-30): light guns

A test build for light guns, with the changes since 0.30.1. Both new settings are off unless you turn them on. Neither has been tried with a real gun yet.

- **Stick aim:** for a light gun that shows up as a gamepad. Set it to **Points** and the crosshair goes where the stick points, with no dead zone. (#58)
- **Gun border:** a white border round the picture with black outside it, for camera guns such as the Sinden. You can change its width and brightness. (#59)
- The crosshair no longer sits in the middle of the light gun games when a controller is only plugged in.
- Two controllers seated on the Players screen each get their own numbered crosshair in Virtua Cop, Virtua Cop 2 and The House of the Dead.

## 0.30.2 (2026-12-31): missing sound in Virtua Cop, Daytona USA and Manx TT

- Virtua Cop now has sound in stage 2. It used to go completely silent there, and could stay silent until you restarted the game. (#60)
- Daytona USA has its missing music: the Expert race and finish, and the name entry screen on every course.
- Manx TT Superbike (deluxe) has the sounds it was missing: your bike's engine, and hitting or scraping the walls.

These sounds were on chips that reModel wasn't reading. A check of every game's chips found no others like them. Saves from 0.30.1 still load; a Virtua Cop save made after the sound had gone stays silent until you restart the game.

## 0.30.1 (2026-12-30): bezels on taller screens

- In windows taller than 16:9, such as a MacBook's, bezels now stand on the bottom edge with the glow above them, and the reModel and driving cabinets are drawn bigger there.
- Bezel makers: a new `trim = N` line in a frame's text file lets that many art pixels run off each side in a tall window, and `remodel bezel check` checks it.

## 0.30.0 (2026-12-30): a new launcher

reModel has a new launcher, with a page for every game and settings you can find your way around. Several games also fill a wide screen better, and there are new and redrawn bezels. These are the changes since 0.26.5.

The new launcher has been used by hand on Linux and Mac. The Windows files pass the automatic tests, but nobody has sat down with them yet.

**The launcher**

- **Showcase** shows one game at a time, its preview running, with the other games' posters either side. Left and right change the game, up and down its version, and A goes on from where you were.
- **The Library** shows every game at once, with filters by kind. A new library opens here; after that the launcher opens on the view you left it on.
- **Each game has a page** (X): continue or play from the start, version, playing together, settings, and tabs for saves with their pictures, controls, facts and covers.
- **Together** lists the games hosted on your network, the ones you can host, and the ones two can play on this screen.
- LB and RB (Q and E) go between Showcase, Library, Together and Settings. The old carousel and grid are gone.
- **Two looks**: the usual one, with its moving horizon, and **Three inks**, printed flat in cream, red and navy with its own posters, bezels and controller drawings (Settings > System > Launcher look).
- **New posters** for every game, and a drawing of its kind of cabinet.
- **Your own covers**: the Cover tab on a game's page takes one of your pictures or photos, with or without the title.
- **Full screen by default** on a new install; F11 leaves it (Ctrl+Cmd+F on a Mac). An existing settings file keeps what it says.
- **Start-up is covered** by the game's picture instead of the board's test screens. Settings > System > Start-up screens shows them again.
- Quiet menu sounds and menu motion, each with its own setting. Last played and play time are kept on your computer only.
- **A game starts from its file**: `remodel-play roms/daytona.zip`, as many front ends do it.

**Settings**

- **Settings and Game settings are two places.** Settings is for reModel and this machine; Game settings, on a game's page or in the pause menu, is for that game alone. A game follows Settings until you change something there, and X hands it back. "Save for..." is gone.
- **Picture style shows what it does**, with a close-up of one of your games: the arcade original on the left, the style on the right.
- **Game settings shows the game running** beside the picture and sound rows.
- **Cabinet settings** for 31 games, without the arcade's test menu: difficulty, race length or rounds, lives, country, free play and more, as each game has them.
- **Trigger flash**, for Virtua Cop, Virtua Cop 2 and The House of the Dead: Off leaves out the white frame on each shot. Only the picture changes. It is on unless you change it (#20).
- **A tidier pause menu.** **Help** has Report a problem, the game's controls and the version. **Quit** closes reModel from a game, however you started it, and keeps your place. Reset game is now **Start the game over**, in Game settings > Cabinet.
- **Factory settings says what it erases**: the records, the settings, your place and your play time.

**Wide screens**

- **Behind Enemy Lines fills a wide screen with its own cockpit.** The metal border the game draws round its picture carries on to both sides, in the game's own pixels. **Side panels** in its Game settings turns it off.
- **Top Skater's title, course select and how-to screens** go on to the sides, which were black. "Total Score" stays with its number on the result screen (#57).
- **Sonic Championship and Sonic the Fighters**: the wipe between matches closes from the screen's sides, and its text no longer jumps about.
- **Photo mode without the HUD** also leaves out Daytona USA's map and radar, and the gauge needles of Sega Rally and Over Rev.

**First start**

- **A new install asks how you want the picture**: clean or like an arcade monitor, with or without a bezel, and which screen shape, with one of your games running behind the questions. You can skip it, and change any of it later in Settings, Picture. Nobody who already has reModel is asked, and neither is a game started from another launcher.
- **RecompLauncher** has the same three choices on its settings page.
- The settings file records which version made it and which last wrote it, to help with problem reports.

**Bezels**

- **Every game has a bezel.** The 17 games that had none beside a wide picture get a new one: **reModel**, a midnight blue cabinet with light tubes, or **Sunburst**, a cream one with stickers and a running light, in the Three inks look. The game's picture is smaller for it: turn Bezel off in Settings to fill the screen as before. Behind Enemy Lines keeps its own border.
- **Four more to pick for any game**: Summit, Zap, Candy and Thunder. All six light up when you play and react to hits where the game reports them. Watch them while a game waits for a coin.
- **The racing and Top Skater bezels are redrawn**, with solid posts and clean edges. The racing one's light strips brighten with speed, and Top Skater's floodlights light the ramps under them.
- **Bezels look solid**: the light from the screen stays round the screen and takes the colour of what it falls on. In your own bezels, `light_mask` says which parts take the light (docs/bezels-reference.md).
- **Bezel lights react to the game in 30 more versions**, such as Top Skater (USA and Japan), the older Virtua Fighter 2s and Daytona USA Turbo.

**Playing together**

- **The Players screen is laid out like the seats.** Whoever opens Play together is player 1, on the left. LB and RB swap the sides.
- **Your network name is yours to choose**, also in the lobby while you host. It is "Player" until you change it, no longer your computer account's name; one already saved is kept.
- **Joining works with a controller alone**: names and addresses can be typed on an on-screen keyboard.
- **You can join more hosts**: the list takes your other games and versions. One you can't join is listed with the reason. Both machines need the same version of reModel.

**Controllers**

- **Two controllers of one model are remembered**: a game that uses them differently, such as Virtual-On with two sticks, asks which is which once, not at every start (#42). Tested with simulated controllers only.
- **A binding or stick set-up changed in Game settings is that game's alone.** Settings > Controls sets a whole kind of cabinet.
- **With two or more pads you can choose which one rumbles** in a one-player game (Game settings > Players, over the paused game).

**Fixes**

- **Wheel force: turning the wheel back and forth by hand no longer halves the force**, and a force stopped for a swinging wheel comes back when you turn it. Not yet tried on a real wheel (#25).
- Starting a game from the beginning no longer loses where you were: the old place stays in Saves as "Before that". A full disk no longer costs it either.
- Continue is greyed when a game's files are missing or damaged, and your place is kept.
- Starting a preview no longer freezes the launcher, and Continue and Play start sooner after one.
- F9 over the pause menu loads the quick save and goes on playing.
- Very tall and very wide windows no longer break the launcher. The smallest window is 854x480.

**Release files**

- The third-party notices list the font the poster titles are set in.
- The packaged README names the menu rows as they are, puts Virtua Cop's operator settings in the file that holds them, and no longer calls three games slow.

## 0.30.0-rc3 (2026-12-30): a bezel for every game, and a first start

The third release candidate for 0.30.0. These are the changes since rc2. As before, it has been played by hand on Linux only; the Windows and Mac files pass the automatic tests.

**Bezels**

- **Every game has a bezel.** The 17 that had none beside a wide picture get the new **reModel** cabinet, midnight blue with a light tube each side of the screen. It lights up as you play and widens with the picture. The game's picture is smaller for it: turn Bezel off in Settings, or in a game's settings, to fill the screen as before. Behind Enemy Lines keeps its own border. The old flat side art is gone.
- **Sunburst** is the same for the Three inks look: a cream cabinet with stickers and a row of bulbs, where a light runs while the game waits. Games with their own bezel now keep it in Three inks too, in place of the flat printed ones.
- **Summit**, a steel upright with mountains and amber lamps, and **Zap**, a navy one with lightning stickers, are two more for any game. Pick any of them under Bezel, in either look.
- The picture no longer covers the round corners of the Virtua Fighter 2 and light-gun bezels.
- For bezel makers: `after MS` works with `pulse`, so a row of lamps can run ([reference](docs/bezels-reference.md)).

**First start**

- **A new install says what reModel adds to the games, and asks how you want them to look**: clean or with a CRT filter, with or without a bezel, and which screen shape. One of your games runs behind the questions, and you can pick another. It can be skipped, and all of it can be changed later in Settings, Picture. Starting a game directly asks nothing, and an existing install is never asked.
- The settings file records the version that made it and the version that last wrote it.

**Launcher**

- **Picture style shows what it does.** It is now a row like the others, with a close-up of one of your games beside it: the arcade original on the left, the style you are on at the right. The five cards are gone, and Custom is listed only once Fine tuning has made one.
- **Seven games' previews open on a better moment**, not on a title, a table or an empty room: Dynamite Cop, Motor Raid, Pilot Kids, Sky Target, Top Skater, Virtual-On and Virtua Striker. Each is made again once, the first time you select it.
- **Together shows every game hosted on your network.** One you can't join, because that machine has another version of reModel or you don't have the game, is listed with the reason; before, the page said nobody was hosting. It also finds hosts on networks that block mDNS, as Join a network game does.

**Other launchers**

- **A game starts from its file**: `remodel-play roms/daytona.zip`, as many front ends do it. Your own ROM folder stays as it is.
- **RecompLauncher's settings page has Picture, Bezel and Screen shape**, and each game is listed as opening straight into the game. It shows Full screen as the default for a new install, which it is since rc1.

## 0.30.0-rc2 (2026-12-29): wide screens and bezels

The second release candidate for 0.30.0. These are the changes since rc1. As with rc1, it has been played by hand on Linux only; the Windows and Mac files pass the automatic tests.

**Wide screens**

- **Behind Enemy Lines fills a wide screen with its own cockpit.** The metal border the game draws round its picture now carries on to both sides, in the game's own pixels, so CRT filters cover it too. **Side panels** in its Game settings turns it off, which leaves a 4:3 picture.
- **Top Skater's title, course select and how-to screens fill a wide screen.** Their white pages and the course names' bars go on to the sides, which were black, and INSERT COIN(S) slides the whole way across.
- **Sonic Championship's wipe between matches fills a wide screen.** The black and white panels close from the screen's sides, with the text staying where it is until they cover it; both used to jump about. The NEXT MATCH card goes on to the sides too. The same goes for Sonic the Fighters.
- **Top Skater in a wide picture**: "Total Score" stays with its number on the result screen, and no line of the scene shows beside the staff roll (#57).
- **Photo mode without the HUD** leaves out Daytona USA's map and radar, and the gauge needles of Sega Rally and Over Rev.

**Bezels**

- **Two new bezels for any game**: Candy, a cream sit-down cabinet, and Thunder, a black upright with lightning down its sides. Candy has an instruction card, an ashtray and a few old stickers under the screen; Thunder has two coin slots. Both light up when you play, on tubes that take a moment to catch, and react to hits where the game reports them. Watch them while a game waits for a coin. Both widen with a 16:9 picture. Pick them under Bezel in a game's settings, or in Settings for every game; Auto keeps to what it used before.
- **The racing and Top Skater bezels are redrawn**, with solid posts and frames in place of the lattices, clean edges, and light strips that brighten with speed on the racing one. Their lights have the shape of their lenses and are dark when off. Top Skater's floodlights light the ramps under them.
- **Bezels look solid**: the light from the screen stays round the screen and takes the colour of what it falls on, so a black cabinet stays black beside a blue sky. Candy's stripes and Thunder's bolts glow with their side of the picture. The racing and Top Skater bezels had see-through metal, now solid, with the sky behind them still lit by the game. In your own bezels, `light_mask` says which parts take the light (docs/bezels-reference.md).
- **Bezel lights react to the game in 30 more versions of the games**, such as Top Skater (USA and Japan), the older Virtua Fighter 2s and Daytona USA Turbo. Before, only each title's main version had them, and the others' lights followed your controls alone. The five versions still without are the ones that don't play yet.

**Network games**

- **Your name can be changed in the lobby** when you host a network game. Those who have joined see the new name.
- **Joining a network game works with a controller alone**: the address can be typed on the on-screen keyboard, and the list takes hosts of your other games and versions too.
- A game's Play together now offers a host playing another version of it that you have; joining switches to that version.

**Controllers**

- **Two controllers of one model are remembered**: a game that uses them differently, such as Virtual-On with two sticks, asks which is which once, not at every start (#42). Tested with simulated controllers only.
- Two identical gamepads both keep their seats between starts.

**Launcher**

- **Change controls** on a game's page opens Controls. In the pause menu, Settings opens Controls when it says a controller is to be set up.
- Y on a game's page continues that game, whatever you played last. F9 over the pause menu loads the quick save and goes on playing.
- Back from a title's main version, the launcher shows that version again.
- Leaving a split-screen game no longer says your place is kept: it can't be continued from the launcher.

## 0.30.0-rc1 (2026-12-28): a new launcher

A release candidate, for trying out before 0.30.0. These are the changes since 0.26.5. The new launcher has been used by hand on Linux only; the Windows and Mac files pass the automatic tests, but nobody has sat down with them yet.

**The launcher**

- **Showcase** shows one game at a time, its preview running, with the other games' posters either side. Left and right change the game, up and down its version, A goes on from where you were.
- **The Library** shows every game at once, with filters by kind. A new library opens here; after that the launcher opens on the view you left it on.
- **Each game has a page** (X): continue or play from the start, version, playing together, settings, and tabs for saves with their pictures, controls, facts and covers.
- **Together** lists the games hosted on your network, the ones you can host, and the ones two can play on this screen.
- LB and RB (Q and E) go between Showcase, Library, Together and Settings. The old carousel and grid are gone.
- **Two looks**: the usual one, with its moving horizon, and **Three inks**, printed flat in cream, red and navy with its own posters, bezels and controller drawings (Settings > System > Launcher look).
- **New posters** for every game, and a drawing of each game's kind of cabinet.
- **Your own covers**: a game's page has a **Cover** tab. Choose one of your pictures or photos, whether it carries the title, and how it fits.
- **Full screen by default** on a new install; F11 leaves it (Ctrl+Cmd+F on a Mac). An existing settings file keeps what it says.
- **Start-up is covered** by the game's picture instead of the board's test screens. Settings > System > Start-up screens shows them again.
- Quiet menu sounds and menu motion, each with its own setting. Last played and play time are kept on your computer only.
- The screens for choosing your games folder match the rest.

**Settings**

- **Settings and Game settings are two places.** Settings is for reModel and this machine; Game settings, on a game's page or in the pause menu, is for that game alone. A game follows Settings until you change something there, and X hands it back. "Save for..." is gone.
- **Game settings shows the game running** beside the picture and sound rows, as your screen would show it.
- **Cabinet settings** for 31 games, without the arcade's test menu: difficulty, race length or rounds, lives, country, free play and more, as each game has them.
- **Trigger flash**, for Virtua Cop, Virtua Cop 2 and The House of the Dead: Off leaves out the white frame on each shot. Only the picture changes. It is on unless you change it (#20).
- **A binding or stick set-up changed in Game settings is that game's alone.** Settings > Controls sets a whole kind of cabinet.
- **A shorter pause menu.** Reset game is now **Start the game over**, in Game settings > Cabinet; Report a problem is in Settings > System.

**Playing together**

- **The Players screen is laid out like the seats**, and whoever opens Play together is player 1, on the left. LB and RB swap the sides.
- **With two or more pads you can choose which one rumbles** in a one-player game (Game settings > Players, over the paused game).
- **An on-screen keyboard** for typing your name with a pad. Your name is "Player" until you change it, no longer your computer account's; one already saved is kept.
- A host with a long name in non-Latin letters or emoji now shows in the list of network games.

**Fixes**

- **Wheel force: turning the wheel back and forth by hand no longer halves the force**, and a force stopped for a swinging wheel comes back when you turn it. Not yet tried on a real wheel (#25).
- Starting a game from the beginning no longer loses where you were: the old place stays in Saves as "Before that". A full disk no longer costs it either.
- Continue is greyed when a game's files are missing or damaged, and your place is kept.
- Starting a preview no longer freezes the launcher, and Continue and Play start sooner after one.
- Very tall and very wide windows no longer break the launcher. The smallest window is 854x480.

## 0.26.5 (2026-12-27): a hidden window no longer keeps a Mac busy

- **On a Mac, reModel no longer uses a whole processor core while its window is hidden** behind another app or minimised. It affected the launcher, the pause menu and a running game. Measured on an M3 Max, of one core: the launcher and the pause menu went from over 100% to about 2%, and a game from about 115% to about 30% behind another app and about 60% minimised. The game keeps its speed.
- Known and not fixed: with the Mac's display asleep, a game or the pause menu left open can still use more than a core. Quit reModel before you leave the Mac.

## 0.26.4 (2026-12-27): a save that can't be loaded no longer costs you your place

- **Starting a game from a save that can't be loaded now starts nothing and changes nothing.** You go back to the launcher with the reason on screen. Before, the game started from the beginning, and leaving it replaced **Continue** with those few seconds, without a backup. It could happen with a Model 2A game's save from before 0.26.0, or a damaged file.

## 0.26.3 (2026-12-27): a wheel test that ends with force on

- **Wheel force test: finding the two directions now passes it**, with force on and F10 to stop it. Choosing another stop key or button comes after, and is optional. A push that hardly moved the wheel is followed by a stronger one, and the stop-key step pushes at the strength that moved it (it was 15%, under one G29's friction) for ten seconds at most (#25).
- **Wheel force: weak kicks start where your wheel begins to move.** The test notes the strongest push that left the wheel still and the weakest that moved it, and the game's kicks then run from the still one (20% at most) up to your Strength, never over it. A wheel that moved at the first push is unchanged. Run the test again to get it (#25).
- **Wheel force on Windows: centring starts stronger**, up to 15% of the wheel's full strength (it was under 4%), and reaches it some way off the centre instead of only at the end of the wheel's turn. Run the test again to get it, or raise **Centring** on the Wheel force page (#25).
- **A stiff wheel starts stronger.** A wheel the first, 15% push did not move starts at Strength 40% instead of 30%, or 50% if it needed 35%, and the test says so. A Strength you set yourself is kept (#25).
- **Wheel force test, smaller things**: focus stays off **Turn it off**, so one press too many no longer undoes the test; the first step is whole on a small window; the answer buttons are grey until there is a push to answer (#25).
- **If reModel crashes mid-push on Windows**, the push should end within a third of a second: every force is started for 300 ms only, and Microsoft documents that it then stops. Not tried on a real wheel, so keep a hand near the plug. We had said the push might stay on until the power was cut (#25).
- `play.log` says in each game whether wheel force is on, what it waits for, and when the first force was sent (#25).

## 0.26.2 (2026-12-26): free play no longer stops Virtua Fighter 2

- **Virtua Fighter 2 on free play**: setting FREE PLAY in the game's operator menu no longer stops the game, then or at later boots. The game divides by zero there and its own handler carries on, as on the board. This covers all four versions of the game. Fighting Vipers, Sonic Championship, Sonic the Fighters and Sega Touring Car Championship also carry on if they ever divide by zero, and `play.log` says when a game does; any other game stops with the fault, as before.

## 0.26.1 (2026-12-26): stronger wheel force, and less memory

**Tried on one real wheel so far:** a Logitech G29 on Windows 10 moved in the earlier, weaker test. The new strengths, and force in a race, have not been tried on any wheel. Keep your thumbs outside the spokes and a hand near the plug: if reModel crashes while the wheel is pushing, the push may stay on until the power is cut (#25).

- **Wheel force: the test no longer stays too weak to feel.** "I felt nothing" is one of the answer buttons; reModel says when it saw the wheel not move, the wheel's own buttons step up after one repeat, and a wheel that never moves ends with what to check. A push that could not be sent is repeated instead of asked about, and Go on waits for the wheel to open (#25).
- **A passed wheel force test now leaves force on**, however its last step is left, unless you choose "Turn it off" or stop it. The pause menu shows whether the wheel has force and why not (#25).
- **Wheel force is stronger**: the test pushes at 15, 25 and 35% (was 10, 15 and 20), "Try it" at the chosen strength up to 35%, and Windows now starts at 30% strength (60% at most, was 30%) with 15% centring. A wheel that passed the test on an earlier release keeps its strength: raise it on the Wheel force page (#25).
- `play.log` now has the whole wheel test: each push, what was sent and seen to move, each answer and the result (#25).
- Wheel force test: "Go on" pressed while the wheel is still opening is no longer lost, and which way the wheel went is asked only once the push has ended (#25).
- **Browsing games no longer uses more and more memory**: a preview's memory, its compiled code included, is given back when it goes. On Linux, going through every game four times ended at 2.7 GB in 0.25.0.
- **Link play on one screen runs smoother on CPUs with performance and efficiency cores**: each machine past the first now keeps one thread for the whole session instead of a new one every frame, which the system mostly put on a slow efficiency core. Two linked machines on a hybrid CPU (6 performance, 8 efficiency cores): `daytona` 1.28 to 0.92 ms a frame for the link step, `srallyc` 0.76 to 0.58, `sgt24h` 1.68 to 1.54; the games play the same, frame for frame (docs/play.md, "What link play costs").

## 0.26.0 (2026-12-26): a truer speed for the Model 2A games

- **The Model 2A games run at a slower, truer speed.** The main processor used to be too fast in these games: Sega Rally Championship, Virtua Fighter 2, Virtua Cop 2, Manx TT, Motor Raid, Sky Target, Dynamite Cop / Dynamite Deka 2, and the Model 2A versions of Dead or Alive, Zero Gunner and Pilot Kids. In Sega Rally you now catch the second opponent at about 16 to 18 seconds instead of 8, closer to the arcade (#36). Busy scenes may slow down, and the timing of sounds can differ slightly.
- **Save states made in those games before this version no longer load**, and neither do recordings of them. reModel says so; start the game again and make a new save. Every other game's saves and recordings work as before.
- Known: in Sega Rally you still catch the first opponent too early, at about 5 seconds instead of 8 to 9.

## 0.25.0 (2026-12-26): picture settings over the game

**Not tried yet:** the new picture settings on a real Windows PC, two arcade sticks, and wheel force on a real wheel. The automatic tests pass. If you have any of these, a report helps (#42, #25).

- **Picture settings over the game**: the pause menu's **Picture** row (in place of Picture style) and **Tune over the game**, first on Settings > Picture, open a dock along the bottom with tabs Look, Light, Shape, Frame and Rendering. Left and right go from setting to setting and up and down change it (up for more), stopping at the ends; a hint bar says what every button does. Pressing Y on a single settings row no longer opens it; the search does, on the setting found.
- **Compare from anywhere in the dock**: tap LT or RT (PageUp, PageDown) to turn it on or off, hold to move the divider. View (Ctrl+Z) takes the last change back, and after several changes **Save for…** can save them all at once.
- **Photo mode** has the same dock: the grid is a setting on its Frame tab, and LB and RB stop at the first and last tab. On a keyboard there, comma and full stop go from setting to setting and PageUp and PageDown change it.
- **New names**: Glow is now **Bloom**, Lighting is **Shading** and Screen glow is **CRT glow**; the search still finds the old names. Render resolution lists the screen's shares before the board's multiples.
- **Two arcade sticks for Virtual-On** (#42): sticks that each show up as a gamepad can be set up as the two levers in the menu (Settings > Controls > Twin sticks > Set up two sticks), with no text file. Swap the two and Reset are on the same page. Tested with simulated gamepads only: nobody here has tried it with real sticks.
- **Steering wheel force feedback, experimental** (#25): `indy500` on Linux, the Steam Deck and Windows. You feel the walls and the centring. Turn it on in Settings > Controls > **Wheel force**: a short test (answered by keys, mouse or gamepad, and by turning the wheel except on Windows) finds the direction, lets you choose a stop key or wheel button, and sets the strength. F10 and your stop button stop it at once; the pause menu turns it on again. It is off unless you turn it on; only the G29, G27, G25, DFGT, DFP and older Logitech wheels get force (not the G920 or G923 yet, nor direct drive or unknown wheels); F10 is no longer a key a game can be given, and **nobody has tried it on a real wheel**. **The Windows side has never even run**: it is built and tested only against a stand-in, sends at most 30% of the wheel's strength (60% on Linux), starts at 5% strength with centring off, and wants a G29's switch at PS4 (PS3 on Linux). Not on macOS. See docs/play.md, "Wheel force".
- **Fewer pauses and jumps while tuning**: Smooth modern no longer freezes the picture, turning the frame back on no longer flashes the built-in art, the screen filters are ready before you pick one, and with Shimmer reduction on a paused picture now settles instead of shimmering.

## 0.25.0-rc1 (2026-12-26)

The release candidate of 0.25.0, with the same program: only the version and these notes changed.

## 0.24.0 (2026-12-25): screen filters

**Not tried yet:** the filters on a real Windows PC. The automatic tests pass there, but nobody on the project has looked at the picture. If something looks wrong, please use Report a problem.

**The CRT picture style is gone; Arcade CRT replaces it and looks different.** A game set to CRT becomes Sharp with Arcade CRT, and a strength set for the old look is dropped. `--crt N` still works and means `--shader arcade-crt`.

- **Screen filter** is its own row under Picture style (Settings > Picture) and works with any style: **Arcade CRT** (a slot mask on a curved tube), **Studio CRT** (fine stripes on a flat tube), **Lines only** and **Game pixels** (the game's own 496 x 384 grid as square pixels). Y on the row opens Scanlines, Mask, Curve and Screen glow, kept for each filter. Off is the default.
- Scanlines follow the game's lines where the picture is about 1,150 rows tall or more; on smaller screens every other row is darker instead, evenly down the screen. In a light-gun game the curve is held flat, so the gun aims where the picture shows.
- A filter that is too slow for the machine is turned off for that run, and a message says so. This needs a graphics driver that can time its work.
- **Wide views of `doa` and `lastbrnx`** (#57): the sky at the sides is the stage's own, without the hard joins beside the 4:3 frame. The endings were not looked at.
- The bar shown over a game's own test menu now says to choose EXIT to save your changes (#25). The games only keep a changed setting, such as the difficulty, when you leave the menu that way.
- On a Mac, choosing the ROM folder no longer brings up macOS's question about network volumes unless you open one, and its question about finding devices on your local network now says why: reModel looks for link play games hosted there.
- On Windows: importing a RetroArch overlay works when its settings file gives a full path (`C:\...`), and games are no longer checked again because the folder's path was written with other slashes.
- Link play: one network packet that is too large no longer holds up the ones behind it on Windows. A Mac and a PC now calculate alike where a game's sum has no valid result, which could make linked games drift apart; it was seen only in `skytargt`, which has no link play.
- Guide: **Swap the two** (for two controllers of one model) is on the Controls page, not in the pause menu.
- Known: Arcade CRT's scanlines stay straight where the picture curves, and Lines only is weaker on a 1440-row screen than on a 1080-row one. In Sega Rally you still catch the first opponents earlier than on the arcade (#36).

## 0.24.0-rc2 (2026-12-25)

The changes since 0.24.0-rc1, found by trying it on a Mac and by the first full test run on Windows. The light at the corners and the new wording on the Mac have not been looked at on a Mac yet.

- The bar shown over a game's own test menu now says to choose EXIT to save your changes (#25). The games only keep a changed setting, such as the difficulty, when you leave the menu that way.
- On a Mac, choosing the ROM folder no longer brings up macOS's question about network volumes unless you open one.
- On a Mac, macOS's question about finding devices on your local network now says why: reModel looks for link play games hosted there.
- On Windows: importing a RetroArch overlay works when its settings file gives a full path (`C:\...`), and games are no longer checked again because the folder's path was written with other slashes. In link play, one network packet that is too large no longer holds up the ones behind it.
- With a curved CRT filter and a lit bezel, the frame's light no longer goes dark at the corners: it is taken from the picture, not from the black outside the curve.

## 0.24.0-rc1 (2026-12-24): screen filters

A release candidate, for trying out before 0.24.0. These are the changes since 0.23.0. The filters were tried on Linux; the Windows and Mac files are built, but nobody has looked at the filters there yet.

- **Screen filter** is its own row under Picture style (Settings > Picture) and works with any style: **Arcade CRT** (a slot mask on a curved tube), **Studio CRT** (fine stripes on a flat tube), **Lines only** and **Game pixels** (the game's own 496 x 384 grid as square pixels). Y on the row opens Scanlines, Mask, Curve and Screen glow, kept for each filter. Off is the default.
- **The CRT picture style is gone; Arcade CRT replaces it and looks different.** A game set to CRT becomes Sharp with Arcade CRT, and a strength set for the old look is dropped. `--crt N` still works and means `--shader arcade-crt`.
- Scanlines follow the game's lines where the picture is about 1,150 rows tall or more; on smaller screens every other row is darker instead, evenly down the screen. In a light-gun game the curve is held flat, so the gun aims where the picture shows.
- A filter that is too slow for the machine is turned off for that run, and a message says so. This needs a graphics driver that can time its work.
- Known: Arcade CRT's scanlines stay straight where the picture curves, and Lines only is weaker on a 1440-row screen than on a 1080-row one.
- **Wide views of `doa` and `lastbrnx`** (#57): the sky at the sides is the stage's own, without the hard joins beside the 4:3 frame. The endings were not looked at.
- Link play between a Mac and a PC: both now calculate alike where a game's sum has no valid result, which could make linked games drift apart. It was seen only in `skytargt`, which has no link play.
- Guide: **Swap the two** (for two controllers of one model) is on the Controls page, not in the pause menu.

## 0.23.0 (2026-12-24): settings on one screen, controller set-up and rumble

**Wheels, pedals, shifters and other controllers without a gamepad's layout have to be set up again** (Settings > Controls, **Set up**). Until 0.22 they were read as if they were gamepads, so a pedal could arrive as a trigger or not at all. Gamepads work as before.

**Not tried yet:** real steering wheels, pedals and arcade sticks (only made-up devices and recorded input), and rumble on a Steam Deck. The Windows files are built, but nobody on the project has run them. If something is wrong there, please use Report a problem.

This lists what is new since 0.22.0; the sections for 0.23.0-rc2 and rc3 have the details. The program is the same as 0.23.0-rc3.

- **Settings are one full screen** with sections along the top, the most used rows first and the focused row explained beside the list. "/" finds a setting, by its old name too. **Save for...** keeps a setting for this game, its kind of game or every game, and can be undone.
- **The Esc menu is a panel at the side of the paused game**, with Picture style, Volume and pictures of the save slots. **Quit reModel** is its last row in every game.
- **Tuning over the game**: Y (T on the keyboard) on a picture, shape or frame setting opens it in a dock, with the game in full view.
- **Controls** (#39, #42, #55): wheels, pedals, shifters, sticks and other devices are read by their own axes and buttons and set up step by step, once for every game of the same kind. The page shows your device with the game's actions on it, and **Try the pad** shows what it sends. Two sticks that show up as gamepads can each drive a lever of `von`, for now by a text file (docs/play.md, "One particular gamepad").
- **Rumble in ten games, on by default for gamepads** (#25; Settings > Controls > Pad > Rumble): `daytona`, `srallyc`, `indy500`, `stcc`, `overrev`, `sgt24h`, `waverunr`, `rchase2`, `motoraid` and `desert`. Crashes, touches and hits are felt, and in most driving games grass. Tried with a DualShock 4 on Linux; macOS has none. Force feedback on wheels is not in yet.
- Linux: controllers that offer only plain rumble now rumble, which should include Steam's virtual pad on a Steam Deck or with Steam Input.
- **Choosing the ROM folder**: a start without games asks where they are and opens a list of folders. A slow search shows how far it is and can be stopped.
- **Mac: quitting with Cmd+Q, from the Dock or by logging out keeps your place** for Continue and the game's own saved memory, such as high scores. In 0.22.0 both were lost.
- **Pictures wider than 4:3** (#57): needles, map markers and other parts stay with their dials, messages and tables are no longer pulled apart, the sides of menus are black, and sliding text crosses the whole picture. Still open: joins in the sky of `doa` and `lastbrnx`, `dynabb97`'s ticker and `stcc`'s help line, and places where a game's own scenery ends.
- Sega Rally: the windows of the stone building at the Desert start no longer flicker (#56).
- `daytona` and `desert`: **Next view**, on Y (G on the keyboard), steps through the views with one button.
- The five fighting games with three buttons share one arcade stick order: guard, punch, kick.
- Frames: the light-gun frame widens with the picture, and the live effects of `rchase2`, `gunblade` and `zerogun` no longer stop after a continue.
- `remodel-play --gun-dump` records what light guns and mice send (#22), for a report. Guns themselves work as before.

## 0.23.0-rc3 (2026-12-24): choosing the ROM folder, rumble in four more games, and quitting on a Mac

A release candidate, for trying out before 0.23.0. What is new since 0.22.0 is listed under 0.23.0-rc2; these are the changes since that one.

- **Mac: quitting with Cmd+Q, from the Dock or by logging out keeps your place** for Continue and the game's own saved memory, such as high scores. Before, 0.22.0 included, both were lost.
- **Choosing the ROM folder**: a start without games asks where they are and opens a list of folders, with a pad, keyboard or mouse. It says which folders look like they hold games; a path can still be typed. The three folders in Settings > System use the same list.
- The search for games no longer holds the window up. If it takes more than a moment (a slow or network drive) it shows how far it is, and can be stopped.
- **Rumble in four more games** (#25): `waverunr` (hits, landings, sand and ramps), `rchase2` (damage, and the cart's jolts), `motoraid` (walls and other bikes) and `desert` (each hit, a heavy one harder). How strong each is, is reModel's choice, not yet tried on a pad.
- `overrev`: the pad no longer rumbles for crashes in the attract demos.
- Linux: controllers that offer only plain rumble now rumble, which should include Steam's virtual pad on a Steam Deck or with Steam Input (not yet confirmed on a Deck). The log and Report a problem say which force feedback effects a pad lists (#25).
- Wide views with the HUD at the edges: a line of text that slides across the screen (`daytona`'s ROLLING START banner, lines in `schamp`, `topskatr` and `srallyc`) is no longer cut off where the 4:3 screen ended. `dynabb97`'s ticker and `stcc`'s help line still are.
- Frames: the live effects of `rchase2`, `gunblade` and `zerogun` no longer stop after a continue, and those of `desert` work from the start of a mission, not only once the tank has moved.
- The place kept for Continue is written beside the old one first, so a write that is cut short leaves the earlier one.
- The hint bar shows which button undoes a save or a removal, while it can be undone.
- Report a problem: descriptions are no longer cut off, and the button hints fit what is selected.
- System settings and the start screen count games the same way, and the start screen offers Continue only when there is something to continue.
- Clearer words for Black level and Screen shape; the README in the download is up to date.

## 0.23.0-rc2 (2026-12-24): settings on one screen, controller set-up and rumble

This is a release candidate, for trying out before 0.23.0, and the first one with files to download. Changes to the menus are still to come.

**Wheels, pedals, shifters and other controllers without a gamepad's layout have to be set up again** (Settings > Controls, **Set up**). Until 0.22 they were read as if they were gamepads, so a pedal could arrive as a trigger or not at all. Gamepads work as before.

- **Settings are one full screen**, with sections along the top: Picture, Screen, Controls, Sound, Speed and input lag, then Game (in a game) or System (from the launcher). Each has the rows that apply, most used first, with the focused row explained beside the list; Picture shows the running game there. The old Display, Picture, Advanced, Motion, Sound, More, Folders, Controls and Steering pages are gone, and every setting they had is in the new sections. "/" finds a setting by its name or by the name it had before.
- **Save for...** (X, or S on the keyboard) keeps a setting for this game, for games of its kind (all driving games, say) or for every game, and shows what each has now. **Undo** (View while the message shows, or Ctrl+Z) takes the last such save back. A picture style saved for more games brings each game that style's own in-between frames and run-ahead, and the message says in how many games those changed.
- **The Esc menu is a panel at the side of the paused game.** Picture style and Volume change right there. Save slots show a picture of each save; choosing one offers Load and Save. Operator menu is now under Settings > Game, and the players' seats under Settings > Controls.
- **Quit reModel** is the last row of the Esc menu in every game, and asks first. B or Esc on the launcher's first page asks the same; the row in System settings is gone.
- **Tuning over the game**: Y (T on the keyboard) on a picture, shape or frame setting opens it in a dock along the bottom, with the game in full view. **Compare** is there too, and under Picture style. Photo mode uses the same dock: "Take photo" replaces the red shutter button.
- **Controls** (#39, #55): wheels, pedals, shifters, sticks and other devices are read by their own axes and buttons and set up step by step. The player says when a device still needs it, and the Esc menu and the launcher count those that wait. A set-up is kept for every game of the same kind, so a wheel set up once drives every driving game; the ride-on games (skis, boards) have no steps and are bound row by row. The page shows your pad, keyboard, wheel, light gun, twin sticks or arcade stick with the game's actions on it. Two devices of one model are told apart by asking. Tried with made-up devices and recorded input, not yet with real wheels or sticks.
- **Try the pad** (on the Pad tab; **Try the device** for a wheel or stick) shows what a controller sends while the menu keeps still. Hold B, or press Esc, to end.
- `daytona` and `desert`: **Next view**, on Y (G on the keyboard), steps through the views with one button. The single view buttons can still be bound; View 1 is no longer on the pad unless you bound it yourself.
- Arcade stick order in the fighting games: guard (hold, barrier), punch, kick for `vf2`, `fvipers`, `doa`, `lastbrnx` and `schamp`, so one set-up fits all five. The order is reModel's choice, not confirmed from a cabinet.
- The Rumble page says which pad rumbles, or why none does.
- The settings files keep your comments, unknown lines and hand edits when the player writes them. New files: `devices.txt` (what is known of each controller) and `controls/kind-<kind>.txt` (bindings for a kind of game).
- For contributors: menu pages are made from a fixed kit of layouts and rows (docs/ui-kit.md, `make kit-gallery`, `make kit-check`); `tools/headless-pointer` sends a mouse to a player on `tools/headless-sway`.
- **Pictures wider than 4:3** (#57), with the HUD at the edges unless said otherwise. Checked at 16:9, 21:9 and 32:9; the 4:3 picture is unchanged in every game.
  - Needles, bars, map markers and ammo cylinders drawn as 3D parts now stay with their dials, labels and maps in `motoraid`, `von`, `desert`, `waverunr`, `sgt24h`, `skisuprg`, `dynamcop`, `manxtt`, `vcop` and `vcop2`.
  - Clocks, messages ("RING OUT", "TIME IS UP", "INSERT COIN(S)") and ranking tables are no longer pulled apart, and select screens keep their labels on their panels.
  - The sides of menus and titles are black where they were bright blue or white (`daytona`, `desert`, `bel`, `vf2`, `schamp`, `motoraid`). Black bars, fades, title cards, dimming and the red flash of a hit reach the edges. Both also with HUD position on Centred.
  - Text that a game slides across the screen (`daytona`'s ROLLING START banner, `topskatr`'s CREDIT, the rankings in `srallyc`) crosses the wide picture without jumping from side to side. Still open: `skytargt`'s ranking comes in smoothly but jumps once as it leaves, a few such jumps remain in other games, a slow line in `dynabb97` drifts the wrong way for a second, and very wide lines are cut inside the edges on their way.
  - Still open: hard joins in the sky of `doa` and `lastbrnx`, and places where a game's own scenery ends.
- Model 2A games: polygons at almost the same depth are drawn in one steady order, so the windows of the stone building at Sega Rally's Desert start no longer flicker (#56), nor does a railing in Virtua Cop 2. The rule fits what the games show; the board's own is not confirmed. Other boards are unchanged.
- **Rumble in six driving games, on by default for gamepads** (#25; Settings > Controls > Pad > Rumble turns it off, or sets the strength). Tried with one pad, a DualShock 4 on Linux; macOS has none.
  - Walls and other cars are felt in `daytona`, `srallyc`, `indy500`, `stcc`, `overrev` and `sgt24h`, light touches too, and hard crashes more in all but `indy500`. Where a game does not send a touch to the cabinet's wheel, it is read from the game's memory; the game itself runs as before.
  - Grass rumbles lightly while a wheel is on it, more with speed, in all of those but `overrev`; in `daytona` kerbs do too.
  - Steering and the plain road are silent: `stcc` and `srallyc` no longer buzz through corners. A long scrape along a wall in `indy500` and `sgt24h` goes down after a second; crashes keep their full strength.
  - Hits are stronger and last longer than in 0.22, since a light one was hardly felt, and Auto strength is now 100%. The motors stop when no game frame has run for 150 ms (a network game that waits, a hidden window) and when a state is loaded.
  - If you had turned rumble on in 0.22 and off again, turn it off once more: the older version did not save "off", as that was the default.
  - Of the other revisions, `srallycb`, `srallyp` and `overrevb` do the same; the rest play only what the game sends its wheel. Other games have no rumble yet.
- `remodel-play --gun-dump` records what light guns and mice send (#22) and writes it to `gun-dump.txt` in the data folder, for a report. Device paths, addresses and your user name are left out. Steps, also for Windows: docs/play.md. Guns themselves work as before.
- Built-in frames: the light-gun frame widens with the picture, up to 16:9; the driving frame's checker strip keeps whole squares at every width; the frame lighting no longer has a step where a side panel meets the wall.
- Your own frames: a sign above the frame (`marquee`) no longer makes the picture smaller to fit. It is drawn only where the frame leaves the height free, so a 16:9 frame on a 16:9 display with Screen shape on Fill the screen, which showed its sign in 0.22.0, no longer does. `remodel bezel check` says when a sign is drawn. A strip with two repeating (`tile`) spans is cut only at its two ends.

## 0.23.0-rc1 (2026-12-24): tagged, never published

Its macOS package could not be built, so it has no files. Its changes are listed under 0.23.0-rc2, which adds the packaging fix and the gentler scrape in `sgt24h`.

## 0.22.0 (2026-12-23): bezels

**Games with a built-in frame now draw a smaller picture inside it by default.** Top Skater, Rail Chase 2, Virtua Fighter 2, the driving cabinets and the light-gun games are the ones that have one. At 1920x1080, 0.21.4 filled the window with the picture; 0.22.0 draws it at about 1038x778 inside the frame (1001x751 for light-gun games). Set **Frame** to Off to have the full-window picture back.

Bezels are artwork round the game's picture, lit by it and driven by the game. Guide: docs/bezels.md; details: docs/bezels-reference.md and docs/bezel-art.md.

- **Screen shape** (4:3, 16:9, Fill the screen) replaces Aspect. It is first on Settings, Display and in the Picture page's Shape and frame group (Screen shape, Frame, Edge glow, Frame lighting). The key (`wide`) and flag (`--aspect`) are the same. 16:9 (`wide = 16:9`, `--aspect 16:9`) is new: on a wider window the picture stays at 16:9, centred, and the sides are treated as beside a 4:3 picture. With a frame in use the frame follows the shape chosen; on a 16:9 display Fill the screen is a 4:3 picture in the built-in frames. Where what is drawn differs from the row, the Picture page says why under it, and Settings, Display adds it to the row's help.
- Five built-in frames, with nothing to install: one each for Top Skater, Rail Chase 2 and Virtua Fighter 2, one for every driving cabinet and one for every light-gun game. They are original artwork with lamps that follow the game's signals and buttons. For driving and light-gun games they replace the per-game side strips. About 1.3 MB added to the binary.
- Your own frames (issue #27): PNG or WebP with a see-through window, in `<data>/bezels/`. Auto looks for your file first, by game, cabinet kind (`kind-driving`, `kind-gun`, ...), board revision, board family and `default`, then for a built-in frame by the same names, then draws the side strips. The Frame row lists your files, then the built-in frames as `built-in: NAME`. A `.txt` beside a frame can give the window, lamps, bindings and pictures. Covers in `<data>/covers/` replace the launcher's posters. Frames are drawn for a game played alone or over the network, not in same-screen link play, launcher previews or photo mode.
- **Frame fit** (Advanced, Frame group): Follow picture (the default), As made, Plain frame, No frame when wide. Follow picture widens the frame's window to the picture's shape, keeping the art at one scale: the side pieces move apart and the width comes from the plain spans the `.txt` marks with `extend` lines, folded or tiled. A frame without them is drawn as made, round a picture of its window's shape. Frames are not stretched. An old `bezel_wide = stretch` or `--bezel-wide stretch` means Follow picture.
- **Side fill** (Advanced, Frame group): Auto, Dark, Glow, Wings, for the space beside the frame on a very wide display. A frame can bring side panels (`wing`) and a sign above (`marquee`).
- **Edge glow** (Auto, On, Off): the game's picture carried outwards as light behind any frame. Auto draws what the frame's `.txt` asks for (speed lines, a spill).
- **Frame lighting** (Auto, Off, Subtle, Cabinet, Showroom): the frame is lit by the picture, within the flash limit. Auto is the frame's own level (Cabinet for the built-in frames), else Subtle. This includes the side strips, which are now lit by default and put a faint shadow at the edge of the picture; `lighting = off` (`--lighting off`) gives the plain strips of 0.21.x. On a slow GPU set Edge glow and Frame lighting to Off, or Frame to Off.
- Settings keys `bezel`, `bezel_frame`, `bezel_wide`, `bezel_fill`, `edge_glow` and `lighting`, with flags `--bezel`, `--bezel-wide`, `--bezel-fill`, `--edge-glow` and `--lighting`. They can be kept for a board family, a board revision, a kind of cabinet or one game.
- A frame's `.txt` can add layers, up to 32 lamps, up to 16 pictures (`image`) and up to 128 bindings from the game's signals and the controls to them. This format is version 1 and experimental, and may change.
- Binds take the game's signals: `bind = TARGET SIGNAL [in_lo in_hi out_lo out_hi] [smooth MS] [attack MS] [release MS] [decay MS] [pulse HZ] [add] [sub]`, a list of targets (`bind = fl1,fl2,fl3 ...`), 128 binds a frame. Signals are named once for every game and read through a board-neutral port, for display only: emulation and state hashes do not move. A table can carry a play gate: while it is closed (attract, between games) the `game.*` signals are absent, so a frame follows the controls and lamps instead of the demo; lamps are never gated.
  - What the game tables provide (docs/bezels-reference.md, "Signals by game", which a test keeps true): `game.speed` for 10 games (Daytona USA, Sega Rally, Sega Touring Car, Super GT 24h, Over Rev, Manx TT, Motor Raid, Wave Runner, Ski Super G, Top Skater); `game.time_left` for 9 and `game.time_low` for 7 of the racing and sports games; `game.wipeout` for Top Skater; `game.position` for Daytona USA and Sega Rally; `game.lives`, `game.ammo` for Virtua Cop, Virtua Cop 2 and The House of the Dead (lives also for Gunblade NY and Pilot Kids); `game.health` for the fighting games, Desert Tank, Sky Target, Dynamite Cop, Rail Chase 2 and Virtual-On; `game.wins` for the five fighting games; a play gate (`game.playing`, per player where the game has one) for 30 games; and the lamps `lamp.view1` to `lamp.view4` and `lamp.leader` for Daytona USA. Only `game.rpm`, `game.gear` and `game.lap` (and `game.last_life`) are named and filled by no game yet.
  - Events, derived from two samples of a game's levels, in the games where each was seen to fire: `event.wipeout`, `event.checkpoint`, `event.overtake`, `event.overtaken`, `event.hit.pN`, `event.life_lost.pN`, `event.shot.pN`, `event.round_win.pN` (`event.lap` waits for a lap table). They start afresh after a state is loaded, so a load fires none.
  - The player's buttons are signals too, each only in the games that have it: `input.start2`, `input.fire1` and `input.fire2`, `input.p1.btn1` to `input.p2.btn3`, `input.sel1` and `input.sel2`.
- `remodel bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run] [--fit-4x3] [--screen WxH] [--viewport X,Y,W,H]` turns a RetroArch overlay you already have (an overlay `.cfg`, a game config that names one and may set a custom viewport, or a PNG) into a bezel frame: the picture's window from the viewport or the largest see-through area, `NAME.png` and `NAME.txt` (`window =`, lighting off) in the bezels folder or `--out`, then the `bezel check` report. It never overwrites without `--force`, reads only the files you name, and ships or fetches no overlay packs; shader-based bezel presets are not supported. Guide: docs/bezels.md, "Bring a RetroArch overlay".
- Tools for making frames (docs/bezel-art.md): `remodel bezel check FRAME [--game SET]` reads a frame and its `.txt` with the player's own code and reports the window, lamps, binds against a game's signals, size limits and whether the file name is looked up; `make bezel-gen` (backends codex, OpenAI-compatible, OpenRouter, ComfyUI, or your own command), `bezel-cut`, `bezel-sidecar` and `bezel-sheet` take a prompt to a checked frame and a contact sheet of it in the player. The frame and sidecar reading is the `remodel-bezel` crate that the player and the CLI share. `remodel ram show` (and `session.read`) read the output registers too, as the bytes at `0xF0000000 + N`, and `ram search` sees them, so lamp bits can be found from the tools. `--shot-frames DIR[:FROM]` (with `--fast` and `--frames`) shoots every game frame to `DIR/NNNNNN.png` for a clip, and `--stress-settings` changes the bezel settings too.
- Settings can be kept for every game on a family of boards, on one board revision or with one kind of cabinet, in `scopes/board-<name>.txt` and `scopes/kind-<name>.txt` in the data folder (docs/play.md, "Files"): the most specific scope that sets a value wins, the game's own file and the command line still on top. The player does not write these files and has no page for them yet. Every game now states the kind of cabinet it is played on (driving, handlebar, ride-on, gun, twin stick, stick and buttons, flight stick, special), the roles of its inputs and its board's family and revision.
- Going back to 0.21.x: it ignores `wide = 16:9` and the new bezel keys, and drops them from a game's settings file the next time it saves that file.
- Network link play: the protocol is now 8, which allows larger link blocks (up to 4,096 bytes) and datagrams (read up to 16,384 bytes); no packet's layout changed and today's games send the same packets, but this build cannot link with 0.21.x (protocol 7), which is refused at the start with a message to use the same version. Same-screen and network link play reach each machine, and the link hub each link board, through a common interface, with the same frame period (57.524 Hz), delays, state hashes and save layout.

## 0.21.4 (2026-12-22): a quick load in same-screen link play

- Link play on one screen: **a quick load (or a slot or the resume state) keeps the game's link set-up.** The saved link board state leaves out where the game keeps its link blocks, and a load fell back to Sega Rally's, so a linked Super GT 24h, Over Rev, Virtual-On, Super Touring Car Championship or Ski Super G went on wrongly after a load. It now goes on exactly as an unbroken run does.
- Player: `--quick-save-at F`, `--quick-load-at F` and `--reset-at F` press F5, F9 or choose Reset game at game frame F (for tests); in link play the log gives the combined state hash at each save and load.

## 0.21.3 (2026-12-21): link play through pauses and freezes

Link play fixes from a tester's three-PC sessions (#45). Every machine in a session should run 0.21.3.

- Network link play (#45), from a tester's 0.21.1 logs: **a short pause is now called a pause.** One PC's game paused 70 to 230 ms now and then (its program did not run: nothing slow in emulating or drawing), and the other machines and its own read that as "P2 makes 98% of its frames due ... check its display or pacing". A gap of 60 ms or more (it was 250 ms) between two calls into the link is now a pause, left out of the frames made, and every machine says **"P2 paused for 0.2 s (its program didn't run; often background software)"** ("This machine paused ..." on its own screen); "too slow" stays for a machine that makes too few frames outside its pauses. A machine whose frames each take more than 60 ms is slow, not paused.
- Network link play (#45): **a machine the others have dropped is told so.** A joiner that has dropped a frozen but still running host no longer answers its pings (which kept the host's session alive for ever: it sat on its last frame for 138 s) and tells it, in a goodbye with a reason, that it was dropped; the host, awake again, ends with **"the other players carried on without this machine (nothing heard from it for 12 s); they dropped it and this game cannot rejoin"**. The packets are the same (a goodbye's reason is free text), so the protocol does not change. The verdict puts "No records" before "too slow", so figures gone stale cannot keep a dropped machine reading "P2 is too slow".
- Network link play (#45): **the silence timeout is 12 s, not 5 s** (`--timeout` of `link-net` too), so a freeze of the other PC of 5.5 to 6.2 s (seen on a tester's host) is waited out instead of dropping the player. While waiting, the badge shows **"Waiting for P1 · 7 s"** (the seconds from 2 s) for the whole wait, over any verdict, "No records" included. The lobby keeps its own 5 s. Every machine should run the same version: a 0.21.2 machine reads the new notice as the others leaving and races on alone, and a 0.21.2 host brings its 5 s timeout. A machine that has gone for good now costs the others 12 s of waiting before they race on.
- Network link play: when the master cabinet's player leaves, a second notice (and log line) says what that means for the others where it is known: in Sega Rally the race and its results finish but the next race waits for the master; in Daytona USA the race can't finish without it.

## 0.21.2 (2026-12-21): photo mode fails safely

One fix since 0.21.1.

- Photo mode (#52): a failure while opening photo mode, drawing its preview, or taking or saving a photo now shows a message and returns to the game instead of closing the player, and the game's picture (HUD, bloom, near plane) is put back; the log notes when a fault was recovered. A photo too large for the graphics card's largest texture or buffer is refused with a message before it is drawn (scripted `--photo res=` values could exceed them), and a photo whose copy-out runs out of graphics memory says so instead of retrying at lower quality. New graphics tests take a photo without a ROM in both window pixel formats, with motion blur, depth of field and the HUD.

## 0.21.1 (2026-12-21): photo mode on Windows, faster start with large ROM folders

Two fixes since 0.21.0.

- Photo mode no longer crashes on Windows when opened (#52): the Windows build was made from a checkout with CRLF line endings, so the photo shader's split lines were not found and the shader could not be cut into its parts. The shader is now split on its lines whatever the line ending, and `.gitattributes` keeps embedded text sources LF.
- Start-up with a large ROM folder (#53): the folder's index (every zip's and 7z's members, by path, size and modification time) is kept in `rom-sha1.tsv.index` beside the hash cache, so a start opens only the archives that are new or changed; a damaged or other-version file is a scan, as before (docs/usage.md). The by-content match no longer unpacks and hashes members whose directory CRC-32 is not the chip's. The launcher and `remodel scan` log `scan: N sets in T`. The scan still runs before the window opens. On a made-up folder of 1,200 zips and 7z files whose members have real chip sizes, with six games missing: the scan took 16.5 s on 0.21.0's first start and 0.05 s now (0.04 s on the second), with the same list of games; in a warm disk cache 0.21.0's own second start was already 0.07 s, so the 50 s on every start of the report was not reproduced here (see the issue). An archive that fails to open is not kept in the index, so it is tried again on the next start.

## 0.21.0 (2026-12-20): network link play rebuilt

Everything since 0.20.0. The release candidates below (0.21.0-rc1 to rc7) have the details; the list after this one is what changed since rc7.

Network link play was rebuilt after the rc6 and rc7 tests between a Linux PC and a MacBook over Wi-Fi. Frames run on a timer, not on redraws. The delay is set from how late the other machines' records really arrive: the host chooses Sharp, the default, which recovers within seconds and takes a burst as a short hitch, or Smooth (`--net-delay smooth`), which rides out more of a spike at a higher delay. The Network panel's verdict is built from facts every machine measures the same way, and a machine that stalls for a moment is reported as a stop, not as too slow (#54). The network game's sound queue is sized from what the audio device really pulls, so single short holds no longer run it dry. Machines link only with protocol 7. In the owner's races on the final build: 99.8% speed, and no sound dropouts outside one 183 ms network stall in 12 minutes.


- Network games' sound: the queue no longer runs dry at single short holds. The old floor (58 ms, raised to 80 after trouble and stepping back down) took the device's largest single callback for its pull and was read at its peak, leaving 20 to 30 ms at the queue's low point; holds of one to three frames ran it dry in the owner's races, on a Linux PC and a Mac. Now the player measures the device's whole pull (PipeWire's two back-to-back callbacks, CoreAudio's 1024 frames) and the queue's low point; the floor is the pull, a frame, a 3-frame hold and 10 ms (about 101 ms with PipeWire, 103 with CoreAudio), and the rate control holds the low point at 3 frames and 10 ms. During a spike the aim is 150 ms, back to the floor 10 s after the last. The cost is about 30 to 40 ms more audio latency. An `audio device` line logs the measured pull. In the model (three devices, 60 and 120 Hz, 10 minutes of 1- to 3-frame holds): no underruns, against 0 to 30 with the old rule; a machine's own 57 ms stall right after a 3-frame hold, and a stretch of long holds, can still run it dry. Not yet confirmed in a two-machine race. Single-player games keep their 50 ms floor; their target counts the whole pull (2.8 ms more with PipeWire). (docs/play.md, network audio.)
- Network link play: a machine whose game stops for a moment (its PC stalled 0.2 to 2.2 s; every machine waits for it, as lockstep requires) is no longer called too slow for the next seconds (#54). A gap of 250 ms or more in which a machine's main thread did not call into the link is a stop: it is left out of that machine's frames made against due, as a wait for the others is (and out of a wait it interrupts, so it is no hold), and every machine shows **"P3 stopped for 1.1 s"** (the longest stop of the last 5 s, the machine's name and the stop's length; "This machine stopped" on its own) for about 5 s, then fine; a machine slow all the time is still named too slow. The stop goes to the others in every data packet (protocol 7 grew two bytes), and `net.txt` counts this machine's stops. D does not move for a stop under either profile (the stopped machine's late records and its early lateness of the others' cancel in the pair's half-sum). In the simulator, three machines with the third stopping 1.1 s at 40 s and 0.4 s again 350 ms later: on all three, fine, "p3 stopped for 1.1 s" from 43.9 s to 48.9 s, fine, never too slow, D 2 throughout; the same three with the third at 90% read too slow about it on all three (docs/play.md, "The network badge and panel"; docs/hw/link-board.md 12.2 and 12.10). Not confirmed on the tester's machines.
- Network link play, the checks: `make link-boot-matrix` now judges what it measures, for every link game (it reported the delay and the lateness without judging): on a clean link and with a slow joiner D never above the D the session started with and the held share under 2%; no underrun on a clean link, and a slow joiner's at most the clean run's + 1; under spikes (scenario e on the sharp profile and a new es on smooth, run 80 s past link ready) the host's lateness target never stays above D for 5 s and no raise goes more than 1 above what the lateness asked for, D stays within the profile's ceiling, does not rise once the target is back at 2, and comes back to 2, timed by the change of D (sharp within 10 s, smooth within 60 s; in e the lobby's D is already sharp's ceiling, so the rise is judged in es). Each case is judged up to the frame the harness waits for, not while the players are being stopped (the first to stop held the other: an underrun counted at the last second). Measured (all 11 games, scenarios a b c d e es f3 f4, 2026-12-20): 86 of 86 passed; clean and slow-joiner cases held at most 0.14% of boundaries with no underrun and read "Network fine" throughout; under spikes sharp went no higher than the lobby's 5 and was back at 2 13 to 28 s after frame 0, smooth went to 5 to 8 and was back at 2 at 45 to 61 s, both at 98 to 100% speed (docs/hw/link-board.md 12.10). `remodel link-net` runs its frames on the player's pacer (`linknet::NetPacer`): `--realtime` at the arcade's 57.524 frames a second (it ran at 60, 4% faster than a player), the session pumped every 2 ms between frames, and without it as fast as the others allow; `make link-net-test` checks a paced run is not faster than 57.524, adds the adaptive delay on the smooth profile under Wi-Fi-like faults, requires D within the profile's ceiling (sharp 5, smooth 8), and runs all 11 link games by default. Measured (all 11 games, 2026-12-20): 229 of 229 cases passed; the 33 Automatic-delay cases kept D 2 on a clean link (Indy 500 and Super GT with 2,627 and 3,492 late frames of the hosts' own) and under Wi-Fi-like faults rose to 4 or 5 on sharp, to 4 to 8 on smooth. New `make link-race-check LOGS="HOST.log JOINER.log"` judges a race between real machines from their `--perf-log` files (speed, held share, underruns, changes of D against the lateness, D back at the lobby's D within 10 s of a calm (smooth 60 s), no Network lateness verdict while the lateness target fits D, each machine's verdicts); a freeze (no frame made, or a gap in the lines: a paused player logs none) at the frames where a machine of the race logged a pause (its `resume` line, within D) is left out of the speed, the 5 s windows and the underruns together with the partial second at each edge, which read about 90% in a window and failed 2 of 5 alignments of a 20 s pause on made-up logs; any other freeze (a link outage) fails the race and stays in its speed and windows (ten 2.5 s outages in a made-up race with no pause fail), and the host's "target above D" check counts from the warm-up's end like the others. The boot matrix's sharp back-down is timed by the change of D to 2 after the calm (it read the D at the end of the run), scenario e runs 30 s past link ready (it ran 20, ending 10 to 11 s after the calm, so the judge could switch itself off) and a run too short to judge says "not judged"; new `make link-judges-test` (in `make check` and `check-changed`) runs both tools' judges on made-up logs. `remodel link-net --realtime` counts every late frame of a wake that catches up (the pacer tells each frame how late it starts; it counted only the first) and runs to the last frame's passed boundary by the pacer's own `finished`, now with a test (re-run on Sega Rally, Indy 500 and Super GT, clean and delay-adaptive-clean: all passed, 4,500 of 4,500 frames, Indy 500 and Super GT 2,523 and 3,987 late frames on the hosts under the test's load). Scenario e re-run on all 11 games with the new judge: 11 of 11 passed, D at 2 2.1 to 2.9 s after the calm on every player; es (run 80 s past link ready, so a run reaches 60 s past the calm) re-run with its judge of D back at 2 within 60 s (it asked only for a lowering by one within 40 s): 11 of 11 passed, D at 2 30.2 to 31.0 s after the calm on every player. `link-race-check` reads the start-up `resume` line (epoch at frame 0, the wait for the lobby) as no pause, and judges raises over the target from the warm-up's end like the rest; a real Sega Rally race over loopback with a 20 s pause on each machine after the warm-up passed, both pauses left out on both machines (the waiting machine stopped 2 frames off the paused one's). The judges' self-test (`make link-judges-test`) gains a case for each judge it lacked (D above its start, held share, clean underruns, the ceiling, the host's target not met and its overshoot, a raise after the calm, smooth's back-down, a misleading 'Network fine', the race's held share, changes of D and raises over the target), each checked to fail with its judge removed. `REMODEL_TEST_NET_PAUSE=SECS@AT[,...]` (test only) pauses a network player, the races' pauses: no player action pauses a network game (photo mode is refused there, the launcher leaves the game), as the docs had said it did. The `delay` line of a change now gives what the lateness asked for first and the held share after ("calm: the lateness asks for 2 (...); this machine held 0% of 4 s"; it began with the held share, which no longer decides). Code: one shortest-hold constant (`HELD_MIN`; the slip's own copy is gone), one 95th-percentile helper for the round trips, and a test-only packet-size helper no longer public. Since: `link-race-check` accepts a Network lateness verdict while D is at the profile's ceiling (sharp's 5: lateness beyond it is held by design, and the verdict was failing a correct sharp race); the boot matrix's D (its start, its largest, its end) is read over the judged run only, as its speed is (it read the lines while the players were being stopped); its table shows a case failed by the slow-joiner underrun judge as failed (the judge ran after the table was written); and the self-test gains cases for the slow-joiner underrun and round-trip judges, the cut at the frame the harness waits for, average speed, the lowest window, link ready never reached, an early drop, a verdict in a clean scenario, a race's verdict at the ceiling and an outage 4 s after a logged pause, each checked to fail with its judge removed (59 cases). `remodel link-net --help` no longer says `--realtime` shows what a player would see: it has no schedule slip.
- Network link play, the final review's fixes: the boot matrix's and `link-race-check`'s host judge failed a run when one once-a-second `late` line had the target above every D of the next 5 s, though the target was back the next second (smooth raises at most once a second, one change at a time: a Sega Rally es run raised 5 to 6, read a target of 7 for one second and was back at 6, and failed; the full run had passed); it now fails only a target that stays above D for 5 s, as its text said. `link-race-check`'s at most 4 changes of D is for smooth; sharp, built to come back down in seconds (a spike costs 2 -> 3 -> 4 -> 3 -> 2), may make 4 a spike episode (the target above the lobby's D, bursts under 10 s apart counted as one), so a Wi-Fi race with two spikes no longer fails on its count. A subset run of `make link-boot-matrix` (GAMES, SCENARIOS) reports its own cases only (it counted an earlier run's other games left in the folder: "85 of 86"). The lobby's starting D counts the arcade's 57.524 Hz frame (17.4 ms), not 60 Hz, and on Automatic stays within the range (a joiner whose round trip was not measured yet gave D 1, below Automatic's least 2, so the first boundary raised it and the race check's "back at the lobby's D" could never be met); the hosting page shows the D the start will use and names the delay profile, and the Input delay row's help says how to choose smooth. With a fixed D the lateness target is no longer kept in the default profile's range: the verdict said "needs D 5" where the link needed 7. New `make mutants` (not in `make check`): the link code's named mutants (tools/mutants.json: the link review's must-kills D1b, D2, D4, S2, P7, P29 and P33, the pacer's, the lobby's and the judges'), each built and then run under the memory cap and a timeout; every one is killed. The schedule slip still acts on this machine's own waits, not the lateness offset the verdict reads, on purpose (docs/hw/link-board.md 12.4).
- Network link play, sound: the queue's level trim in a network game reaches 3% (about 50 cents) below its target, 1% above it as before (`Pace::NET_QUEUE`). The holds a game forgave (shorter than 6 frames) are never made up, so the queue lost their time and the 1% trim could not refill it from about 1% held: it ran dry again and again until the game was called slow at 3%. The trim is now twice the queue's offset below its target, up to 3% (`Pace::NET_QUEUE_GAIN`). A model test (periodic forgiven holds, 120 s, `the_queue_refills_while_up_to_three_percent_is_held` in `sound.rs`) gives no underruns with 2-, 3- and 4-frame holds at 0.5, 1 and 2% held against a 101 ms target (the network floor with PipeWire's 1024 quantum, from the first entry of this section), with 2- and 3-frame holds against the 62 ms low point that floor keeps (4-frame holds are deeper than the floor covers and make a spike), and at 3% held with 1-frame holds; the pitch 25 to 53 cents low, 81 to 101 at 3% (before, with the 1% trim, against the old 80 ms floor: 6 underruns at 1%, 13 at 2.5%; with a gain of 1, 4-frame holds at 80 ms ran dry from 2% held). Tests pin the trim's limits: 3% at an empty queue, half of it a quarter below the target, 1% above the target, and 1% while the game is called slow (`pacing.rs`). A design change from the plan: the trim multiplies on top of the capped follow, so the pitch can go about 152 cents low (before about 117), not 100; the tolerances of three tests went from 18 to 53 cents. `REMODEL_TEST_NET_TRIM=F` (test only, 0 to 0.1; others are reported) sets another trim. In a blind listening check (`make link-listen`) the owner preferred the 1% trim, but at 1% the model's ten minutes of 1- to 3-frame holds run the queue dry again, so 0.21.0 keeps 3%; a value between is for a later release. (docs/play.md, network audio.)
- Network link play, the verdict (the Network panel's first row, the badge's cause, `net verdict` in the logs, `net.txt`): rebuilt on facts every machine measures the same way, so two machines say the same thing. Each machine now sends its frames made against its frames due over the last 5 s with its waits for the others left out (protocol 7's byte, until now sent as unknown): a slow machine reads low on every screen, one held by it 100%. **Slow** names the machine making under 98.5% of its frames while the session is under 98.5% speed, on every machine: a peer slow by under a millisecond a frame, holding this machine on few boundaries, was named as this machine on both before, and with three machines the peer named came from comparing this machine's 10 s held share with the peers' 4 s one (each machine's held share is now the same 4 s measure); each machine's figure is compared in the whole percent the peers get, a tie going to the lowest host, so two machines nearly as slow name the same one. A wait still going on is left out of the frames made, so a machine waiting through an outage no longer blames itself; after a quarter second it reads **"No records"** (Network). Every **Network** verdict now has lateness evidence: the worst pair needs more D than is set, or records of any pair of the last 5 s came later than the D of those seconds covered ("Network spikes", with the latest; each machine sends its largest half-sum of the last 5 s with each other one in every data packet, a byte a host in protocol 7, so with three machines a spiky link between two of them reads Network spikes on all three, not fine or ahead on the third; spikes are judged before Ahead); "Network spikes" from time held alone, the round trip's asked-for D and "Held on 40% of frames ... look at the network" are gone. **Ahead** and **lining up** read each machine's schedule offset from the lateness (the median of the last 2 s), not each machine's newest frame: ahead from half a frame, lining up from the 2 ms the schedule slip acts on, and the line promises no schedule move the slip has not made (the old one hid Ahead whenever 9 of 60 boundaries waited and could say "a schedule move is due" for a move that never came). Fine, settling, lining up and alone are each their own verdict: a change between them settles and is logged (the last "Network fine" after a settling was never logged). Settling now means held with no cause found (or slow before every machine's frames made are known); a session just under speed with every machine making its frames and nothing held is fine. The Settling row gives the same held share as its line, the Held row's percent is its count of the strip's ten seconds (it came from a separate window), the worst round trip leaves out machines that have left, and `net.txt` no longer credits every hold of the session to the one machine left after another left. The lead column of `net.txt` and the `net`/`netpeer` lines are now from the offsets. Checked in the simulator as each machine's verdict sequence: clean links and 50 ms redraws fine throughout; a joiner at 90% or 97% named slow on both; a 10% fast clock named ahead on both; the Over Rev spike, spikes past sharp's D 5, spikes between two of three machines and a 4 s outage named as the network, then fine (docs/play.md, "The network badge and panel"; docs/hw/link-board.md 12.8 and 12.10). Not yet seen on two real machines.
- Network link play, the delay rule: Automatic now sets D from the lateness of the records (the next entry's measure) and the rule on the held share is gone (its meter, its guards against its own wrong guesses, 17 constants, and the pings' ask; the held share is still reported for the verdict, the panel and the schedule slip). Each pair of machines needs 1 + its half-sum + a quarter frame, rounded up; D rises to the largest need at once, and comes down a frame at a time once the need has stayed lower. One rule, two profiles, picked by the host with `--net-delay sharp|smooth` (`remodel-play` and `remodel link-net`; no menu entry) and carried to the joiners in the start (protocol 7's start packet grew a byte): **sharp**, the default, covers 95 records in 100 over about 10 s (or the last 5 s, when those need less), never sets D above 5 (the lobby's D too) and lowers after 2 s of calm, so a spike costs a frame or two while it lasts and is gone seconds after, any lateness beyond D 5 being short holds; **smooth** is the 99th percentile of 512, up to 8, and lowers after 30 s of calm. The profile shows on the Network panel's Delay row ("Delay (auto, sharp)"), in `--perf-log`'s `late` line and in `net.txt`. In the simulator, under both profiles, the link review's delay findings (ctl-1 to 6) now pass: a slow joiner keeps D 2, a link back from an outage at 50 ms gets D 5 as it returns, trouble after a lowering or a raise is met at once; clean links keep D 2; pauses and slow redraws do not move D. A new `REMODEL_NET_FAULTS` preset, `overrev-spike`, reproduces a measured Over Rev race's mid-race spike (round trip 25 ms rising to about 62 ms mean, 95th percentile about 93 ms, in bursts): sharp meets it with D 4, never above 5, and is back to its calm D 7 s after it ends; smooth holds 4 through it and comes back within 40 s. A record's arrival is now stamped with the time the socket was last read empty (the earliest it can have come), not when it was read: a machine busy making a frame no longer counts its frame time as the network's (two `link-net` hosts of Sega Super GT that could not keep 60 frames a second read a clean loopback link as a frame late and asked for D 3). `remodel link-net --realtime` now pumps the session every 2 ms while a frame waits, as the player does, instead of once a frame (its round trip over loopback read 16.6 ms, now 2 ms). `make link-net-test`'s clean adaptive case no longer excuses a D that rose on a busy machine (a machine's own late frames cancel out of the lateness), and Virtua On's no longer expects one. Measured (`make link-net-test ONLY="delay-plan delay-adaptive-clean delay-adaptive-wifi"`, all 11 link games, 2026-12-19): 33 of 33 cases passed; every clean case kept D 2, Indy 500's and Sega Super GT's with 2,438 and 3,936 late frames of the hosts' own; the Wi-Fi-like case went to 4 or 5. (docs/play.md, docs/hw/link-board.md 12.7 and 12.10.) Not yet run: a race between two machines on the new rule, which the owner's own races will give.
- Network link play, the lateness of records (the measure the delay rule, previous entry, sets D from): each machine measures how late the others' records arrive against its own of the same frame, and every data packet carries its lateness of the receiver's records for each frame it measured since its last packet to that machine (a burst of records that arrive together, after a stall or a loss, is sent whole, not only its newest and least late frame), so each pair's half-sum is made frame by frame, the same at both ends (the transit both ways: the clocks' offset, which machine is held, a slow machine, a change of D and a pause all cancel), and the delay profile's percentile of it is sent to everyone rounded up to the quarter frame (protocol 7's lateness byte means that; the data packet grew a byte, and 3 bytes a frame of lateness sent, 8 at most). An arrival stamped before this machine's publish of the frame counts as early whether the record is read before the publish or after it (read after, it counted as on time); the stamp makes the measure optimistic by up to the gap between two reads of the socket, a few ms while a frame is made. Lateness is measured from the moment the link is up (every machine's board started), not after a fixed 300 frames: a clean Sega Rally run had measured its boot hitches as a half-sum of 0.75 frames, a quarter frame short of asking for D 3. A packet whose records are not taken (they start from one no longer held) still gives its lateness stamps, each being sent once. Logged: `--perf-log`'s `late` line and `net.txt`'s `lateness` section, with each pair's half-sum and this machine's schedule offset (docs/play.md, docs/hw/link-board.md 12.10).
- Network link play, pacing: a network game's frames now run on a timer in the player's event loop, not on redraws (one rule, `linknet::NetPacer`, docs/hw/link-board.md 12.9): each frame when it is due on the arcade clock, a held frame tried again every half millisecond and run only once, the connection served every 2 ms whether or not a frame is due, and a redraw only shows the newest frame. A window whose redraws come 50 ms apart, a hidden one, or one under the launcher still makes its frames and answers the others on time, so they no longer read a slow link from it (rc7: the host's round trip p95 rose from 17 to 51 ms with a 50 ms-redraw joiner on loopback, and D rose). The catch-up rules that made up for late redraws are gone (8 frames a redraw within half a frame period, the retry's carried-over due count and budget, and the frames credited to the next redraw), as is the player's second hold timer: the link keeps the only one. A pause (no player action makes one in a network game: photo mode is refused there and the launcher leaves the game; the test hook `REMODEL_TEST_NET_PAUSE=SECS@AT` does) is no longer a hold: the machine says it is paused, a wait on a paused machine counts nowhere (the held share, the delay rule, the slip), its clock starts again when it runs again, and the verdict's windows start again after any machine's pause, so a pause neither raises D (rc7 raised it about 2 s after a 10 s pause) nor reads as a slow machine. New test hooks `REMODEL_TEST_EMU_MS` (frames cost more) and `REMODEL_TEST_BLOCK_MS` (redraws hold the main thread), and boot-matrix scenarios d5, d8 and db that use them; the matrix's slow-redraw cases now fail if D rises, and d if the host's round-trip p95 is over 5 ms above the clean run's. Measured (Sega Rally over loopback, a joiner with redraws 50 ms apart): D stayed 2, 100% speed on both, host round-trip p95 3 ms as in the clean run (rc7's code in the same runs: 34 ms clean, 53 ms, D 2 to 3); with frames costing 5 or 8 ms more, or redraws holding the main thread 12 ms, D stayed 2 and the speed 98 to 100%, the host's p95 6, 8 and 12 ms (the main thread still answers, so a busy one answers late).
- Network link play, the session's edges (protocol 7: a machine only links with one of protocol 7; the packets changed once, for 0.21.0): a player whose game never ran a frame (lost while loading, its 30 s grace over) no longer holds the others for ever: its board reads as never started and the state checks go on; a joiner that goes silent in the lobby no longer fails every later start ("left while the session was starting"); each joiner's index now comes with the start, so a joiner who leaves the lobby no longer gives the next two joiners one index; when two players leave close together the survivors agree one drop frame (the lowest-numbered player still in agrees it from the reports of those still in, and the others take its word; before, two survivors could settle two frames and the next state check ended the session, and the report of a player who left before the frame was agreed could set a frame whose records nobody left had); a machine left alone keeps at most 257 of its own records (it kept every one, about 120 MB an hour); datagrams are read up to 4,096 bytes (a worst-case Virtual-On packet, 2,002 bytes and up, was refused for ever; every link game's worst fits, a test checks, whatever players share a machine); on Windows a "connection reset" from a datagram sent to a player who has gone no longer stops reading what else has arrived (not run on Windows). The start also carries the range D may move in, so a joiner shows the delay as automatic, not fixed. Data packets now carry each machine's held share counting every held boundary (until the coming delay rule lands, the present rule reads that share too and can raise D sooner: under the simulator's `wifi-bad` faults D reached 7 at 51 s, not 85 s), a paused flag, and two fields measured since (the lateness of each machine's records, for the delay rule, and frames made against frames due, for the verdict) (docs/hw/link-board.md 12.2 and 12.3). Tested in the simulator (`make link-sim`: the proto-1 to 5 scenarios now pass) and by a test that encodes and reads back the largest data packet.
- Network link play, tests: a simulator of whole sessions (`make link-sim`, also in `make test`; no ROMs, a few seconds): the real session, boundary exchange and delay rule, and the player's holds, slip and verdict, on a made-up clock and network (each link shaped by the `REMODEL_NET_FAULTS` faults), the same result every run. The session, lobby and driver now read a clock and send through a transport that a test can replace (the system clock and the UDP socket in a game: behaviour unchanged). The link review's findings against rc7 are recorded as scenarios, each fixed since (the delay rule's by the lateness rule, the first entry): the delay rule's (D climbing 4 to 8 in 20 s for a slow peer after a lowering, staying 2 at half speed after an outage, ratcheting a frame every 2 minutes for a slow peer, a needed raise waiting out a 120 s guard after a lowering or a raise on time held, lowering again while only two joiners are held), the session's edges (a player lost before its first record holding the others for ever, a silent lobby departure failing every later start, two joiners given one index, two close leaves settling two drop frames, the record store growing once alone) and a pause counted as a hold (D raised 2 s after a player's 10 s pause); docs/hw/link-board.md section 12.8 has the table.
- Network link play, from the new `make link-boot-matrix` (every link game's boot in real players over loopback): its boot runs found the old controller lowering D to the bare ping need with three or more machines (indy500 with four machines went 3 to 2 and was then held 16 to 32% for good); the lateness rule above replaces that controller; a steady offset the schedule slip is correcting reads as the machines lining up (its wording since: the verdict entry above) instead of "Settling" or "check its pacing", and the slip now acts at 15% of boundaries waiting, not 25% (motoraid and stcc held 12 to 24% on a clean loopback); `--join` asks a host that is not up yet for 30 seconds (with "Waiting for the host" and a cancel) instead of giving up after 5.
- Sound and menu: after the audio ran dry, playback restarted with half the intended target queued (the queue counted samples, two per frame, against a target in frames); the restart now waits for the full target, which the code meant. Measured, it makes no audible difference after a lone stall, and 2.0 targets would overfill (single-player games too). Temporal anti-aliasing is drawn off in a network game, as in link play (it has no motion recording there). In a network game the Smooth motion and Run-ahead rows are greyed with a note, and the game no longer applies a change to them while it runs (it could be switched on mid-game).

## 0.21.0-rc7 (2026-12-19): network play that keeps its speed

A seventh release candidate: rc6 and the network link play fixes from a two-machine test. A machine whose screen redraws late no longer slows a linked game (Sega Rally ran at 62% through its boot), the delay rises when the network's spikes cost time, and the Performance panel names the real cause. Benchmark hashes, save states and replays are unchanged; the protocol stays 6, but a machine only joins one of the same version.

- Network link play (Over Rev mid-race, rc6, ~40 s at 85 to 92% on both machines, an underrun a second): not a sound-queue fault. On the joiner's log (675.7 to 706.0 s) the round trip rose from 25 to 62 ms (p95 93) and the game really made 89.5% of the frames (1560 in 30.3 s): 113 holds, 3.7 a second, 7% of the boundaries, 33 ms each, 12% of the time. The sound followed only down to the pitch cap (-100 cents), so the queue drained and ran dry about once a second until the spikes stopped (the raised 80 ms floor was a symptom). The verdict blamed each machine's display because it counted holds by boundaries, not time; it now says "Network spikes" when 5% or more of the time goes in holds averaging 12 ms or more on under 15% of the boundaries (a slow peer, held on a third of them, is still named as slow), with the round trip p95 and D. The automatic delay raises D a frame on that too (5% of four seconds in holds averaging a frame or more on under 30% of the boundaries, though the pings say D is enough; not again for 2 minutes unless the time held fell by 30%), and its check that a raise helped compares the held share measured the same way as the one that made the raise.
- Network link play (Sega Rally, user report on rc6: both machines at 62% speed from the start until a "schedule moved" line 25 to 45 s in, 100% after; the host a MacBook at 120 Hz, the joiner a Linux PC at 60 Hz): the joiner's redraws came every 50 ms (47 to 49 a second) during the boot screens, and a redraw made at most 2 of the 3 frames due and dropped the rest of the lateness, so it ran at 62% with nothing held while the host waited on it (34% held). A network game now makes up to 8 frames a redraw (within half a frame period beyond the first 2) and, when not held, keeps its clock unless 8 frames behind (a held boundary re-anchors as before). Why the joiner's redraws were 50 ms apart is not confirmed (a display or compositor slowing on a still picture is suspected; it went away when the picture got busier); the `--perf-log` `gap` lines name what a late redraw waited on and the `net` line now carries redraws a second. Reproduced on loopback with `REMODEL_TEST_REDRAW_MS=50` (test only) on the joiner or the host: 68% before, 100% after (`make link-slow-redraw-test`). Also: the automatic delay no longer ratchets on holds more D did not cure (a raise after which the held share did not fall, with the pings saying D already covers the network, is the last for 2 minutes; before, D climbed 2, 4, 6, 8 and took minutes to come back); and the verdict no longer calls a machine that emulates in 0.2 ms a frame "too slow ... Network fine": it gives its speed, emulation time and redraws a second ("its emulation is fast and nothing holds it, so check its display or pacing"), the other machine's line points to that machine's screen, and a held share over 10% with no cause found says "Settling".

## 0.21.0-rc6 (2026-12-18): short presses kept, any pad plays

A sixth release candidate: rc5 and one change since, to how the player reads keys and pad buttons (#32). Benchmark hashes, save states and replays are unchanged; the protocol stays 6, but a machine only joins one of the same version.

- Input (#32, Top Skater's jump registering about one press in four): a press shorter than one game frame (17 ms) is no longer lost. The game reads its controls once a frame as a level, so a key or pad button pressed and let go between two reads was never seen; the player now keeps every press since the last read and the next read sees it held for one frame (a one-frame jump press is enough: the game takes the edge itself, checked by running it with presses of 1, 2, 3 and 10 frames). Pads: every connected pad that holds no seat now plays P1 together, each with its own gate (Start, Select and Mode timing, hotkeys, what the menu keeps), where only "the pad last used" played and any button press or stick movement on another device made it the one and dropped what the first held (a Steam Input virtual pad beside the real one could take the controls between a press and the game's read). Sticks, triggers, the menu's stick and the rumble follow the pad in use, now the one with the last button press or a stick or trigger moved more than half way (analog values are not merged across pads). The pad logic is a hub (`padhub.rs`) tested with two fake pads' event streams: a twin's axis noise around a tap, two pads pressing at once, Start or Select held on one while the other twitches, takeover thresholds. A tap is not given to the game when the gate keeps the button (a hotkey's second half, the menu's or the operator mode's), and a pad that another sets as the one in use (link play) is taken back by its next press. In a cabinet game with seats only the pad in use, of the pads without a seat, plays P1; mouse buttons (a gun's trigger) and touch controls have no short-press latch. Benchmark hashes and save states are unchanged. Unconfirmed against the reporter's hardware (no controller check results from them yet).

## 0.21.0-rc5 (2026-12-18): ROM sets in 7z archives, a steadier network sound

A fifth release candidate: rc4 and two changes since. ROM sets can be kept as 7z archives as well as zips (#51), and in network link play the sound no longer slides down in pitch after a long hold. Benchmark hashes and save states are unchanged; the protocol stays 6, but a machine only joins one of the same version.

- ROM sets can be kept in 7z archives (#51): `<set>.7z` is found wherever `<set>.zip` is (a set with both is read from the zip), by the set's name and by content, and the ROM folder scan, the launcher and `make scan` list it. Solid and non-solid archives are read with the pure-Rust `sevenz-rust2` crate. A decoded solid block is kept in one bounded cache (256 MB in all, dropped when a load or scan ends), so a set load decodes a block once and a folder of many large 7z sets does not pile up memory (peak 1.9 GB to 0.3 GB on 20 such archives in a first version's test). Tested: LZMA2 archives from the crate's writer, and tiny 7-Zip 26.03 archives with LZMA, PPMd, BZip2, Deflate, BCJ, BCJ2 and delta; other 7-Zip versions and filters are untested. Native builds only (the browser build reads zips only); encrypted archives and Zstd/Brotli/LZ4 variants are refused with a message saying so. Benchmark hashes are unchanged.
- Scans and 7z loading (#51): `make scan` and the launcher's start now recognise a chip in a zip or 7z from the archive's directory (CRC-32 and size, against a new table of the manifests' chip CRC-32s, `make chip-crcs`) without unpacking it; loading a set still checks every chip's SHA-1. The command line tool (not the player) decodes a 7z block on up to 4 threads when its LZMA2 chunk headers add up to the declared size and no unit is over 64 MiB (the crate's threaded reader has no memory limit, so the headers are checked first); `make scan` keeps decoded blocks across its loads. On the 32 sets here: cold scan from 120.6 s to 29.8 s from 7z (zip 29.5 s to 23.0 s), warm 85.8 s to 29.8 s (zip 19.5 s to 16.8 s). It was slow, not stuck.
- 7z sets (#51): a by-content search decoding a solid block now records the SHA-1 of every member in it in the hash cache, so searching for chips of other sizes does not decode the block again (a cold search through 32 solid archives: 49 s to 25 s); a checksum failure inside a block says "damaged (checksum mismatch)"; `make sevenz-bench` measures the time and peak memory of such a scan.
- Network link play: after a lockstep hold of 100 ms or more the sound no longer slides down in pitch for a second or two (a tape slowing, up to 800 cents low with the queue far over its target). In a network game the audio does not follow the game's pace down while the queue is at or above its target, and the pace never pulls the pitch down by more than about 100 cents (a semitone, plus the queue's own 1% trim; picked by ear against 150 and 200 on a simulated bad Wi-Fi link); a deeper hold drains the queue and the sound re-primes after a short gap. A game that is steadily slow (a slow peer or computer: seconds under 95% of the frames due with no hold of 1.5 frames or more, not the holds of several frames that Wi-Fi trouble gives) is still followed down without the cap. `REMODEL_TEST_SLOW_EMU=F` (test only) makes a machine run F of the clock's frames, to test that. `REMODEL_TEST_NET_PITCH_CAP_CENTS=N` (test only; `0` or `off` for the old behaviour) sets another cap. Single-player and same-screen link audio are unchanged.

## 0.21.0-rc4 (2026-12-18): every network link game checked, Ski Super G with three or four machines

A fourth release candidate, from #45's rc3 report: Daytona USA was fine, but Sega Rally dropped every machine at the start and Sega Touring Car ignored the host's COUNTRY. Every game with link play was then run over a network with two and three machines (Virtual-On takes two) and raced, and the host's changed settings reached the others in each. Single-player benchmark hashes and save states are unchanged; the protocol stays 6, but a machine only joins one of the same version.

- Network link play: a machine whose game takes more than 5 seconds to load after the host starts no longer makes every machine drop every other ("connection was lost - racing on alone", each player alone: the start of #45's Sega Rally report, *cause unconfirmed on the reporter's machines*). The 5-second silence limit now begins when the game is up and about to run its first frame (the player's and `link-net`'s), and a machine not heard from at all gets 30 seconds. A machine whose game fails to start tells the others at once (a goodbye) rather than leaving them waiting out that grace, and the first wait of a second or more in the first 300 boundaries (the others' game still loading) is left out of the stall counts, the verdict's "waited for" and the delay rule, as the warm-up is, and shown as its own "start wait" line in `link-net`; a second long wait is an outage and counts.
- Network link play, Sega Touring Car Championship (`stcc`, `stcca`, `stccb`): the host's COUNTRY (and the other settings sharing its byte with LINK TYPE) now reaches the other machines; each machine's LINK TYPE had overwritten the whole byte, so a game set to EXPORT or USA in the test menu ran as JAPAN (#45).
- Network link play: the host's `eeprom.bin` is checked as the I/O board and SRAM files are (it was accepted as it was, up to 512 bytes): it must be 128 bytes, with the game's record header, and be a record the game itself keeps: the checksum right in every copy of the record, and for Super GT 24h, whose test menu saves a changed setting under the defaults' byte sum and which keeps such a record, the marker word in the first copy instead (a file the menu saved is used, not refused). Otherwise the session starts from the game's default settings and the log says why. The header tells the sets apart where it differs; Super GT 24h and Over Rev share it, so a record of the other is refused by its marker and checksums, not by the header. A file the game never saved (all ones) is the defaults without a line. `make link-net-test` now runs its `hostbase` cases (the host's changed setting reaches the joiner, a damaged file is refused, `--fallback` uses the defaults) for every game with a settings store, the EEPROM games included, and for Super GT 24h a file its own test menu saved. `link-net --write-settings` writes `sgt24h`'s EEPROM part as the 128 bytes the file is.
- Ski Super G (`skisuprg`) with three or four machines (link-run, split screen and network play): the machines stayed on "ERROR: COPYING SETTING DATA" and never raced (two machines were fine). The link board's node numbering used a start frame that a second write of 1 moved, so each slave saw itself starting a frame after the other and both took ID 3; the start frame is now the first write of 1. `link-run` reports two machines with the same ID. Three machines over a network were also run with Sega Rally, Daytona USA, Indy 500, Motor Raid, Wave Runner, Super GT 24h, Over Rev and Super Touring Car Championship, and each raced (Manx TT's menu offers two, Virtual-On's game takes two); the other games' use of the register was not checked.
- Virtua Cop 2's stage select (#46): the "SHOOT TO SELECT" text is drawn in front of the city, and Last Bronx's character select shows the chosen fighter where a green block was. Where tilemap plane A's low-priority pixel is opaque it now hides plane B's high-priority one, and stays under the 3D (`docs/hw/tilemap.md` section 3; a rule inferred from these two screens, the only ones in 31 games' sampled frames where it changes the picture).
- `make provenance-check` (part of `make check`): fails when a file cites another emulator's source. The hardware docs and the defect log that predated the clean-room rule were re-derived or marked unconfirmed; none is left on its baseline.

## 0.21.0-rc3 (2026-12-17): the host's settings in every linked game, a closer network sound queue

A third release candidate for network link play. Everything in 0.21.0-rc2 is in it, and an rc2 machine and an rc3 machine still play together (the protocol stays 6). Benchmark hashes, save states and single-player audio are unchanged.

- Network link play: the host's own settings now reach the other machines for every game, not the EEPROM games alone. Daytona USA (and its variants) and Virtual-On started every machine from the game's default record, ignoring the host's difficulty, rival arrow and coin settings; the host's `io-settings.bin` and `sram.bin` are now sent as `eeprom.bin` always was, with free play and each machine's role and car number put in as before, and Super GT 24h also takes its coin settings from the host's `sram.bin`. A file that is missing, of the wrong size, a record of another set or version (Daytona's variants keep versions 4 and 3 against the parent's 2), without the game's marker or with a bad checksum is not used: that part starts from the game's default settings and the log says why. Nothing is written to a client's own files. The protocol stays 6: a 0.21.0-rc2 client already loads whatever settings the host sends into the game's own store, so it joins a new host. `link-net --eeprom FILE` takes the file of any store and refuses one that is not the game's (`--fallback` uses the defaults as the player does), `link-net --write-settings FILE [--base-byte OFF:V]` writes a test's file from the manifest's default, and `make link-net-test` has the joiner of Daytona and Virtual-On run the host's file (its hash equals `link-run --eeprom` of the same file, and not the defaults'), with a damaged file refused and, with `--fallback`, the defaults used.
- Test fault injection for network link play models Wi-Fi better: burst loss, reordering, stalls, conditions that change over a run (`;`-separated phases) and the presets `wifi-good`, `wifi-busy`, `wifi-bad` and `wifi-spiky`, for `REMODEL_NET_FAULTS` and `remodel link-net --faults`. It is seeded (the same seed and sends at the same times give the same faults; a live run's timing is its own); a spec that does not parse is reported and the run goes on without faults. `make link-net-test ONLY="wifi-presets wifi-phases"` checks that the hashes still equal `link-run`'s. The syntax is in `docs/play.md`, "Test hooks".
- Network link play: the sound queue's floor is adaptive, 58 ms to start (it was a fixed 80 ms), so sound cues sit closer to the picture. It goes to 80 ms on an audio underrun or a lockstep hold of more than 3 frames (trouble in the first 10 s of a session is left out), stays there a minute after the last, then steps back down by 10 ms every 30 quiet seconds. `--perf-log` prints an `audio floor` line at each change; `REMODEL_TEST_NET_AUDIO_MS=N` is a test hook that fixes the floor. Single-player audio is unchanged.
- Network link play no longer writes other players' names (by default their login names) into `play.log`, `perf.log` or `net.txt`, so report zips attached to public issues do not carry them: the session-start and ended lines use P1 to P8 like the verdict and delay lines. The on-screen lobby, badge and toasts keep names.

## 0.21.0-rc2 (2026-12-17): linked games at full speed, network play on one clock

A second release candidate: linked Daytona USA ran its game logic at half speed (#45's "slow motion"), and network link play paces every machine on the arcade's clock and says when the link is wrong. Everything in 0.21.0-rc1 is in it. Single-player benchmark hashes and save states are unchanged; linked state hashes change (below).

- Linked play: Daytona USA (and its variants) ran its game logic at half speed in a linked race, so its timers, attract and car movement took twice as long. The board's heartbeat bit (bit 7 of `0x1A14002`) now changes a short way into each frame, after the vblank handler's read and before the main loop's poll, in emulated cycles (`docs/hw/link-board.md` section 10.2 and the per-title table in 10.8). Network link play moves to protocol 6, so a build with the old timing and a new one refuse each other at set-up with the version message instead of running at different rates. Linked state hashes of the titles that read the bit change (Daytona, Sega Touring Car, Virtual-On and others, see 10.8); single-player benchmark hashes and save states of single machines are unchanged. Linked save states from older builds still restore but run with the new link timing.
- Network play: a badge replaces the status line (the cause in red and "F7 for detail" when the link is wrong, absent beside the overlay when it is fine), the Full overlay gains a Network section (verdict, delay, held share with a strip of the last ten seconds, round trip, and the machine that is ahead or slow), and a report of a network game holds `net.txt`. The verdict names a machine that runs ahead, one that is too slow, or the network; `--perf-log` adds `net`, `netpeer`, `delay` and `net verdict` lines. Nothing is said for the first 10 seconds of a session, or about a steady offset the schedule slip is still correcting; the logs name the other players P1 to P8; `--shot` draws the badge but not the F7 overlay.
- Network play (#45): every machine paces on the exact arcade clock whatever its display, so a 60 Hz player and a 120 or 170 Hz one no longer wait on each other at every frame, climb to the longest input delay or run their audio dry about once a second. The Automatic delay ignores holds from running ahead and the first 300 boundaries of a session; audio follows a sustained shortfall of frames. `--perf-log` prints the network line (pacing, holds, audio step, queue, delay), retried frames are not counted as repeats, and the service and test inputs are let go as the pad's operator mode is.

## 0.21.0-rc1 (2026-12-16): faster Model 2B games, fewer first-use stalls

A release candidate: the copro now runs behind the main CPU (below), a change to how the emulation is scheduled that wants playing before 0.21.0. Every benchmark hash and save state is unchanged.

- Games run faster on the CPU, Model 2B most (`docs/performance.md`): the geometry processor runs behind the main CPU and catches up only when the CPU could see its work, and compiled blocks run on into the next without returning to the dispatcher. Zero Gunner 2 and Pilot Kids about 3 times faster (their geometrizer program now runs natively, as other 2B games' already did), Fighting Vipers, Sega Ring Fight (`schamp`), Last Bronx and Behind Enemy Lines 1.2 to 1.3 times, most others 1.05 to 1.2 times.
- Fewer stalls the first time a setting is used: GPU pipelines a setting will need (smooth shading, a texture pack) are built ahead on their own thread. With a cold driver cache Sega Rally's first lit frame took 158 to 525 ms to draw on an Iris Xe; now 8 to 41 ms (`docs/play.md`, "Pipelines ahead of their use").
- Cheaper drawing: a redraw of the same game frame reuses the 3D layer already drawn, and the texture filter reads each texel's word once (on an Iris Xe, Daytona USA at 1080p went from 9.8 to 6.2 ms a frame).
- Photo mode's history no longer writes a save state on the game's thread each frame: it keeps a copy of the machine and saves on its worker.
- Sound: the sound programs' words are read whole (the same sound, a little cheaper).
- New: `make perf-check` (`remodel-play --perf-check`), an unattended 7 to 8 minute performance check of a machine that writes one file to send back with a report; it opens fullscreen windows. `make frame-cost` measures what each frame of a scripted run costs. A performance report's `pacing.txt` lists the worst late redraws and where their time went.

## 0.20.0 (2026-12-14): steering feel, variable refresh, high scores kept, colour fixes

Everything since 0.19.2. The three release candidates below (0.20.0-rc1 to rc3) have the details; the list after this one is what changed since rc3.

- Steering feel for pad sticks (issue #41): Direct, Smooth (now the default), Arcade or Custom, on a new Steering and rumble page (Steering, Pedals, Sticks, Rumble tabs).
- Variable refresh for G-Sync and FreeSync displays (Display tab, `--vrr`): each game frame is shown once, at the game's own 57.5 Hz.
- Performance overlay (Esc menu > Display, F7, `--overlay`), off by default.
- Backup SRAM is kept between sessions for every game (`sram.bin`): Sega Rally's records should no longer reset (issue #43).
- Colour fixes: Sega Rally's Forest sky arc (issue #44), and the dark tile colours of Daytona USA, Desert Tank and Virtua Cop.

Since rc3:

- Daytona USA, Desert Tank and Virtua Cop (the original Model 2 board): tile colours (the sky, the HUD) no longer lose their dark components. The game builds its colours over a black pedestal that reModel takes off the whole frame; the 3D layer carries the pedestal through the game's tables, but tiles were drawn from the palette's own values and lost every component under about 12 of 31 (Daytona's sky was flat blue). Tiles now go through the game's tile column on this board, so the sky is a gradient. The look on real hardware is unconfirmed.
- Sega Rally: the dark blue arc along the top of the screen in the Forest stage (issue #44) is gone. The sky's backdrop is a tile-layer colour that the game builds to match the top of its 3D sky ring; reModel drew it from the palette's own values instead of through the game's colour table, so it came out darker than the sky. Tile colours now go through the table where it is a curve (Sega Rally and Sega Touring Car): the HUD's reds (tachometer band, headings) are a little more orange than before.

## 0.20.0-rc3 (2026-12-14): high scores kept, Smooth steering by default

- `--perf-log` with variable refresh: a redraw is judged against the game frame (late over a frame plus a refresh, plus a quarter), not the display refresh, so a clean run no longer logs a `gap` line per frame; the wait for the next frame is its own part, "waiting for the frame", not "drawing"
- Smooth is now the default steering feel for pad sticks, chosen in a playtest (it was Direct). A feel you picked yourself is kept; wheels and keys are unchanged.
- Backup SRAM is kept between sessions for every game, in `sram.bin` beside `eeprom.bin`, as a cabinet's battery does: Sega Rally's high scores and best times should no longer reset each time the game is closed (issue #43: a scripted race changes the SRAM and not the EEPROM; the record bytes themselves are unconfirmed). Every game's SRAM is kept; whether a given game's scores last depends on where it keeps them (SRAM: kept now; EEPROM: always were; work RAM cleared at power-on: lost, as on the cabinet), and only Sega Rally has been checked. A save state holds the SRAM too: loading an older slot brings back that slot's records. Games that keep an I/O board file (Daytona USA, Desert Tank) keep both files. Factory settings deletes it. Link play, network play, scripted and replayed runs and the preview do not use it, and the benchmark hashes are unchanged.

## 0.20.0-rc2 (2026-12-14): steering and rumble page, variable refresh

- New setting, Variable refresh (Display tab, or `--vrr [on|off]`), for G-Sync and FreeSync displays: the game runs at its exact speed and each game frame is presented once, as it is made, with no repeats or in-betweens, so the display's refresh follows the game (about 57.5 Hz) instead of staying at its top rate. The performance overlay shows the present rate ("VRR 57.5 Hz"); in `--perf-log`'s status line `fps` is the present rate.
- The Controls page opens on the Pad tab when a pad is connected, instead of the game's wheel or gun picture.
- Steering and rumble is one page now, in four tabs: Steering (Feel first, with a line on what it does, the live Stick and Game gets bars and, for Direct and Custom, the dead zone, sensitivity, curve, smoothing and Custom's two rates), Pedals, Sticks and Rumble. It replaces the Controllers page of System settings, which had thirteen tuning rows above Rumble, and the tuning card under the Controls page's picture, which had the steering Feel row: the picture now has the room, with a one-line summary of the steering feel and rumble and a **Change** button, and the footer button reads **Steering and rumble**. System settings sets the defaults for every game; from a game's Controls page it is that game's own, as before. LB and RB switch tabs.

## 0.20.0-rc1 (2026-12-13): steering feel, performance overlay, code clean-up

- The command line (`remodel scene` and the other tools that keep local copies) now finds the player's data folder: a portable install (`portable.txt`) and RecompLauncher's `RECOMPLAUNCHER_DATA` folder are used as the player uses them, not only `out/` and the user's data folder. `REMODEL_DATA` still overrides. Network link play's "player left" notices now show as the menu's toasts.
- Performance overlay (optional, off by default): Esc menu > Display > Performance overlay (Off, Compact, Full, with a Corner row), F7 while playing, or `--overlay off|compact|full`. Compact is one line in a top corner: a status dot, frames a second against the game's 57.52, speed, mode (Exact, Smooth, Run-ahead N), present mode and refresh rate. Full adds late and dropped frame counts (late: a picture later than healthy pacing makes it, a game frame plus a display refresh; dropped: game frames due on the game's clock that never ran, so a 60 Hz display in Exact mode reads zero), a graph of the last 240 frames (emulate and draw stacked, GPU time and the frame gap as lines), a 10 s histogram of frame gaps with its 99th percentile, and the audio queue against its aim, underruns, pitch ratio and sample rates. F7 is now one of the keys games cannot bind. Not drawn in photo mode, `--shot`, link play or under the menu; it reads the same counters as `--perf-log`, whose output is unchanged, and does nothing to the game. The GPU line needs the overlay on at start (or `--perf-log`), and its timestamps cost nothing once the overlay is off.
- Steering feel for pad sticks (issue #41): a Feel row on a driving game's Controls page, Direct (how steering always read, still the default), Smooth, Arcade or Custom. Smooth and Arcade limit how fast the steering follows the stick (10 and 16 frames to full lock, 6 and 8 back to centre; a move smaller than a step passes straight through) and skip the game's own dead band, which Daytona's manifest now records (5 steps), so the first movement past the dead zone steers instead of sitting under about 21% of the stick. Custom is Direct's own rows (dead zone, sensitivity, curve, smoothing; a preset never rewrites them) plus Turn in and Return rows. F6 (Select + B on a pad) flips the running game between its feel and Direct with a notice; it is not saved. The live bars show what the game gets. Wheels, keys and the recorded values are unchanged; `make steer-feel` prints the numbers from synthetic stick traces.

## 0.19.2 (2026-12-13): Display settings in the Esc menu, raw controller dump

- Raw device dump, for wheels and other devices the player cannot bind yet (issues #39, #22): the Controller check's raw view and `controllers.txt` now list every connected device with its name, USB id, uuid and how gilrs maps it, and every element with its native code, what gilrs called it (including `Unknown`, and an axis such as a pedal delivered as a trigger button), the range of values seen, its value now and how often it changed. `remodel-play --joy-dump [SECS]` (`make joy-dump JOY_SECS=N`) opens no game and no window and prints every raw event for 20 s (or SECS). Nothing is bound or mapped differently yet.
- The Esc menu reaches the Display settings (issue #40): its SETTINGS group is now Picture, Display (showing the aspect), Controls and Sound and speed (showing the volume and speed). Display opens the settings page on its Display tab (aspect, HUD on wide screens, bezel, fullscreen); Sound and speed opens it on the Sound tab, with Speed and latency and More as the tabs beside it. The menu has the same number of rows as before.

## 0.19.1 (2026-12-13): Virtua Cop 2 stage 1 music, live replay

- Virtua Cop 2: stage 1's background music now plays (issue #30). The game queues its sound commands in a small ring and the transmit interrupt could fire between two stores of the queue code, so the second command queued in a frame was lost, and stage 1's music is the second. Other lost commands (a stage's second voice, the stage select fade-out's follow-up) come back too.
- Live replay of recordings (issue #31, stage 7): `remodel-play --replay FILE [--events frame|wall]` (`make replay-live RECORDING=FILE`) plays a recording back in the real player with its real presentation and pacing and `--perf-log` (`NAME.live-STAMP.perf.log` beside it), applying its inputs, cheats, start state, loaded states and menu, setting, window and fullscreen events as the menu would, either at their game frame (default) or at their recorded time; every state hash is checked as it goes and a wrong one is flagged `diverged` in `play.log` and the perf log, with exit code 1. `make replay-live` runs on a private headless sway with a data folder of its own (`tools/headless-sway`, usable for any command). New recordings carry `first-frame-wall` in their header.
- Recordings keep player events (issue #31, stage 6): the menu opening and closing, setting changes, fullscreen and window size, saves, loads and resets are `e` lines that `remodel recording info` lists, and a cheat turned on or off is recorded and replayed exactly instead of ending the recording (recordings with a cheat are format version 3; older ones read as before, and an older build refuses a version 3 file with its version message). Exact replay applies the cheats and carries the rest for live replay.
- Recordings can start from a saved state and keep going through loads (issue #31, stage 5): `make record START=resume|quick|slotN` (`remodel-play --start-from`) starts from Continue, the quick save or a slot, and a state loaded while recording is kept instead of ending the recording; the states are written beside it as `NAME.start.save` and `NAME.loadN.save`, and `remodel replay` loads them and checks their hashes. Recordings without either are still format version 1.

## 0.19.0 (2026-12-12): rumble, report a problem, graphics fallback, record and replay

Everything since 0.18.7. The three release candidates below (0.19.0-rc1 to rc3) have the details; the list after this one is what changed since rc3.

- Controller rumble from the games' force feedback commands (issue #25), off by default: System settings > Controllers has Rumble, Rumble strength and Test rumble, and the Esc menu's Controls page has a Rumble button for the game being played. Not on macOS, where the controller library can't drive the motors yet.
- Help > Report a problem (issue #32) builds a zip to attach to an issue: the logs, which ROMs the game ran from (each chip's SHA-1 and CRC-32), the game's own settings, a frame, pacing figures and a controller check. Text files have the home folder and user name removed.
- A start that crashes in the graphics driver recovers (issue #26): the player tries each graphics API in turn and remembers the one that works.
- Recording and exact replay of a played session (`remodel-play --record`, `remodel replay`).
- Sound: the Esc menu and photo mode no longer run the sound queue dry, and the pitch no longer sags when the screen redraws much faster than the game. `--present` sets the present mode; `--perf-log` also writes to a file.
- Wide views: Daytona's right-hand HUD and the game's sliding lines of text stay together at the edges.
- Light-gun aim (issue #34): Behind Enemy Lines with a blank EEPROM and Rail Chase 2's gun on the stick channels.

Since rc3:

- Rumble is a page of System settings now: Controllers gets Rumble (off or on), Rumble strength (Auto, which is 70%, then 10% to 100% in tens) and Test rumble (half a second at the chosen strength on the pad that would get the game's rumble, with Rumble off too), in the launcher's System settings for every game, and for one game from the **Rumble** button on its Controls page (Esc menu > Controls, beside Controller check; the Esc menu itself gets no new row, so its fullest list still fits at 720p). A line under the rows says which pad gets the rumble, whether the game sends force feedback the player decodes, or that no connected controller can rumble; on macOS the rows are greyed, as gilrs has no rumble there. Turning Rumble on takes effect at once, in a running game too: the force feedback thread, which sends zero rumble to every pad 20 times a second, is started when first needed (a second gilrs that only rumbles) instead of only at start-up, and kept until the player quits (gilrs 0.11 cannot stop that thread, and dropping the instance leaked it: it kept sending zero rumble, and each rebuild added another that could weaken or flicker real rumble), so after rumble is first used in a session the thread runs to the end of the process; the rumble effects themselves stop when nothing wants them.
- Fixes found before the release. Report a problem: `system.txt` no longer says every file has the home folder and user name removed (the crash and hang dumps are binary and are not); the dump's description says what a dump holds (stacks and thread state, not the heap); `perf.log` is this run's file or the newest `GAME-...` log of the report's own game, never another game's or a stranger's; the ticks you set survive the controller check and Back; the Windows "show the file" button selects the file when the path has spaces; and the ROM sources are recorded only once a game has started. In the browser, a pad no longer aims `rchase2`'s stick-aimed reticle off centre. The HUD split of a game is clamped to the screen (no game has one outside it today). `--record` refuses the games whose gun aim is counter-read (`hotd`, `gunblade`, `vcop`), as `remodel replay` does, instead of making a recording that cannot replay; docs/replay.md no longer contradicts itself on that or on the `h` lines. `--perf-log` files started in the same second get a `-2`, `-3` suffix instead of truncating each other, and the keep-20 clean-up counts only files named like its own.
- Graphics start fixes. A probe that times out (10 s, a slow machine with a virus scanner on every child) is logged but no longer counts as a crash, and the list of APIs to try is never empty: when every probe failed, all are tried anyway, crashed ones last (before, nothing was tried and the player stopped, where 0.18.7 just started). A start where a probe timed out records no known-good API. A `gpu_backend` saved by a fallback is marked in `gpu-start.txt` (`saved`), so a later start that dies on it falls back again; a value set by hand stays authoritative. A clean exit before the first picture (window closed during a slow start, `--seconds`, `--frames`) no longer leaves the marker at `starting`, which the next start read as a driver crash.

## 0.19.0-rc3 (2026-12-12): report a problem: ROMs, game settings, frame, pacing

- Help > Report a problem gets four more things. The game's own settings: `eeprom.bin` and, for a game that keeps one, its `sram.bin` or `io-settings.bin`, from the game's folder in the data folder (the test menu's difficulty, credits and link type, and the high scores); binary, not redacted, and never ticked to begin with. `system.txt` says which cheats are on and which were on earlier in the session, and which save states were loaded (a slot, the quick save, or Continue), since either changes how a game plays. `frame.png`, the game's own frame (640x480, without the menu or bezel) taken when the report is opened, ticked for the Picture kind and optional for the others. `pacing.txt`, a summary of the session kept without `--perf-log`: time run and paused, the time between redraws and the host's time per frame (median, p95, p99, worst, from fixed-size histograms), frames emulated over the game's frame period, redraws over 25 and 50 ms, and audio underruns. The settings, picture and pacing files are listed greyed when there is nothing to attach (the launcher, or no settings saved yet).
- Help > Report a problem: `system.txt` now says which ROMs the game ran from: the set (and its parent for a variant), then each chip with its SHA-1 and CRC-32 (what ROM catalogues list a dump by, so a report can be matched to a known set or dump), the file or `zip:member` it was read from, and whether it is the known-good dump, was found under another name by its content, or is a different dump used anyway. `play.log` gets a one-line summary (`roms`) at each game start. A report on how a game plays (issue #36, Sega Rally's opponents) could not say which version or dump of the game it was about. Chip names, file names and hashes only; no ROM data goes in.

## 0.19.0-rc2 (2026-12-12): rumble, graphics fallback, pause pacing, HUD at the edges, gun aim

- Wide views, HUD at the edges: `daytona`'s POSITION box no longer drops back to the middle for a moment in a crash. When the speed gauge's text grew over the HUD split column, the split was switched off for that frame and POSITION joined the gauge; the split now moves to the nearest clear column within three cells (and a line of text across it joins only its own rows). Seen in the `wall-throw` tour (13 frames in 1000). Rendering only.
- Wide views, HUD at the edges: a line of text the game slides across the screen is no longer pulled apart. The HUD's elements went to an edge by the third of the screen they were in, so a line whose words fell in different thirds (Top Skater's `CREDIT      0` and `INSERT        COIN(S)`, as they slid in during attract mode; trick names the same way) came out with a wide gap or in two places. Pieces of at most three cell rows with at most three blank cells between them on a row are now one line and go by the third of its centre; a line across the whole screen stays centred, and a taller piece (two stacked lines, a logo) takes a word beside it only across at most two blank cells and the word goes with it, and a table (a ranking's rank, name and time columns) keeps its columns: joins that would put two pieces of one column in different thirds are undone. Daytona's POSITION/gauge split is as before. Checked on all 32 games' attract and coin-start runs at 16:9 against 0.19.0-rc1's grouping. Rendering only: only frames that showed a split line change (docs/play.md, HUD at the edges).
- Issue #34, shooting games whose crosshair or reticle never moved (Steam Deck with a Wiimote on a DolphinBar, which shows up as a mouse): two separate causes, both fixed. `bel` (Behind Enemy Lines): the game's blank EEPROM holds no gun calibration (the guns' lower stops are left at `0xFF`) and the game then draws its crosshair stuck at the lower-left corner whatever the guns read, for every player with a mouse; a cabinet's operator calibrates in the test menu. The player now starts `bel` from the game's default record with the stops calibrated to the ADC's whole range (which the manifest's ranges assumed), also in an `eeprom.bin` saved by an earlier version that still has the blank stops, and in the browser; a calibration made in the test menu is never touched (`romset::gun_cal`). The CLI's `run` and the benchmarks still start blank, so no hash moves. `rchase2` (Rail Chase 2): it had no gun in its manifest, so a mouse or pointer did nothing and only the pad's left stick or the arrow keys moved the reticle. A pointer now drives player 1's stick channels (reticle mapping measured on the first stage: it lands within 2 pixels of the pointer; `Gun::x_knee` and `y_knee` carry the bend at the stick's rest), and the stick or keys win while held off centre. Surveyed: `gunblade` follows the aim from a blank EEPROM (two scripted aims draw different pictures; it writes its own calibration), `hotd`, `vcop` and `vcop2` read the aim through the gun board's counters (the same pointer path as before; not re-run), and `desert`, `skytargt`, `pltkids` and `zerogun` have no pointer aim. Not tried with a real Wiimote or DolphinBar (none here): scripted aims only. docs/games/bel.md ("a blank EEPROM leaves the crosshair stuck"), docs/games/rchase2.md ("Aiming with a pointer"), docs/play.md.
- `--perf-log` notes a resume from a pause (the Esc menu, photo mode): a `resume` line (how long it was paused, the clock reset, the audio queue and step) and then a `resume +N s` line a second for six seconds (redraws, frames run, redraws that ran none or several, the audio step's and queue's range), for the report of odd frame pacing after unpausing. Finding, from the Daytona 4K fullscreen Fifo runs on this NVIDIA card: after a pause of a few seconds the GPU is in its idle power state (P8, 300 MHz) and the first ~0.4 s of frames take 30 to 40 ms of GPU time instead of 10, so redraws come every two refreshes, the game drops frames it cannot catch up (capped at 2 a redraw), the audio runs dry, and the rate control then bends the pitch (down to -170 cents, then +17 for seconds as the refilled queue drains); a pause of 0.3 s shows none of it. Fixed by keeping the GPU at speed: the Esc menu over a paused game now redraws every refresh instead of resting (about 11 ms of GPU time a frame at 4K, and the card stays in a higher power state, while the menu is open), which removes the stall, the dropped frames, the underrun and the pitch dip at resume; and audio starts again after an underrun at one queue target, not two, so the refill no longer leaves seconds of raised pitch. `REMODEL_TEST_STALL=MS@SECONDS` and `REMODEL_TEST_PRIME=N` are test hooks (docs/play.md, "Frame pacing after a pause").
- Wide views, HUD at the edges: `daytona`'s radar frame no longer comes apart. Since 0.18.1 the map and CONDITION box went to the edge while the radar's dark square and its top corners stayed one step in, beside the POSITION box. The corners now go out with CONDITION (this game's HUD elements are split a row finer) and the square and its car marker go with the map. Rendering only; no other game's picture changes.
- Wide views, HUD at the edges: `daytona`'s right-hand HUD now goes to the right edge as one unit. Since 0.18.1 the map and CONDITION box went to the edge while the radar's dark square, its top corners and the POSITION box (joined to the speed gauge by the HUD's grouping) stayed one step in, so the column looked pushed to the left and came apart. The radar corners are split off a row finer, POSITION is split from the gauge at a column the game's HUD data names (the gauge stays centred), and the dark square, its car marker and the map move by exactly the whole-pixel amount of the tiles around them. Rendering only; no other game's picture changes.
- Graphics start for issue #26, within one start. When nothing is known to work on the machine (a first start, a start that died in a graphics step, or on Linux a change of graphics hardware), the player first probes each API in a child process (`remodel-play --gpu-probe API`, hidden: instance, adapter and device, nothing on screen, 10 s limit), so a driver crash such as the Intel Vulkan access violation only kills the probe; the first API that passes is used and kept in `gpu-start.txt` as known-good with the GPU and driver, and later starts skip the probe. An API with no adapter, a refused device or a surface it can't present to no longer ends the start: the next API is tried in the same process. Every attempt is one `gpu` line in the log (API, no adapter, device error, crashed with exit code or signal, timed out, or OK with the adapter and driver), then a line with the API in use, and when none works the error lists each attempt. `--gpu-backend`, `WGPU_BACKEND` and a hand-set `gpu_backend` skip the probe; the next-start fallback stays for a crash after a probe passed. Report a problem's `system.txt` has a "Graphics start" section: this start's attempts, `gpu-start.txt` before and after, the known-good record, and `gpu_backend` with how it was chosen. `REMODEL_TEST_NO_ADAPTER=API` and `REMODEL_TEST_CRASH_AT="probe device:API"` (also `probe instance`, `probe adapter`) simulate failures for testing.
- Controller rumble, stage 1 of force feedback (issue #25). Off by default; `force_feedback = rumble` in the settings file (per game or for all games) turns the games' force feedback commands into gamepad rumble on Linux and Windows (no macOS). Decoded: Sega Touring Car Championship and Indy 500 (a level and a side a frame), Sega Rally (same family, other numbers) and Daytona USA (short pulses); every reading is a guess from scripted runs, not checked on a cabinet or with a pad. `ff_gain` (auto, or 0 to 100; auto is 70 times a per-controller-family multiplier, all 1.0 for now) sets the strength. `--force-feedback`, `--ff-gain` and `--ff-log FILE` (the bytes, what they decode to, the motor levels) are the command-line forms. Rumble stops in the Esc menu, photo mode and the launcher, when the game ends and when the pad goes away. With the setting off in every layer, gilrs' force feedback thread is not started, so nothing is sent to any pad. No menu page yet; docs/force-feedback.md and docs/play.md, "Rumble".

## 0.19.0-rc1 (2026-12-11): report a problem, record and replay, perf tooling

A release candidate: a pre-release for trying before 0.19.0. Nobody has played it on real hardware yet. The parts most worth checking are the audio pitch in normal play, the sound around the Esc menu, Report a problem, and on Windows the graphics fallback at startup.

- Report a problem, in the player (issue #32). Esc menu > Help > Report a problem, and the last group of the launcher's System settings, take three steps: what went wrong (crash or freeze, slow, picture, sound, controls, something else), what goes in the report (each file with its size, a View of the exact text, a switch), and a saved zip, `<data>/reports/report-GAME-YYYYMMDD-HHMMSS.zip`, with `play.log`, `play.prev.log`, `crash.dmp` and `hang.dmp` if present, the game's settings, the last `--perf-log` file, the controller check and `system.txt`: reModel version, OS and version, CPU, RAM, graphics card with backend and driver version, present mode, displays, window, audio device, controllers (name, GUID), how the player was started and the data folder. The home folder and user name are replaced with `~` in every text file (dumps are binary and not redacted; the page says so). Open GitHub issue opens the bug form with version, kind, game, system, graphics card and how it was started filled in; Show the file opens the folder; Copy summary copies `system.txt`; the web address can be shown for a machine with no browser (no QR code). Nothing is uploaded. The bug form now asks for the zip and makes "Does it happen again?" required.
- Controller check (Controls settings > Controller check, and the Report's Controls kind): counts per button of the game the presses, those held a game frame (17 ms) or more and those shorter, which can fall between two reads of the inputs and never reach the game; per device the events, events per second and, in Raw events, every button and axis id with press lengths and ranges; and says when two devices deliver the same press (a Steam Input virtual pad beside the real one) or a pad sends keys. The Esc menu's HELP group adds 60 points to its longest form, which now scrolls at 720 points when a game has cheats, players and an operator menu.

- A start that crashes in the graphics driver (issue #26: an access violation in Intel's Vulkan driver on Windows, where only `--gpu-backend gl` worked and RecompLauncher passes no arguments) now recovers on its own. The player keeps `gpu-start.txt` in the data folder (RecompLauncher's included) while the graphics start, and marks it done after the first picture. A start that died there makes the next one try another API (Windows: DX12, Vulkan, GL; Linux: Vulkan, GL; macOS has none), logs which and why, and saves the one that works as the new `gpu_backend` setting in `play-settings.txt` (`auto|dx12|vulkan|gl|metal`, which can also be set by hand). `--gpu-backend` and `WGPU_BACKEND` still come first and are never changed; after every API died it returns to automatic and stops trying. `REMODEL_TEST_CRASH_AT=STEP:API` aborts at a graphics step, for testing. No menu entry for the setting yet.
- Recording and exact replay of a played session (stages 2 to 4 of docs/replay.md). `remodel-play --record [NAME]` (`make record GAME=`) plays a game from power-on and writes `NAME.rmrec` to `out/GAME/recordings/` (the data folder's `GAME/recordings/` outside a source tree): the input bytes of each frame, written on change, and a state hash every 600 frames (`--hash-every N`). It also writes the `--perf-log` as `NAME.perf.log`, and your EEPROM as `NAME.eeprom` when it is not the factory one. It is refused with run-ahead and link play, and a game started from Continue or a slot (those, and player events, come later). `remodel replay FILE` (`make replay RECORDING=`, `make replay-check` for every recording) runs it again headless, checks every hash, and exits 1 with the 600-frame window on a divergence. `remodel recording info|from-tour|to-tour` convert between tours and recordings (the benchmark tour as a recording ends on its line in `tools/expected-hashes.txt`). Light-gun games whose aim is not in the input bytes (Model 2C's gun interface) and gzipped recordings are not supported yet.

- `--perf-log` also writes its lines to a file of their own, `<data>/perf/GAME-YYYYMMDD-HHMMSS.log` (the `machine` header first; the path is printed at the start and the end; the last 20 are kept), or to the file named in `--perf-log FILE` / `--perf-log=FILE`. `make perf-log GAME= SECS=` runs a game from power-on with the coin-start input and leaves one. The terminal and `play.log` are unchanged.

- `--present fifo|mailbox|immediate|auto` sets the present mode (the `REMODEL_PRESENT` variable still works; the flag wins), to tell a compositor that holds the swapchain's buffers from a slow GPU: fifo waits for it, mailbox does not. `--perf-log` now also logs the surface once at startup (present mode, frame latency, window size, fullscreen or not; wgpu 30 does not report the swapchain's image count, and the line says so) and again whenever the window's size or fullscreen state changes; times the GPU's own work per frame with timestamp queries where the adapter has them (`gpu N ms` in `gap` lines, mean and max in `draw phases` and `status`); and counts in each `status` line the surface acquires that waited more than a refresh, with the longest, so a stretch of 42 ms acquires shows at a glance.
- `--perf-log` is easier to trust and to read. Every line starts with the seconds since the player started (`[  123.4s]`), so a stall can be matched to what the player was doing. The Esc menu's 500 ms idle wait is no longer logged or counted as a redraw gap (a wake that comes late still is), so the `redraw gaps` summary and its `worst` list show real stalls only, with one entry for redraws late for the same reason at the same frame.
- `--perf-log`: the first `long draw` line no longer shows the phase totals of everything drawn before it (thumbnails, the launcher's previews were timed too and never reset). A `long draw` line now appears only for a draw longer than a refresh, or after the `gap` line of a redraw it delayed. `gpu memory` is logged when the allocations move by 16 MB (or by 5% if that is 8 MB) or the named buffers change, not every few seconds. An idle launcher no longer prints `status` lines, and the `display` line waits until the monitor is known instead of printing `an unknown monitor` first.
- Opening the Esc menu, or photo mode, no longer runs the sound queue dry. The game stops there but the audio device kept playing, so the queue emptied within a tenth of a second, an `underrun` was counted, and on resume the output went silent while the queue refilled to its target. The device now plays silence and holds the queue as it is while the game is paused, so the sound carries on from the same place at resume, and the rate control starts again from the game's own pitch. Loading a slot also marks the (cleared) queue as unfilled, instead of counting an underrun on the first callback. On a headless run with the menu opened and closed eight times in 55 s: 4 underruns before, 0 after.
- The audio pitch no longer sags when redraws come much faster than the game's frames (`REMODEL_PRESENT=mailbox`, 100 to 400 redraws a second). The rate control compared the game's frames run (whole numbers, each up to a redraw late) with the frames due over each redraw's time (smooth); the two beat against each other by several percent, and since the pace is clamped to at most 1 only the downward swings counted, so it read as the game running slow, followed it down by up to 3% (-50 cents) and let the queue grow past the 150 ms cap. It now compares the time of each redraw with the time the game really dropped (frames due and not run), so the lumpiness cancels and slowness is still followed. Replaying 10 s of redraw gaps measured under mailbox: pitch down to -75 cents (mean -13) before, 0 after; a 60 Hz or 120 Hz Fifo player is unchanged. `make pace-sim` has the report, and a test per case.

## 0.18.7 (2026-12-11): crash reports, wide-view edge fix

- A crash at startup now says where. The log gets a `starting` line before each startup step (controllers, the game's ROMs and machine, audio, the window, then each graphics step with the adapter and its backend), written straight to the file, so the last one names the step the player died in. On Windows a hard crash (an access violation in the player or a graphics driver) writes its exception code, address, module (the driver's DLL, say), thread and a backtrace to `play.log`, and a minidump `crash.dmp` beside it. Panics already did this. Issue #26 was a crash with nothing after the first log line.
- `--gpu-backend dx12|vulkan|gl|metal` picks the graphics API (the `WGPU_BACKEND` variable did the same, but was undocumented), for a driver that crashes on the default one.
- A wide view no longer draws a bright line down the left edge of the picture on 2D screens (issue #29, `vstriker`'s attract and title at 16:9). The HUD layer was placed on whole game pixels and the base layer on the exact padding, so on a screen whose tiles are all high priority the base (white, for the SEGA screen) showed alone in the first output pixels of the picture. The HUD is now sampled where the base is, in the software snapshots and the GPU compose.

## 0.18.6 (2026-12-10): fewer stalls, lighter menus

- A late redraw no longer costs the game speed when the player is synced to the display (issue #28). A redraw catches up at most 2 frames, and the rest of a long gap's frames were dropped; after a stall of about 50 ms the display shows the queued pictures a millisecond apart, so each stall lost a frame. With stalls every few refreshes the game ran at 83-87% speed and the sound's pitch fell to follow it. Up to 2 frames it had no room for now run in the next redraws, while emulation is cheap (under half a refresh). No game's output changes.
- The sound queue no longer runs dry at a game's start: it starts at 100 ms and settles to what the redraw gaps need within a second or two. Its margin over the longest recent gap now also counts the audio device's own callback period.
- The `underrun` log line says when the audio actually ran dry, what was left in the device's queue, and the longest redraw gap since the last line. It used to give the queue after the next redraw's audio went in, so it never showed the low point.
- `--perf-log` collects what a report on stalls needs. A `machine` line gives the OS and kernel version, the CPU and its threads and cores, and the picture and pacing settings, with no user or host names. Each `gap` line says what was going on (a launcher preview, the menu, the operator bar, the game starting or fading in, run-ahead). At exit it gives a histogram of the gaps and the five worst. A `long draw` line gives the renderer's phases for any draw over 8 ms.
- Run-ahead is never more than the game can use. A setting above a game's maximum, kept from another game or from before, was run in full: it only juddered and cost a game frame of emulation for each frame ahead (about 7 ms a frame in `overrev`, which can use none). It now runs as the game's maximum, the menu shows that, and a game with none runs without it.
- The launcher's previews are kept light, so browsing the menus costs the machine little: they draw the attract loop at the board's own resolution with no smooth motion (they used the game's smooth-motion setting, and drew at the size of their frame), besides no run-ahead, anti-aliasing or other enhancement as before.
- Each game's notes say where it keeps its test-menu settings (EEPROM, the I/O board's record, or backup SRAM). This was observed by running every game, and a test checks the player keeps the same.

## 0.18.5 (2026-12-10): cleaner sound, Virtua Cop settings kept

- Cleaner sound on 48 kHz audio devices, the common case (issue #24): the step that converts the boards' 44.1 kHz sound to the device's rate interpolated linearly, which mirrored every tone above a few kHz into an unrelated one only 10 to 26 dB quieter (an 8 kHz tone gave a 26 dB-down partial at 11.9 kHz). That reads as grit and as notes slightly off key, in every game with bright sound or music. It is now a 32-tap windowed-sinc filter, whose mirrored partials are below -60 dB; the native player and the browser build share it. No game's output changes (it is after the boards; all state hashes match).
- The player's status lines in the log give the pitch the audio's rate control set over each second, when it moved by a cent or more ("pitch -3 to +1 cents"), so a log shows whether the sound was bent to keep up with the game.
- Virtua Cop (`vcop`) keeps the settings changed in its test menu (issue #19). Since 0.18.0 the player kept them in `io-settings.bin`, the I/O board's record, but this game never writes that record back (it saves only to its backup SRAM), so the file was never written and every change was lost at quit. It now keeps the backup SRAM in `sram.bin` as `vcop2` does. Nothing is migrated (the old file never existed for this game). `daytona` and `desert` do write the record and are unchanged.

## 0.18.4 (2026-12-10): render resolution

- Render resolution (issue #14), for mini PCs and older graphics cards: Picture, Advanced has a first row, "Render resolution", that draws the 3D layer with fewer pixels than the screen and scales it up. The choices are the screen's own, 75%, 67%, 50% and the board's own lines times 1, 2, 3, ... (a multiple only while it is smaller than the picture), largest first; the row's help gives each one's real size ("Draws the 3D at 1280×720 ..."). A percentage is scaled up smoothly; a board multiple is scaled up with square, sharp pixels (a sharp-bilinear scale: each pixel is enlarged by a whole number, then scaled down, so only a thin edge is soft). The tiles, HUD, text and menus stay at the screen's size and edge smoothing works at the smaller size. It is the player's setting whatever the style, saved per game and for the system as `render`, and `--render screen|75|67|50|board1|board2|...` sets it for a run. With temporal smoothing on, the same row sets the temporal upscaler's size (50% or more). Settings files and flags from before, which gave temporal smoothing and its size as one value (`temporal = 67`, `--temporal 67`), still read as before: on, at 67%, and are saved as `temporal = on` and `render = 67`. No game's output changes (all state hashes match).
- Picture, Advanced with the comic look on no longer runs the player out of memory (since 0.12.0): the look's two colour settings, Ink colour and Dot colour, had rows whose list of values had no end (a colour has no steps), and the player asked for 128 GiB and was stopped. Those two rows are gone; `look.txt` still sets the colours.

## 0.18.3 (2026-12-10): named threads for crash reports

- Every thread the player starts has a name, so a crash report says which one it was (issue #17: a stack overflow on an unnamed thread in `indy500d` on Windows, not reproduced yet). The geometrizer's thread, the likeliest, now has 8 MiB of stack instead of 2 MiB.

## 0.18.2 (2026-12-10): gears, wall throws and 30 Hz games

- `srallyc` and `daytona` (and its variants), manual gears with Gear + / Gear −: stepping up from neutral no longer skips 1st and 2nd (it went to 3rd), and stepping down no longer skips 2nd and 1st (issue #15). 1st and 2nd share port bits with 3rd and 4th, and the later release of the other gears' buttons raised a bit the current gear held, so the game read 3rd or 4th; releases are now written before presses. The gear keys (Q, W, E, R) were affected the same way. Players only: no other game has a latched lever, scripted `--input` runs and state hashes are unchanged.
- `daytona` (and its variants): a hard hit on a wall or a car no longer throws the car over the barrier, where it stayed stuck for good. The TGP's wall response built its 0.25 from a stale accumulator (the heading), so the push back onto the course came out up to about 60 units instead of 1 to 20: control 0 = 0x10 now clears the accumulator for the next word it executes (docs/hw/mb86234.md, a hypothesis that keeps every other game's results). `make daytona-wall-check` replays a crash that used to throw the car.
- Every game's own memory test was run; all read GOOD now. `dynamcop`, `motoraid` and `skytargt` read BAD on the video board's IC30-33 and IC43, two RAMs only the test uses (now mapped; kept out of save states, so states from before load as they were); `stcc` read BAD on IC29 and IC30, from the TGP's `REP ARx` taking its register from the wrong bits. How to reach each game's test and what it shows: docs/games/<set>.md, "Memory test". `srallyp` (the prototype) still reads IC12 and IC13 BAD (unconfirmed why).
- CONTRIBUTING.md, issue forms for bugs and feature requests, and a Sponsor button.
- `vcop` and `skytargt` run at their own speed: they ran about twice as fast (issue #8). Both select the board's 30 Hz mode (`0x98000C` bit 0, as `vstriker` does) and count their clocks in 30ths of a second, and the mode was honoured only on the 2B board. Sky Target's step rate now matches MAME's, run as a black box (0.47 steps a frame); Virtua Cop's stage-select clock now ticks once a second. Virtua Cop's continue countdown now takes about 21 s: the game stays in the mode for it, though a cabinet's length is unconfirmed (docs/games/vcop.md). `dynamcop` sets the mode briefly at boot only.
- Wide views: the black bars a game draws across the top and bottom of its picture as full-width rectangles now reach the view's edges. In Virtua Striker's replay the bars showed the blue sky at the sides at 16:9 (issue #13). 4:3 pictures and state hashes are unchanged.

## 0.18.1 (2026-12-10): wide HUD fixes and Daytona's memory test

- Wide views, HUD at the edges: the 3D parts of two HUDs move with the rest. `daytona`'s mini map (course outline and car markers) goes out with the CONDITION box instead of staying between the radar and the scene, in every camera and on the Advanced course; `overrev`'s rev counter needle goes out with its dial in the chase and bumper views (issue #5; its window's number depends on the camera, and its clip box moves with it). Two new selections for a game's `hud_element_windows`: the flat polygons drawn at depth 0 (`HUD_SCREEN_POLYS`) and any one-polygon window (`HUD_LONE_BOXED_POLY_WINDOWS`); a moved polygon's clip box now moves with it unless it spans the width. Rendering only: state hashes and the 4:3 picture are unchanged; `srallyc` and `topskatr` render the same pictures.
- `daytona`'s test menu MEMORY TEST now reads GOOD for IC 6 and IC 7 (it read BAD): the test checksums a 2 MB window at `0x2800000` and the two 512 KB chips of the last main data pair filled only half of it, the second half reading as zeros. The pair now repeats through its window, as the checksums in the program show the board does (`Game::last_main_pair_window`; docs/games/daytona.md).

## 0.18.0 (2026-12-10): gamepad shortcuts, operator menu, true black and menus that fit

- Menus fit at every window size (they lay out as a 720-point design, so a 720p window and a 1080p one clip alike): the Esc menu's rows are 36 points high and the Operator menu is a one-line row, so all of it with every optional row, and the version, fits without scrolling; a settings page's help is at most four lines and its region is sized to the page's longest, with several help lines shortened; "<Game> uses the system settings" and **Reset all to system** share a line; scrolling lists keep room round the focus ring, fade the edge where more lies beyond and scroll the focused row fully into view; the Controls page's **Shortcuts** are a tab of their own (Pad | Keyboard | Shortcuts) and the Pad and Keyboard tabs list bindings only; the Advanced page's value column is as wide as its widest value, so values no longer run into the arrows. Unit tests hold the help lengths and the Esc menu's fit. On the Picture page, **Compare** in the launcher (where there is no game to compare) is dimmed with "start a game to compare" and is no stop for the pad, rather than a switch that does nothing; the Screen section's black-level strip keeps its room when the focus leaves it, so the list is never left scrolled past its end with an empty area below the rows; the footer has room for its three-line note, and the hint bar drops Esc's chip while Compare shows the divider's, so it fits at 720p.
- Hang diagnosis (issue #9): `play.log` is now the whole session on Windows too (stdout and stderr copied into it, with or without a console, as on Linux and macOS); a watchdog writes a `hang` line naming the thread, its stage and how long when the main, draw, audio or sound thread stops answering for 3 s (and `hang over` when it moves); the first hang writes `hang.dmp` on Windows; a clean shutdown ends the log with an `exit` line; and the start of the log gains the graphics API, driver and whether the build has recompiled code. The copy of the output to the terminal or front end no longer holds up the player when that stops reading: it loses lines instead (`play.log` keeps them all); before, the player stopped at its next print once the pipe was full. A bug report template and "Reporting a problem" in docs/play.md say where the logs are.
- The black of `vf2` and `fvipers` is black (issue #3, "too bright"): the games build their 3D colour tables over a floor of about 64 of 255, and reModel now takes it off the 3D layer by default, `max(0, v - floor)` with no stretch at the top, where the game's own tables are a clean ramp from one (found from the tables, per channel, with no per-game list; `doa`, `srallyc`, `stcc`, `topskatr` and `lastbrnx` have none and are as before; the original board's `daytona`, `vcop` and `desert` keep their whole-picture pedestal). The floor holds steady through a game's fades. Black level "Game's" now means this corrected picture. `--table-black off` (setting `table_black`) draws the tables as they were. Rendering only: state hashes are unchanged. Unconfirmed on hardware (docs/hw/model2.md §6.1).
- The games' Test and Service (operator) switches have default keys in every game: F2 is Test and F1 is Service (keyboard only: no pad button is bound by default). Press Test in the attract screens for the operator menu (33 of 34 games), Service moves and Test selects (docs/play.md, "Operator (test) menu"). A controls file from before gains them only where Test and Service were not bound (issue #4).
- Gamepad shortcuts: hold Select (Back, View) and press Y for photo mode, R1 for quick save, L1 for quick load, X (twice) for the operator menu; Select + Start opens the menu as before. A chord reaches the game as neither button. Select alone is still the coin, now when it is let go (never while held), so a slow chord does not insert one. The Controls page lists them on its Shortcuts tab (docs/play.md, "Gamepad shortcuts"; issue #4).
- Operator menu, from the pad: an **Operator menu** row in the Esc menu (after Reset game; twice) or Select + X twice ends the game in progress, taps Test to open the game's test menu, and shows a bar along the bottom of the picture. While it is on, d-pad down is Service and A is Test (not the game's), B or Esc ends it, and the rest of the pad is the game's. `zerogun` and `pltkids` move with the stick and fire, so their pad is left alone; `bel`'s hint adds a note about its title screen. Off in network games and link play (docs/play.md, "Operator (test) menu"; issue #4).
- **Factory settings** on the More page (in a game and in the launcher's game settings; twice): deletes the game's `eeprom.bin`, its `io-settings.bin` or `sram.bin`, its resume state and a linked set's own files, and starts the game again from power-on without writing the old settings back. Save slots, controls and reModel's settings are kept. From the launcher it only deletes (issue #4).
- Settings changed in a game's test menu are kept for the games that keep them outside the EEPROM: `daytona`, `vcop` and `desert` (the I/O board's record, `io-settings.bin`) and `vcop2`, `vf2`, `fvipers`, `schamp`, `vstriker`, `von` and `sgt24h` (the backup SRAM, `sram.bin`), written next to `eeprom.bin` when the game stops (quit, Back to games, reset, switching games, a stop signal) and read at power-on. A file the game would reject is ignored. Not written in link play, network play, previews or on free play (issue #4).
- Screen adjustments on the Picture page (issue #3, "too bright"): Brightness (-5 to 5), Gamma (0.80 to 1.40) and Black level (Game's, Deeper, Deepest), over any style and not part of one, in System settings for every game or a game's own, with a strip of 16 grey steps to set the black level by. Also `--brightness`, `--gamma` and `--black-level`, and the web panel's settings. At the defaults every pixel is as before; Compare's arcade original side is not adjusted.
- Portable mode (issue #1): an empty `portable.txt` beside the player (`remodel-play.exe` on Windows, the `.AppImage` file on Linux, `reModel.app` on macOS) makes it keep everything in a `data/` folder beside it, ROM folder default included, instead of `%APPDATA%\remodel` and the like. `RECOMPLAUNCHER_DATA` still wins; if the folder can't be written it warns and uses the platform folder. The startup line says which folder is used and why.
- The Sound page shows one **Volume** row for a game with no separate music board (every game but Top Skater and Sega Touring Car Championship: they play music on the same sound chip as their effects), instead of Effects and a Music row that did nothing. The web settings panel does the same. Settings files are unchanged (issue #6).
- The player quits cleanly when stopped by a signal (SIGTERM, Ctrl-C, SIGHUP; Ctrl-C or the console closing on Windows), as Quit reModel does: the game's EEPROM and resume state are written. Before, Steam's Exit game or a front-end stopping it lost records set since the game started. A second signal ends it at once.
- A game started from the command line (`remodel-play --game ID`: a desktop shortcut, a Steam Deck entry) has **Quit reModel** in its Esc menu, above Back to games, so it quits in one step instead of by way of the launcher. Games started from the launcher are unchanged (issue #7).
- The release README, docs/play.md and the README's quick start say how to start one game from a release download: `--game ID` on each platform, and a Steam Deck entry per game, in its own guide, docs/steam-deck.md (issue #7).
- The interpreter's memory path is faster. A bus read or write inside one memory is a single load or store instead of a loop with a modulo per byte, and a memory whose size is a power of two wraps with a mask. Mirroring and wrap-around are as before. A 600M-instruction coin-start run on the interpreter takes 7 to 28% less host time (Sega Rally Championship 8.9 s to 6.4 s, Daytona USA 10.7 to 9.6, Virtua Fighter 2 16.7 to 15.1, Last Bronx 31.8 to 30.6); runs on the JIT move within noise. State hashes are unchanged.
- Executed-instruction coverage is recorded only when something reads it: `run` with diagnostics on (its `coverage` line and `coverage.txt`) and the link runs' `--coverage`. With `run --no-diagnostics` the `coverage` line and the trace files are left out, as the register access log already was.
- Run-ahead copies only the memory pages written since the last copy, by either machine, instead of whole regions: 4 KB dirty flags on every RAM, set by the bus's writes, the JIT's inline stores (`FastPage` grew a flag pointer) and the link and settings pokes, and all set by a state load. Buffer RAM, which the copro writes behind the bus, is still copied whole. Memory moved per shown frame fell from 3.3-3.6 MB to 0.2-0.3 MB (Daytona USA, Sega Rally, Top Skater, Last Bronx), and the copy step from about 0.9 ms to 0.45-0.7 ms. State hashes are unchanged. `REMODEL_VERIFY_COPY=1` (always on in debug builds) checks each copy against its source.

## 0.17.5 (2026-12-08): lighter launcher and photo history

- Photo mode's history costs less while playing. Save states are packed with LZ4 as the bytes that changed since the one before (every fourth kept whole), on one long-lived worker thread instead of a deflate on a new thread each second. The history's own cost while playing went from about 12 points of a CPU core to 1-2 (with it on, Daytona USA at 1080p takes 41% of a core against 40% with `--photo-history 0`; Virtua Fighter 2 68% against 66%), and its memory from about 68 MB to 61 MB. Scrubbing back reproduces the same frames; the history may reach up to three seconds further back than before.
- The launcher's live preview costs less. Its picture is drawn when the game runs a frame, not again on each refresh between them (carousel at 1080p and 120 Hz: about 9 points of a CPU core less). When the window loses focus, or after a minute with no input, the launcher rests: the preview pauses and goes quiet and the launcher stops redrawing but for twice a second (0% CPU and GPU), until input or focus wakes it.
- With nothing moving but its backdrop (the grid, settings, a carousel with no preview playing), the launcher redraws 30 times a second instead of at every refresh (the grid at 120 Hz: 6% of a CPU core to 2%); input brings it back to full rate.
- Emulation runs faster with the JIT, with no change to what it computes. The i960 JIT no longer works out the time to the next vblank, timer expiry or sound UART event at every block; it keeps it until a timer, an interrupt register, the UART or a vblank changes it. The register access log and Model 2A's TGP call statistics, which only `run`'s report reads, are collected only by the CLI (not by the player), and `make bench` leaves them out with `--no-diagnostics` (together about 10% on Virtua Fighter 2, Daytona USA and Sega Rally, 3% on Top Skater; the interpreter 3-4%).

## 0.17.4 (2026-12-07): idle pause menu

- The Esc menu over a paused game no longer keeps the CPU and GPU busy. It drew the paused game again on every refresh. Now it stops redrawing once nothing changes, until a key, the mouse, a gamepad or the menu's own animations wake it, plus a redraw twice a second to show what finishes in the background. Virtua Fighter 2 at 1080p and 120 Hz with the menu open went from 10% of a CPU core and 36% GPU to under 1% of each. A held d-pad direction's repeat now counts as gamepad input, so it also wakes an idle photo mode.
- Agents: `make hidden-play SECS= GAME=` runs the player out of sight for a fixed time and waits for it, in a folder of its own with its own data folder; `make windows` and `make windows-close` list and close player windows; a project hook refuses hand-typed launches onto hidden workspaces.

## 0.17.3 (2026-12-07): idle photo mode

- Photo mode no longer keeps the CPU and GPU busy while nothing changes. It drew the whole photo again on every refresh. Now it draws it again only when the camera, look, options, frame or window change, and stops redrawing when idle until a key, the mouse or a gamepad wakes it. Held open on a Daytona frame with motion blur and depth of field, the player went from a full CPU core and 48% GPU to under 1% CPU and the desktop's own GPU use. `--photo`'s new `stay=SECONDS` keeps a scripted session open to measure this.

## 0.17.2 (2026-12-06): wide-view skies from ROM

- Wide views: the tile-map skies of more games draw their sides from the game's own panorama in ROM, as Daytona's does, instead of a hard seam beside the 4:3 picture and the map's stale columns repeated. Virtua Fighter 2 (all four versions: the panoramas are in the program ROM's tables, headerless sectors), Behind Enemy Lines and Desert Tank (Daytona's layout), Fighting Vipers (16 sectors a stage, chosen through the second data bank) and Dead or Alive (blocks of 64 columns whose tile base the renderer learns from the map, so only the blocks the game has streamed are drawn from the ROM; `doa` and `doaa`). A view that fits two laps of a panorama that repeats itself takes the lap nearest to where the sky was, and one the game draws over for a moment (Virtua Fighter 2's lightning) keeps where the sky was instead of flicking back to the repeat. Wave Runner's sky (and Motor Raid's), a pair of maps scrolled as one 1024-pixel ring, continues into the other map instead of repeating the near one. `make sky-check GAMES=all` checks every set; 4:3 pictures and state hashes are unchanged. `overrev`, `manxtt` and `lastbrnx` were looked at and show no seam.

- Daytona USA in wide views (16:9, 21:9, 32:9, `--aspect fit`): the cloud sky no longer ends in a hard seam just outside the 4:3 picture and then repeats the map's stale columns. The game keeps its 2048-pixel sky panorama in the data ROM and copies it into plane B's map only a few columns ahead of the scroll; the renderer now finds which part of the panorama the map holds (by comparing columns) and draws the sides from the ROM, so the sky carries on round the picture. On all three courses, in the attract races and in every Daytona version (`dayton93` keeps its pointer table elsewhere in the ROM: `Variant::sky`); `make sky-check` and `remodel run --sky-log` say whether the panorama loads and is found; 4:3 pictures, state hashes and everything else are unchanged (render only; `SkySpec` in the manifest, `model2::sky`; docs/games/daytona.md).

## 0.17.1 (2026-12-06): Sega Rally wide HUD, RecompLauncher settings, VirusTotal scans

- Sega Rally at 21:9 and wider with the HUD at the edges: in the car views (the view button's close-follow views) the rev counter's needle stayed where the dial was in the 4:3 picture, over the car's back, and the car's left-rear piece was dragged to the dial. The game numbers the needle's 3D window by the camera (1 in the dash view, 2 in the car views, which put the car in a window of their own first), and the manifest named window 1, so in those views it moved the car and not the needle. The needle is now picked by what it is, a window of one full-screen polygon (`HUD_LONE_POLY_WINDOWS` in `hud_element_windows`). Render only; state hashes and 16:9 pictures are unchanged (docs/games/srallyc.md). Fixed: the needle is found by its shape, so it follows its dial in every view.
- Player: `play-settings.txt` as RecompLauncher may rewrite it (an INI file) is read the same: `[section]` headers and `;` comments skipped, a byte order mark, CRLF, no spaces around `=`, quoted values (a quoted ROM folder too), `True`, a key twice (the last wins); `fullscreen` is on for `true`, `1`, `yes` or `on`. The same reading applies to each game's `settings.txt`. (Before, `fullscreen = True`, a quoted value or a BOM made the setting or the line silently not count.)
- Lock-up hunt ("can lock up when changing settings", reported through RecompLauncher, not reproduced): `--stress-settings SEED[:MS]` makes the player change picture settings, picture styles, the surface size, fullscreen and the Esc menu every MS ms as the menu would, and `make settings-stress` runs it over games with a watchdog that keeps every thread's stack when the changes stop (`tools/settings-stress.sh`; docs/play.md, "Settings stress"). About 16,000 changes over 40 runs in Sega Rally, Daytona USA, Top Skater, Virtua Fighter 2, Virtua Cop 2, Last Bronx and the launcher's carousel found no hang or crash.
- Player: a scripted run (`--frames N`) whose game can't start (a set that isn't in the ROM folder, an `--input` the game doesn't have) exits 1 with a message instead of waiting on the launcher for ever.
- Releases: each release's files are scanned by VirusTotal after it is published, and its notes get a "VirusTotal" section with each file's detections and report link (`.github/workflows/virustotal.yml`, `tools/virustotal.sh`, `make virustotal TAG=`; docs/usage.md, "Versions and releases").

## 0.17.0 (2026-12-04): cheats, Save this moment, RecompLauncher

- Cheats for more games, each found by RAM search and confirmed by a held run: Sega Rally (Time never runs out), Daytona USA (Time never runs out), Virtua Fighter 2 (Player 1 and Player 2 can't lose health, Round timer frozen), The House of the Dead and Virtua Cop (Player 1 never loses a life, Player 1 infinite ammo). Each game's versions get the same cheats, checked on each one present: Top Skater Japan/USA, Sega Rally Rev B and prototype, Daytona's five other versions in the ROM folder (`daytonat`, `daytonata`, `daytonas`, `daytonase`, `dayton93`), Virtua Fighter 2's three (`vf2o`, `vf2a`, `vf2b`) and Virtua Cop's `vcopa`.
- Photo mode: Save this moment (F5, or the button beside the Time strip; the `--photo` script key `save`) quick saves the frame scrubbed back to, so a moment just before something goes wrong can be kept and loaded again. At the live frame it is the ordinary quick save. Photo mode is refused in network games.
- RecompLauncher: `recomplauncher.json` (a tile for each title, `--rom FOLDER --game ID`) is in every release: in the Windows zip, the Linux tarball, the macOS zip (new, beside the `.dmg`) and at the root of the AppImage. The Linux AppImage is now named `remodel-VERSION-linux-x86_64.AppImage` (it had no system word). Started by the launcher (`RECOMPLAUNCHER_DATA` set), the player writes only under that folder: settings, saves, log, photos (`photos/SET`), texture packs and caches (`cache/`); without it nothing moves. `--game TITLE` with only a version of the title in the ROM folder starts that version. `make launcher-json`, `make launcher-check`; docs/play.md, "RecompLauncher".
- Player: cheats. A game whose poke table (`crates/romset/src/games/pokes/GAME.txt`) has lines ending `|cheat: LABEL` gets a Cheats row in the Esc menu after Photo mode and a page of switches (Top Skater: Time never runs out). Cheats are off each time a game starts, written into RAM before every frame as a tour's held poke is, in photo mode's replays and run-ahead too. A save made with one on is marked in its header (save format 4, only then; other saves are format 3 as before), shows a "Cheats" tag in the slots page, and loading it turns exactly those cheats back on. Off in network games, hidden in link play. `romset::pokes` is the table's one parser (`remodel ram pokes --json` has each line's `cheat`). See docs/play.md, "The menu".
- `remodel scene probe NAME --at X,Y[,W,H]` (`make scene-probe`) and the server verbs `scene.probe` and `session.probe`: what draws each game pixel, top to bottom (2D plane, tile cell, `tile_KEY`, region; 3D texture key, palette variant, polygon) and which pack file supplies it, with no GPU (docs/texture-packs.md, "Probing a pixel").
- Player: photo mode's history no longer causes a slow frame every second. Its save state (24 MB in Sega Rally) reuses buffers instead of allocating a new one: 20 ms to 4.5 ms on the game's thread, and no slow redraws in a 1,500-frame `--perf-log` run (they came every 60 frames).
- Depth buffer (`--depth`): the tolerance for a decal behind its surface is 1% of 1/z (was 0.5%), which brings back `segawski`'s jersey logo and lettering where the skier's back turns. Depth off is unchanged.

## 0.16.0 (2026-11-26): live game sessions, per-palette texture packs, sharing audit

- Studio: `studio sharing` audits skin, hair and garments: skin and hair stay the original's, each garment one design. `owners.txt` marks an owner's
  parts by texture key: `NAME.skin` and `NAME.hair` are held to the original through the owner's palette (colour
  difference, flag `skin-off`, `--fixed-limit`), `NAME.GARMENT[=RRGGBB]` is one design whose parts must agree
  in lightness and hue and in the hues their drawings show (a mottled image that averages to the garment's colour is
  caught: `garment:NAME`, `--garment-light`, `--garment-hue`), and between the select screen and the races
  (`garment-select:NAME`, scenes named by `@select|text,..`). `--fix` repaints marked parts all the way,
  keeping the drawing (hue turned, lightness bent); `--recipe FILE` writes style recipes that redraw a garment's
  parts from the original in three tones of its design; `--suggest FILE` drafts the marks from the original's
  colours. The `sharing` gate counts the new flags. Synthetic skin and garment cases are in the tests.
- Studio: `remodel studio sharing STUDIO` (`make studio-sharing`) audits which textures
  share and whether the pack draws their owners consistently (docs/uplift-studio.md,
  "Sharing and owners"). From the project's scenes (their captures, no ROM and no GPU;
  360 Top Skater scenes in 8 s, then 1 s from `STUDIO/sharing/`) it lists, per texture
  key, each palette it is drawn with (scenes, object blocks, pixel share, and what the
  pack draws: variant, plain or original), groups the palettes drawn together on one
  object (a run of object blocks in one 3D window) into owners, named in a small
  `owners.txt` (`NAME|pal,pal,...`) and clustered as `auto-N` otherwise, and compares each
  part's drawn tone (the mean colour of the pack's image) with the original seen through
  its palette, against where its owner's other parts put it. It flags outliers (skin
  12%, other parts 30%), a character's part drawn as the original, and a plain image that
  serves palettes that look different. Output: a TSV, `--json` in the shared answer
  envelope, a contact sheet per owner (the original through the palette next to what the
  pack draws), `--fix DIR` (repainted variants of what is flagged on a character) and
  `--write-map` (a texture map with a row per palette of each shared key, so
  `studio select --key` finds a variant for a palette the project's texmap saw a key
  through once or not at all). `pack check` runs it as the optional `sharing` gate when the
  project has an `owners.txt`.
- Moves (docs/uplift-studio.md, "Moves"): `remodel moves learn GAME --tours FILE...
  [--out FILE]` (`make moves-learn`) cuts recordings' race stretches into the input
  spans that recur (button taps and holds, analog steers by strength and duration,
  and such inputs that overlap), measures each by replaying a window from a spine
  checkpoint with and without it, tags each sample (airborne, speed band, screen)
  and writes a move table; `remodel moves check` compares a table's predictions
  with other recordings. Top Skater's table, learned from the Novice and Expert
  recordings (18 moves, 95 rows; 65 s to learn with the spines made), is
  `crates/romset/src/games/moves/topskatr.txt`. In a session, `session.moves`
  lists the moves and their measured effects under the current conditions, and
  `session.step move=NAME` (repeatable, with `wait-N`) plays them, repeating under
  `until`; `serve --moves FILE` uses another table. Predictions on a held-out
  course are honest: sideways movement and a hop's airtime carry over, speed does
  not (docs/uplift/scenes-and-server.md, "Slice 5 as built").
- Texture packs: per-palette variants. A texture key is the texels and the
  colour-table address, and games rewrite the table (Top Skater's skaters share
  skin textures and get their tone from it), so one key could only have one pack
  image. `tex_<key>~<pal>_<w>x<h>.png` is now the image for that key drawn through
  the 16-colour palette whose id is `<pal>` (the hash of the ramp texmap reports as
  `ramp=`, written `pal=`); it wins over the plain `tex_` image, which stays the
  fallback. Drawn by the CLI's renderers, the player (hot reload included) and the
  browser; no cost for a pack without variants (the palette is worked out only for
  a key that has one: see docs/texture-packs.md, "Per-palette variants", for the
  measurement). `pack-lint` knows the name; texmap and the catalogue report `pal=`
  and name a key drawn through several palettes with a row each; `studio select`
  takes the variants of a key; `scene render --json` has `assets`, which says which
  variant drew. Render only: no state hash changes.
- Live sessions, from the first real use (docs/uplift/session-field-notes.md):
  `session.watch` reports the writes to named values or `ADDR[:LEN]` during a
  step, each with the frame, the size, the value and the i960 instruction that
  wrote (a watch never changes the emulation: the state hashes are the same with
  and without; no measurable cost when none is set, and about 1% with one on the
  interpreter; a watch turns the JIT's fast memory path off, 804 to 580 frames a
  second on `--jit`), and `session.disasm` lists the main CPU's code at an
  address. `session.step follow: tour:LABEL` applies a recording's inputs for
  the frames stepped, with `inputs` added on top as an overlay; `session.open
  overlay` opens a recording with extra held inputs (`jumpfront@2560-3000`) and
  exports as a branch that carries them. Reads take `:float` and `:signed`,
  ranges (`ADDR:LEN`, `ADDR..END`, as a hex dump or typed values), `format`
  `compact` and `tsv`, and `when: before_poke` (a poke applies at the start of
  the frame, so a read right after a step shows the poked value, which the answer
  now says). `until` takes `distance NX,NY,NZ to X,Y,Z lt D`, `changes NAME` and
  `screen NAME` (a game's value table may name its screens:
  `racing|screen=7|note`). `session.list`; `remodel call VERB --help` prints the
  verb's arguments; `--index-every` and `--checkpoint-every` on `serve` (and per
  open) set a spine's granularity; camera `preset=chase|side|top` for
  third-person renders. A test restores after pokes and compares the whole
  machine with a fresh replay: equal but for the renderer's version counters.
- Spines: a person's recording (a tour from power-on) opens fast at any
  frame and can be searched. `remodel spine index LABEL` replays it once and
  keeps a machine state every 600 frames and the game's named values every 30
  under `out/GAME/spines/LABEL/`, keyed by the tour's line (and its `from=`
  parents'), so a changed recording drops them. `session.open from:
  tour:LABEL@F` loads the nearest state and steps the rest: on Top Skater's
  Novice recording (19,368 frames), frame 5,000 opens in 0.9 s instead of
  13.9 s, 10,000 in 1.5 s instead of 31.5 s and 15,000 in 0.1 s instead of
  47 s, to the same state hashes. `remodel spine where LABEL --near pos-x=12
  --where screen=7` (and the server verbs `spine.index` and `spine.where`)
  answers "the frames nearest here" and "the stretches on this screen" from the
  game's value table, each with the `tour:LABEL@FRAME` to open. `--tours FILE`
  can be given more than once, so a branch tour whose spine is another file runs
  in `tour run` and counts in `coverage`; a branch's read map now goes stale
  when its spine's line changes. `make spine-index` and `make spine-where`
  (docs/uplift-studio.md, "Spines").
- `remodel serve`: a long-running server with live game sessions, speaking MCP
  (JSON-RPC) on standard input and output and, with `--socket`, on a Unix
  socket (`out/serve/GAME.sock`, mode 0600; no network port). An agent opens
  a machine of its own (`session.open` from power-on, a scene or a tour at a
  frame), holds inputs, steps it (only then does the game advance), reads
  named values, pokes, keeps and restores marks, moves photo mode's camera,
  draws the frame to a PNG and exports what it did as a branch tour that
  replays to the same state hash; `scene.render` draws a scene's still with
  the GPU kept warm. The verbs are one table, so the MCP tools and the
  command line (`remodel call VERB name=value`) share their arguments and
  answers (the usual envelope). Limits: `--marks`, `--max-step`,
  `--sessions`. `make serve` and `make serve-check` (docs/uplift-studio.md,
  "Live sessions"). The `serve` cargo feature of the CLI crate (on by
  default, unix only) holds it; no emulation or state hash changes.
- `scene render --camera SPEC` (and `make scene-render CAMERA=...`) draws a
  scene from another camera with no ROM and no running game, using photo
  mode's camera words (`orbit`, `tilt`, `yaw`, `pitch`, `roll`, `x`, `y`,
  `z`, `fov`, `near`, `hud`). `scene make` now also keeps the frame's
  display list (`display.bin`, about 4.3 MB) for it; scenes made before
  need `scene make NAME --replace`, and without `--camera` nothing
  changes. Rendering only: the state hashes are the same. Photo mode's
  `--photo` takes `fov` as another name for `zoom`.
- Named game values: a per-game table of work-RAM words found by running the
  game (`crates/romset/src/games/values/GAME.txt`), and `remodel ram values
  TOUR --at F1,F2,...` (`make ram-values`) to read them at frames of a tour
  or scene recipe, with `--json`. Top Skater's table has the screen, course,
  skater, clock, total time, score, speed, position, heading and airborne,
  each read against rendered frames (docs/uplift-studio.md, "Named values").
- `scene render` and `look-render` now draw a pack's tile images (HUD, menus,
  title) and regions as the player does; before they drew the original
  patterns there.

- Looks: three new parameters, rendering only (defaults leave existing looks
  as they were). `outline_silhouette` inks contours wider than texture
  lines, `toon_gain` stretches the light so toon steps show on lit models,
  and `halftone_ramp` swells the dots towards the dark like a printed tone.

## 0.15.0 (2026-11-25): System settings, seats, ROMs found by SHA-1

- ROMs: chips are found by their SHA-1, not only by file name. Sets with
  renamed members, split, merged or non-merged zips, loose chips in any
  folders work, and the launcher lists a game whose chips are there under
  other names. A chip found by name that is the wrong dump is named in a
  warning (the player) or an error (`verify`, `scan`: chip, file, expected
  and found SHA-1), and the right dump is used if it is anywhere in the
  folder. Zips are no longer read whole to look inside them, and hashes are
  cached (`~/.cache/remodel/rom-sha1.tsv`, `REMODEL_ROM_CACHE`). See
  docs/usage.md, "ROM folder layouts".
- Launcher: the home screen's hint bar names **System settings** (Tab, the
  menu button) and **Quit** (Esc, B), both clickable; until now neither had
  anything on screen. Quit opens System settings with Quit reModel chosen, so
  Enter quits and Esc backs out.
- Player: **System settings** and per-game overrides. The launcher's
  Settings (menu button, Tab) now open System settings: Folders (the ROM
  folder, moved here, plus new texture packs and photos folders,
  `packs_root` and `photos_root`, with today's locations as the defaults),
  Picture, Display, Motion, Sound, More, Controllers (the stick, steering and
  pedal tuning and steering smoothing) and a Players placeholder; they edit
  the defaults every game starts from, and each page's footer names the games
  that keep their own values. A game's settings (its page's Game settings,
  the Esc menu) show each row as the system's (dim, "System") or its own
  (cyan dot, the game's name, "System: X" beside it); changing a row writes
  the game's layer only, X or Delete on a row gives it back to the system,
  and the foot counts what differs and resets all. The "Applies to: this game
  / all games" switch, the Picture page's scope switch and "Use the settings
  for all games" are gone: anything changed during play applies to that game
  alone. Old settings files load as they were (a `scope` line is ignored).
- Player: seats. A launcher-level model of who plays P1 to P4 (the keyboard, or a
  gamepad known by its name and UUID, which returns to its seat), kept in
  `seats.txt`, and a **Players** screen to take, move (LB RB, Q E), swap and leave
  seats (Y, Delete), opened from the game page (**Players** for a game with a
  second player's controls, and each count under **Play together**) and from the
  Esc menu mid-game. One cabinet: seat N now plays the game's player-N controls,
  with the game's one keyboard and pad layout (player 2's `punch2`, `start2`,
  `coin2`, ... take player 1's keys and pad buttons), so a second pad plays player
  2 in `vf2`, `doa`, `dynabb97`, `lastbrnx`, `zerogun` and the other two-player
  games, and each pad aims its own gun in the light-gun games. Linked split
  screen: seat N plays machine N, replacing the order of first presses (a first
  press still takes the next free seat; `--link-keyboard off` keeps working). With
  the seats as they start the game takes the usual path and nothing changes;
  state hashes are unchanged.
- Tests: the external-upscaler test stops its stalled tool with `killpg`
  instead of running `kill -KILL -PID`, which on GitHub's Ubuntu runner took
  the runner itself down (every CI run lost, with no log, 2026-11-25). Test
  builds optimise the dependencies, `remodel-state`, `model2` and `gpu`:
  `make test` from about 22 minutes to about 4 here.

## 0.14.0 (2026-11-24): more link games, Zero Gunner, texture pack authoring

- `--record-tour`: a shifter's virtual buttons (neutral, gear up, gear
  down: no port bits) are no longer written as held for the whole run,
  and a gear whose bits hold another's (Daytona's gear 1 holds gear 3's
  bit) is written as itself alone. Tours replayed the same before; the
  lines are now what was played.
- Player: `--scene` and the pack watch (uplift item 8, first two parts).
  `remodel-play --game G --scene NAME` starts from a scene made by `remodel
  scene make` (its state, loaded as a save slot is). The player now watches
  the texture pack folder: a `tex_`, `art_`, `tile_` or material-map PNG that
  is written, replaced or deleted swaps in alone, about 0.15 s after the write
  on Top Skater and `vf2` (the old image shows until the new one has
  decoded); a changed `pack.txt` or region file opens the pack again. Draw
  only; game state hashes are unchanged. Not built: the pack page.

- Draw rules and overlays (uplift item 10, first part): a pack can say an
  image is drawn as painted. `material STEM selflit` on a `tex_` or `art_`
  stem in `pack.txt` skips the game's lighting for that image in the
  software renderer and the GPU (the pack-side form of the look's
  `emissive`; `selflit` is now a shown feature). `--overlay miss` (`scene
  render`, `look-render`, `gpu-check`, snapshots) draws every textured
  polygon with no pack image flat magenta; `scene render --json` adds
  `overlay`, `miss_share` and `miss_pixels`. Draw only; off is the same
  picture bit for bit. Not built: `filter`, `colour`, `@category`, the
  other overlays, `asset set draw=`.

- Context bundles (uplift item 7): `remodel asset bundle ID` (`make
  asset-bundle`) writes an agent's whole briefing for one asset to
  `cache/bundles/ID/` in a project: `bundle.json` (identity and artwork with
  its colourings and colour ramps, size, wrap, cut-out, where it shows in the
  texture map's frames, status, provenance, gates and the output rule), the
  original, a mask of the texels that ever show and two crops of it in
  context with everything else dimmed. `asset show ID` is the same answer
  with no pictures. `ID` is a name, a 16-digit key or a slug; no ROM, no GPU,
  0.3 to 1.0 s on Top Skater, `vf2` and Daytona. `variants.png`, `tiled.png`,
  `brief.txt` and scenes with boxes in game pixels are not built.
- Projects (uplift item 6): a studio workspace is a project that survives
  hand-over. `remodel project init` (`make project-init`) brings a workspace
  up to the manifest, or imports one (`--from-studio DIR`: private binaries,
  runs and scratch are left out, the absolute capture path is dropped, the
  ROM-derived originals and texture map only with `--with-cache`), writing
  `assets.tsv` (status derived from the files: todo, drafted, checked,
  approved, stale when an approved image was edited, rejected), `log.tsv`,
  `provenance/` and `.gitignore`. `project status`, `project approve` (the
  asset gates again; a gate at `error` refuses unless `--override "REASON"`,
  which is logged) and `project reject` use `REMODEL_ACTOR` and the
  project's `approvers`. `remodel pack build` writes the pack to ship, and
  the manifest gains `version`, `author`, `licence`, `ai`, `program`,
  `depends` and `conflicts`; `pack-lint` knows `look.txt`. Packs stack:
  `scene render --pack TOP --pack BELOW` draws the layers (the highest pack
  that has an asset wins) and `remodel pack resolve` says who won what, and
  the stack's memory against the native and browser budgets. Draw-only.
- Texture packs in link play (split screen): each view's renderer loads the
  pack, and a new `link_pack` setting (the Advanced page's **Pack in link
  play**, `--link-pack all|none|N,N..`) chooses which views draw it, so one
  view can be the game as it was drawn and another the pack, live, side by
  side. Draw-only: `make link-pack-test` runs the player with a synthetic
  pack on every view, on one and on none and checks the combined state hash
  equals `link-run`'s each time, and that the picture shows the pack only in
  the views asked for. Over a network each host already drew its own pack.
- Content coverage, the rest of it (uplift item 22). `remodel-play --record-tour
  FILE` (`make tour-record`) writes what you play as a tour line, exact, so it
  replays to the same state. `remodel ram search | show | pokes` (`make
  ram-search`, `ram-pokes`) finds a work-RAM variable by running a tour and
  comparing RAM at frames; a tour holds a value with `poke=ADDR:VALUE[:w]@from-to`
  or a name from the game's table (`crates/romset/src/games/pokes/`; Top Skater's
  course clock is the first), and such a tour, its states and `coverage` are
  marked as cheat runs. Nothing pokes unless a tour says so. `remodel crawl`
  (`make crawl`, `crawl-verify`) explores menus from a point in a tour and keeps
  the tries that read polygon or texture ROM no tour had, as branch tours in
  `out/GAME/crawl/crawl.txt` that replay to the crawler's state hashes; on `vf2`
  200 tries found 17 branches and 0.8 points more of the polygon ROM. Tours now
  apply frame 0's inputs, as the player does. No state hash changes.
- Artwork identity in texture packs: a pack can replace an artwork, not one
  colouring of it. `art_<surface>_<w>x<h>.png` is drawn for every colouring
  (every `tex_` key) of those texels that has no image of its own, in the
  software and GPU renderers and the player (`uses`/`needs artworks`; the
  browser does not read them yet). The catalogue and texture maps record each
  key's 16-colour ramp (`ramp=` in an entry's detail, from the next
  observation on). `remodel studio artworks` lists artworks with their
  colourings and ramps; `studio bake` (`make studio-bake`) writes the other
  colourings of an `art_` image as `tex_` images through the ramps (baked,
  measured by how far the image lies from the ramp it was painted over), or
  leaves them to be drawn as it is (fixed); a rebuild keeps hand-made `tex_`
  images. The `known` and `selected` gates resolve `art_` files and rows by
  surface, and `scene render` reports the share of textured polygon area
  drawn from pack images. Draw-only: no emulation state or hash changes.
- Three more ROM variants, the 2A clones of 2B titles: Zero Gunner on the Model 2A
  board (`zeroguna`, `zerogunaj`) and Pilot Kids on it (`pltkidsa`). They failed
  on a generated manifest (a black 3D layer in play; a stall after the title)
  because the MB86234 core did not know a repeat whose count is in a register
  (`3C04 8034`, bit 15 set), which the TGP programs' bulk-load functions use: the
  chip waited inside the repeat and every later call went unanswered. With the
  count taken from the register they play from a blank EEPROM (benched in
  `make bench-variants`, with idle loops); no other game's hash changed. The
  other five class C clones (the 2B and 2C `dynamcop` clones, which draw no 3D
  yet, and the two Daytona hacks) are in the manifest with a new `plays: false`
  flag: not listed in the launcher or the web build, `--game ID` still takes
  them (`docs/variants.md`, "Class C").
- Steering smoothing: a One Euro filter on pad sticks that steer, so a shaky
  stick no longer twitches the car. The Controls page's Steering block has a
  Smoothing row (Off, Light, Medium, Strong; Light by default; `steer_smooth`,
  per game or for all games); keys, scripted input and aiming sticks are
  untouched. The levels were chosen on a synthetic stick (docs/play.md,
  "Steering smoothing"). `remodel-play --stick-log FILE` (`make stick-log`)
  logs what a pad's sticks read, raw, tuned and smoothed, a line a frame, and
  prints how noisy each is at rest, to measure a real pad.
- Link play for `sgt24h` (Super GT 24h) and `overrev` / `overrevb` (Over Rev), two to
  four machines in `link-run`, the split-screen player and over the network, and network
  play and free play for `motoraid` and `waverunr`. LINK MAX (`sgt24h` byte `0x19`,
  `overrev` byte `0x36`) must equal the number of machines, so a game's record can now
  depend on the session's node count (`LinkPlay::node_bytes`). `sgt24h`'s record has a
  byte-sum checksum and a second copy with its marker zeroed, and its FREE PLAY is a
  byte of the backup SRAM, so a settings image can now carry the SRAM after the EEPROM's
  128 bytes. A game whose master never writes `0x1A14002` (`overrev`) no longer makes the
  hub warn: node 0 is the master then. Free play settings found for `motoraid`,
  `waverunr` and `overrev`. `make link-net-test`, `link-free-play-test` and
  `link-record-test` cover the new games.
- Linked play for three more games: Virtual-On (`von`, with `vonj`) links two
  machines in a one-against-one match, Sega Touring Car Championship (`stcc`,
  with `stcca` and `stccb`) up to seven machines in one race, and Ski Super G
  (`skisuprg`) up to four on one slope, in `link-run`, the split-screen
  player and over the network, with free play from each game's own coin
  setting. Virtual-On keeps its link setting in the backup SRAM (a third
  settings store: its record has a table-driven CRC-16 read from the game's
  code, and its blocks are 1,792 bytes, which `remodel-linknet` now carries:
  blocks up to 1,792 bytes, datagrams up to 2,000). STCC's `SEGASTCb`
  record's checksum was found by running the game and trying the known
  algorithms (CCITT, start `0xFFFF`, complemented, over bytes `0x10`-`0x7F`;
  confirmed against five records the game wrote), and its clones have their
  own records. Ski Super G's board check reads `0x1A14000` back (write 1,
  read bit 0 set; write 0, read it clear): an idle board fails it, which was the
  survey's "NETWORK BOARD IS NOT EXIST !"; the new `LinkBoard::Latch` answers it
  (`docs/hw/link-board.md` sections 15 to 17, `docs/hw/eeprom-records.md`).

- Link play and free play for four more variants: `daytonas` (Saturn Ads) and
  `daytonase` (Special Edition) up to 8 machines, `indy500d` (Deluxe, Rev A) and
  `indy500to` (older Twin) up to 4, in split screen, `link-run` and over the
  network. Each one's link role, cabinet number and FREE PLAY setting were found
  from its own test menu, and the record romset writes is what the game writes
  (`make link-record-test`): the Daytona sets keep the parent's layout with
  their own version and defaults (byte 0x7C is the record's save counter, not a
  free-play byte), `indy500to` the parent's, and `indy500d` an S32A record of
  44 bytes with the role at 0x28 and the cabinet ID at 0x29. `dayton93` stays
  without link play: its program has no link code (no LINK ID in its menu, no
  access to the link board). `make link-net-test`, `link-free-play-test` and
  `link-record-test` take the variants' ids.
- Quality gates for texture packs (uplift item 4): `remodel asset check`
  (`make asset-check`) runs the asset gates on a studio project's images,
  without a ROM or a GPU: `file`, `alpha` and `stale` are errors (exit 1),
  `alpha.soft`, `seam`, `changed` and `noise` warn, and every result states its
  number, its limit and a fix. `remodel pack check` (`make pack-gates`) adds
  `lint`, `budget`, `known`, `selected` and per-scene `coverage` and writes
  `reports/DATE-VERSION/` with `gates.tsv`, `report.md` and `report.json`
  (`--json` gives the shared answer); limits are named constants taken from a
  calibration on the Top Skater showcase, overridden in the project's
  `gates.txt` with a reason. `studio approve` records each approved file's
  hash for `stale`; `studio status --strict` exits 1 while a selected row is not
  approved; `studio seam` states its limits; `remodel pack-flicker` exits 1 when
  the pixels involved in replacement/original changes per 100 frames pass
  `--limit` (default 5,000, a first guess). The whole showcase's 6,286 files
  take 2.2 s. See docs/uplift-studio.md, "Gates".

## 0.13.1 (2026-11-22): network play over Wi-Fi

- Network play over Wi-Fi: a held frame is tried again every half millisecond
  instead of once per redraw, so a late record runs its frame as soon as it
  lands, not up to a display refresh later (looping a loopback link through a
  proxy with 5-15 ms delay and 1% loss, Daytona, D 2: 9-13 s of waiting a
  minute became 3-5 s). The audio no longer slows with short holds: a hold
  under about 100 ms (6 frames) is left to the sound queue, which a network game
  keeps 80 ms deep (the pitch moved up to 45 cents with every cluster of
  holds, now about 5, and the audio ran dry a few times a minute, now not at
  all). Single-player and same-screen link play are unchanged.
- Network play over Wi-Fi: the input delay D now follows the network. The host
  raises it when frames are held (over about a tenth of four seconds, by it or by
  any player) and lowers it one frame at a time after a long calm spell, between 2
  and 8; it announces each change in its own record and every machine switches at
  the same frame, so the game sees the same link data everywhere (the data
  after a raise repeats the last frame's for D' - D boundaries, after a lower it skips
  frames; `docs/hw/link-board.md` section 12.7). New game setting "Input delay
  (hosting)": Automatic (default) or 1 to 6 frames fixed; `REMODEL_NET_DELAY` still
  pins it; the status line follows D. `link-run --delay-at F:D,...` reproduces a
  session's schedule offline and `link-net` logs it (`--auto-delay`, `--delay-plan`);
  `make link-net-test` checks that the hosts' hashes equal it, and with a player
  leaving with a change in flight. Link protocol 5 (a 0.13.0 peer is refused with the
  version message).
- The network status line reads "Delay 3 frames ... held 12% of frames (last 10 s)".
  `REMODEL_NET_FAULTS` and `REMODEL_NET_LOG` are test hooks for the player's session.

## 0.13.0 (2026-11-22): every ROM variant, the game page, steering

- Steering with a stick no longer jumps. Past the dead zone a stick's reading now
  starts from none at its edge and rises to full at the end of the travel (it used
  to jump from none to the dead zone's size there, 12 of the 80 steps on Daytona's
  wheel, which flicked the car when a thumb was near the edge), for every stick
  and every curve. Steering inputs (the wheel, handlebar, bank or carving of
  Daytona, Sega Rally, Indy 500, STCC, Over Rev, Super GT, Wave Runner, Desert
  Tank, Manx TT, Motor Raid and Top Skater) have their own tuning on the Controls
  page, Steering, with an 8% dead zone and a new Fine curve by default
  (`steer_dead`, `steer_sens`, `steer_curve`); other sticks keep the 15% Stick
  tuning and triggers the Pedals one. Scripted input and the benchmarks are
  unchanged.
- The launcher's game page: a game's poster (A, Enter, a click) opens a full page
  with the live attract mode of the chosen version at the left and a menu at the
  right: Play, Version, Play together (for the games that link; greyed for a
  version with link play off), Saves, Game settings and About this version, each
  opening one level down (B goes back a level at a time). The card on the home
  screen loses its Play, Saves, Settings, Link play and Version buttons and the
  version pills for one line about the player and the game and a dim line with the
  number of versions and the linking; double-click a poster to play at once, Y
  still continues. Every version is listed, hacks and prototypes tagged: the
  "Show hacks and prototypes" setting is gone (an old `show_hacks` line is
  ignored). The network banner opens the game's page at Play together with the join
  to that host. The Game settings rows open the menu's own pages and going back
  returns to the page.
- ROM variants: the other releases of a title (revisions, regions, other boards,
  prototypes, hacks) are thin manifests over the parent's, resolved into a full
  game (`crates/romset/src/variants.rs`, `games/variants.rs`; docs/variants.md).
  `manxttc`, `sfight` and `overrevb` are now variants (their bench hashes are
  unchanged) and nine more were added: `topskatrj`, `topskatru`, `vcopa`,
  `srallycb`, `srallyp`, `daytonat`, `daytonata`, `lastbrnxj`, `lastbrnxu`, each
  booting, attracting and playing from a blank EEPROM (`make bench-variants`,
  `tools/expected-variant-hashes.txt`). A variant id works wherever a set id does
  (`--game`, `make GAME=`). The launcher shows one card per title with a Version
  selector (pills, a button, V; now the game page above) and lists prototypes and hacks only with the new
  "Show hacks and prototypes" setting (since removed); each variant has its own EEPROM, saves,
  settings and bindings, texture packs fall back to the parent's, and link play
  works for the variants whose settings record is the parent's. Save files are
  format 3: they record the variant and another variant's state is refused with a
  message naming both (format 1 and 2 files still load). Scenes and tours are
  no longer inherited from the parent. Chips in subfolders of the parent's zip
  (`topskatrj/epr-19753.15`) are found.
- ROM variants, class B: the fifteen clones whose program moved things are variants
  too: `stcca`, `stccb`, `vf2o`, `vf2a`, `vf2b`, `vstrikro`, `vonj`, `indy500d`,
  `indy500to`, `dayton93`, `daytonas`, `daytonase`, `zerogunj`, `dyndeka2` and `doaa`
  (the 2A clone of the 2B Dead or Alive), each with its chip swaps and what differed:
  idle loops at their new addresses, the protection answers' ROM addresses
  (`dyndeka2`, `doaa`), the Saturn sets' own settings records, `dayton93`'s own
  textures (texture packs do not fall back to the parent's for it) and `indy500to`'s
  own `coin-start` script (the parent's start press came too early). Each boots,
  attracts and plays from a blank EEPROM (`make bench-variants`). Link play is off for
  `indy500d`, `indy500to`, `dayton93`, `daytonas` and `daytonase` (their records are not
  the parent's: docs/variants.md). `remodel run` also writes the original Model 2's I/O
  board record (`iostore.bin`).
- A variant with no settings or controls of its own reads its parent's (read-only) until
  the player changes something for it, which writes the variant's own file. `lastbrnxj`
  and `lastbrnxu` have their own launcher attract frames (the inherited one was a warning
  or logo screen). The launcher's Version button, its hint in the bar and the network
  banner's Join button show no V or J keycap in pad mode.
- Network link play compares a hash over every chip the game loads (and the set's id),
  not the program ROMs alone, in the session agreement and the mDNS record ("different
  ROMs"); two sets that differ in one data, texture or sound chip, or two versions of a
  title, no longer link. Link protocol 4 (a peer of 3 gets the version refusal).
- `make bench` (and `bench-all`, `release-tag`) runs from a blank EEPROM
  (`remodel --fresh-eeprom run`: none loaded or kept), so its state hashes no
  longer depend on an `eeprom.bin` left by an earlier run; a fresh checkout or
  worktree failed 16 of 25 before. `tools/expected-hashes.txt` holds the
  fresh-start hashes (16 changed; checked stable over two runs).
- Linked play for four more games: Manx TT Super Bike (`manxtt`, `manxttc`),
  Indianapolis 500 (`indy500`), Motor Raid (`motoraid`) and Wave Runner
  (`waverunr`) now link two to four machines in `link-run` and the
  split-screen player, and Manx TT and Indy 500 over the network too
  (`make link-net-test` and `make link-free-play-test` cover them, with free
  play from each game's own COIN ASSIGNMENTS setting #27). The games' "S32A"
  settings record, which holds Indy 500's, Motor Raid's and Wave Runner's
  (and Super GT's, Over Rev's and Ski Super G's) link role, now has its
  checksum: found by reading the games' own code, not a CRC-16 but a shifting
  sum with its own start value (`docs/hw/eeprom-records.md`), so a node's
  record is built the way the game writes it, both copies included. New
  `make link-record-test` checks it against records the games save
  themselves, and `remodel link-settings FILE` checks an EEPROM image. Super
  GT, Over Rev and Ski Super G still need their own block layout or start
  (`docs/hw/link-board.md` section 14).

- Network link play: a player who leaves, quits or goes silent no longer ends
  the game for everyone. The players left carry on: they agree on the
  leaver's last frame (the newest of its records any of them has; a player
  missing some gets them relayed from one who has them), and from the next
  frame the hub shows the leaver as a copy of the lowest player still racing
  but for its own identity bytes and its car, which stays where it was, so the
  game's race clock, results and next-game steps keep working (freezing the
  leaver's last block stalls both games, `docs/hw/link-board.md` section
  12.3). The player says "Sam left - racing on" in the status line; the
  last player left plays on alone; the host leaving is no different, with one
  limit: after the master (the host) leaves, Sega Rally cannot start another
  game. A real state mismatch still ends the session. Link protocol 3.
  `remodel link-run --leave NODE:F` runs the same drop in one process (and
  `--ghost` the alternatives), `link-net --starve H:F` is the test hook,
  and `make link-net-test` now kills and quits players mid-race (two and
  three hosts, both games) and checks the survivors' hashes against
  `link-run --leave` for the drop frame they logged.
- Named scenes (uplift): `remodel scene list`, `make`, `verify` and
  `render`. A scene is a recipe (input script and frame; five for Top
  Skater, three for `vf2` in their manifests, more in a project's
  `scenes.txt`) and a local copy made from it (capture, state, hash).
  `scene render` draws a copy from its capture with no boot, ROM or
  emulator, optionally with a texture pack, a crop and against the
  original; `scene verify` catches emulation drift. Make targets
  `scene-list`, `scene-make`, `scene-verify`, `scene-render`, `scene-check`.
  Draw-only: no state hash or save state changes.
- Every scene command shares one answer (`crates/cli/src/answer.rs`):
  `--json` prints `ok`, `code`, `error`, `data`, `warnings`, `next`; exit
  codes 0 done, 1 check failed, 2 bad request (unknown names list near
  matches), 3 missing, 4 internal. `serde_json` is a new dependency.
- `studio compare` no longer reuses an old run's frames silently: it
  refuses a folder that holds one unless `--force`; `--scene` compares from
  scenes with no run (`make studio-compare SCENES=all`).
- Uplift tooling, first part: **tours and ROM read maps**. `remodel tour
  list|run` runs a game's named input scripts from power-on (a known
  EEPROM, with `from=` branches and `mark=` states) while recording which
  words of the polygon ROM and the texture ROM were read, and `remodel
  coverage` reports how much of each the tours have read, by region, with
  the unread stretches by address range. Draw-only: the maps are written to
  and never read back, so state hashes are unchanged (`make
  coverage-check`). Tours for Top Skater, `vf2` and `daytona`; `--json`
  answers in the envelope the uplift specs define. `make tour-list`,
  `tour-run`, `coverage`, `coverage-check`.
- Agent environment (docs/uplift/agent-environment.md): `tools/lock` gives
  builds, test runs, GPU renders and emulation their own locks (`make`
  takes them itself; `make lock-status`, bounded waits with `LOCK_WAIT`,
  a hand-typed `flock out/heavy.lock` still honoured), `make agent-setup`
  sets up a worktree (rom, EEPROMs, scratch folder, shared target dir) and
  `make agent-bin` keeps a pinned read-only binary so an art agent never
  builds. With `REMODEL_SCRATCH` set `remodel run` writes to a private
  folder. `make lock-test` joins `make check`; `make agent-env-test` is the
  acceptance test.
- `remodel img sheet | diff | stats` (no ROM, `--json`): contact sheets,
  pixel differences and image numbers where agents used shell and
  ImageMagick.
- `remodel studio`: strict and scriptable. Unknown subcommands and options
  are errors naming the near matches; nothing overwrites a draft or an
  approved image without `--replace` (`draft --force` is now `--replace`);
  exit codes mean something (0 done, 1 a check failed, 2 a wrong request,
  3 something missing, 4 internal); `--json` prints one object (`ok`,
  `code`, `error`, `data`, `warnings`, `next`).
- Fixed `studio draft --keep-size`, which took the next argument as its
  value, and generated drafts of cut-out textures, which came back opaque:
  they now keep the original's transparent texels.

## 0.12.1 (2026-11-21): network play fixes

- Network link play: the Esc menu no longer pauses a network game (it held
  every machine); the game runs on under it with that player's controls let
  go. Backspace edits the Link play name field instead of closing the panel.
- The launcher listens for games hosted on the network (mDNS) and shows a
  banner ("Sam is hosting Daytona USA · 1/4", Join with a click or J) that
  opens the join page connecting to that host. The join list's rows are two
  lines (name and game; players and address, or why not), no longer
  overlapping.

## 0.12.0 (2026-11-20): linked play

Linked cabinets: Sega Rally and Daytona USA race each other as a row of
linked machines, on one split screen or over a LAN, with free play.

- Link board: the Model 2 link board as the games use it (`docs/hw/link-board.md`),
  stepped in lockstep by a hub. `remodel link-run` runs two to four real
  `srallyc` machines or two to eight `daytona` machines in one process, from
  per-game data (`romset::LinkPlay`); runs are deterministic and a whole set
  saves and loads (`make link-run`, `make link-state-check`).
- Link play on one screen: `make play GAME=srallyc PLAYERS=2` (2 to 4, also
  `daytona`), or the launcher's Link play panel: that many linked machines
  side by side or in quadrants, one controller each, with each set's own
  EEPROMs. The launcher shows Link play in its hint bar and on the pad's View
  button for the games that can.
- Free play for linked games: `srallyc` and `daytona` have FREE PLAY among the
  coin settings of their own test menu (found by driving the menu and diffing
  the settings store; the bytes and checksums are in `docs/games/srallyc.md`
  and `docs/games/daytona.md`), kept as per-game data beside the link play
  settings (`romset::LinkPlay::free_play`). The player has a `free_play`
  setting (link play only by default, always, never; the More tab and the
  launcher, hidden for games without the data) and `--free-play` /
  `--no-free-play`; the host's choice travels to every machine of a network
  game in the master's settings, so the settings hash covers it. `remodel
  link-run` and `link-net` take `--free-play`, and `make link-free-play-test`
  races two machines of each game from start presses only.
- Network link play: hosts are found by mDNS / DNS-SD as well as by broadcast.
  A host in its lobby advertises `_remodel._udp.local.` on its real port with
  the game, the reModel version, the ROM hash the session agreement compares,
  players and free seats, D, the lobby state and its name, updating it as
  players come and go and withdrawing it when the lobby is full, starting
  or closed; the join list merges mDNS and the broadcast (kept as the
  fallback, and used alone, logging once, where multicast fails) and greys out
  hosts that cannot be joined with the reason. Uses the `mdns-sd` crate
  (Apache-2.0 OR MIT, pure Rust; its dependencies are MIT, Apache-2.0,
  BSD-3-Clause or Zlib, so the generated `THIRD-PARTY-NOTICES.txt` picks them
  up with no change to `tools/notices.py`) and shares port 5353 with Avahi.
  Players have user names (the OS login name by default, at most 16
  printable characters; kept in the player settings, edited on the Link play
  page, `--name`): the lobby, the join list, the status line and the
  disconnect and desync messages use them ("Sam left"). The link protocol is
  now 2 (names in the lobby packets, the host's version and ROM hash in the
  discovery answer; an older reModel is refused with a message naming the
  mismatch). Names are display only: state hashes and `link-run` equality are
  unchanged. `remodel link-net --browse [SECS]` / `make link-browse` list the
  hosts headlessly; `make link-net-test` finds a named host over mDNS and
  joins it.

- Linked play over a LAN: each machine runs its own linked cabinet (Sega Rally,
  Daytona USA) and the link board's blocks travel between the hosts over UDP,
  in lockstep with a fixed delay D (new crate `remodel-linknet`; no new
  dependencies). One machine hosts and the others join by `IP:port` (or
  pick a host found by LAN broadcast); the host picks D from the measured
  round trip. `remodel-play --game srallyc --host` / `--join HOST:PORT`, and
  the launcher's Link play panel (Host or Join a network game, with the
  address and the players listed, a status line while playing). The hub
  now gives each node a view of the others' records D - 1 frames late
  (ready byte and IDs included), so a node is the same machine over a
  network and in `remodel link-run` with the same inputs and D (D = 1:
  unchanged hashes); `link-run` saves are now `LINKRUN-SAVE-2`. Whole-block
  packets with acknowledgements and redundancy survive 5% loss and 50 ms
  jitter with only stalls; state hashes are exchanged every 60 frames
  and a mismatch stops the session with the frame and the hashes; a silent
  or departed player ends it with a message. Save states are off in a
  network game. Headless `remodel link-net` with fault injection and
  `make link-net-test` (both games over loopback, each host's hash against
  `link-run`'s). `docs/hw/link-board.md` sections 12 and 13: the design as
  built and what internet play would need.
- Linked Daytona draws its 3D scene in a straight run. The original Model 2's
  fixed-function geometrizer hung for good on a display list the game was
  still writing at a vblank (the link check's frames); it now ends that
  frame's list there and carries on. The 2B and 2C native geometrizers'
  hang (a failed command check, a command the program lacks) was not in
  the save state, so a load silently un-hung them; it is now saved (a
  trailing record only present in a halted state: the save format number
  is unchanged and older states load as before). New `make state-roundtrip`
  and `make link-state-check`.

- Texture-pack and look tooling: a live texture-ID pass, ink outlines and toon
  lighting (the Comic picture style, `make look-render`); 2D region
  overrides and the studio's project, batch and region commands; a
  per-frame pack diagnostic and flicker report with stand-ins, holds and
  preloading so replacements stop coming and going; and the catalogue
  (`--catalogue`), which records every texture, tile, layout and object a
  game shows.
- A hidden player window no longer leaks shared memory.
- `make check GPU_TESTS=0` skips the GPU tests with a warning.

## 0.11.1 (2026-11-18): Virtua Striker at its own speed, and fixes

- Virtua Striker ran its match about twice too fast: it sets the board's
  30 Hz mode (`0x98000C` bit 0), which the Model 2B board model ignored.
  Its logic and the geometrizer now step every second frame; a 120 s half
  lasts 125 s (the 4% is display sync; Exact arcade speed removes it).
  Smooth motion has nothing to add for it yet (tabled). Save states made
  before keep the old rate.
- The CRT look no longer brightens the picture (a mid grey was 12.6%
  brighter, highlights up to 60% and clipped); a test holds it.
- Launcher previews run on the JIT, as games do; display sync and clock
  pacing switch with hysteresis instead of flapping, and a late redraw
  catches up at most 2 frames.
- Every `remodel` and `remodel-play` run started by the Makefile is under a
  memory cap (`tools/capped`, `MEMCAP`, default 8G) where systemd is
  available.

## 0.11.0 (2026-11-17): analog sticks as levers

- A gamepad's analog sticks can stand for a game's digital lever: eight
  new bindable stick directions (8-way, a push of at least 0.5 or the
  dead zone, with hysteresis on push and angle so an edge doesn't
  chatter), bindable on the Controls page by moving the stick, in the
  native player and the browser.
- Every game whose stick is digital (the fighters, the shooters) now takes
  the left stick as well as the d-pad by default; games that steer or aim
  with the left stick keep it as an axis, and remapped buttons are left as
  the player set them.
- Cyber Troopers Virtual-On: the left lever on the left stick (and d-pad),
  the right lever on the right stick; shots on the shoulders, dashes on
  the triggers, with face-button alternates.
- Settings files from 0.10.0 load unchanged; save states stay at format 2.

## 0.10.0 (2026-11-17): a new look, release builds, and two more games

- The player's interface, redone: a shared theme; the Esc menu is a side
  panel with save-slot thumbnails; picture styles (Arcade original, Sharp,
  Smooth modern, CRT, Custom) apply live, with a Compare wipe and an
  Advanced page; the launcher is a carousel or a grid with quick resume,
  saves and filters; a Controls page with a picture of the device and
  stick tuning; photo mode's controls are a dock along the bottom edge.
  Sized for 720p up, and usable from a pad or the keyboard throughout.
- Photo mode: no MSAA on top of supersampling, its textures kept between
  frames, and a fallback to a smaller size when the GPU runs out of
  memory, instead of a failed photo (a 4K photo now draws at 7680x4320).
- The JITs are on by default, and Model 2B's SHARCs have one too (copro
  and geometrizer); the i960's plain memory accesses are inline.
- Model 2B: Rail Chase 2 (its ride drive board's network check answered)
  and Cyber Troopers Virtual-On (a link board stub, twin levers).
  Thirty-four games in all.
- Release builds on version tags: a Linux AppImage, Windows, and a
  universal macOS app in a .dmg. CI checks every push.
- A session log, `--perf-log`, `--sound-log`, and GPU memory profiling
  for reports; a draw that panics no longer takes the player down.
- Cleanup: the CLI parses its options once into `Opts`; shared copro FIFO
  helpers in the bus; games list their chips with a `rom()` helper.
- Save states stay at format 2: 0.9.0's load.

## 0.9.0 (2026-11-15): three more games

- Model 2A: Dynamite Cop, with its keyed protection device answered from
  the manifest. Model 2B: Zero Gunner and Pilot Kids (Psikyo), on the same
  keyed device; the i960 now keeps its interrupt table and stack from the
  last reset or reinit, which both needed at boot. Thirty-two games in
  all.
- Save states move to format 2 (the i960's interrupt table and stack);
  older states no longer load.
- Cleanup: shared bit and sign-extension helpers, dead code removed,
  Makefile and web build script tidied.

## 0.8.0 (2026-11-15): the JITs, and five more games

- A JIT for every Model 2 CPU but the 2B's SHARCs (opt-in, `--jit`,
  `make play JIT=1`): the i960, the MB86234 (TGP) and the MB86235 (2C copro
  and geometrizer), on Cranelift, exact to the interpreters (same state
  hashes and lockstep). No recompiled build needed; 1.7-1.8x the
  interpreter, faster than the recompiled build.
- The JITs translate on background workers, so a game never waits for
  them, and keep each game's hot blocks between runs to translate at boot
  (`make jit-warm GAME=x` warms the list; `make jit-hitch` measures).
- Model 2A: Virtua Cop 2, Sky Target, Manx TT Superbike (with its twin
  set) and Motor Raid. Model 2B: Gunblade NY.
- Builds and save states carry the reModel version (`--version`, the
  launcher, the menu's About line).
- Photo mode's photos go to `reModel/<set>/` in the system's pictures
  folder.
- `make clean-stale` deletes old builds Cargo leaves in `target/`.

## 0.7.0 (2026-11-14): the original Model 2, and photo mode

- The original Model 2 board and its sound board (68000, two MultiPCMs, an
  OPN2 as the tempo timer): Daytona USA (all three courses), Virtua Cop
  (two light guns) and Desert Tank play.
- Sonic The Fighters (`sfight`), the Japanese Sonic Championship, as a
  clone.
- Photo mode in the native player (F8): freeze, free camera, stills up to
  8K, depth of field, grading, film effects, motion blur and a 10-second
  time scrub, all without touching the game's own state.
- The player draws on its own thread alongside the next frame's emulation:
  run-ahead with heavy picture settings fits a 60 Hz frame.
- Fixes: the MB86234's floats have no IEEE infinities or NaNs; the i960's
  `scaler` is single precision; the MultiPCM's base rate; the original
  board's black pedestal; ramped keyboard steering for Daytona.
- The browser build rebuilds only the modules whose sources changed, and
  `make web GAME=` builds one game.

## 0.6.0 (2026-11-13): Virtua Fighter 2

- Virtua Fighter 2 (`vf2`, Model 2A) plays: the MB86234's circular
  indexed operands, the 2A's 512K-word texture banks, the geometrizer's
  window carried across frames, and the timer read fix (which also fixed
  Fighting Vipers' ponytail).
- Idle-loop skipping for 18 games, exact to the instruction count.

## 0.5.0 (2026-11-13): visual enhancements and the menu redesign

- Smooth shading, material maps and texture packs, depth buffer,
  anti-aliasing and temporal anti-aliasing, smooth-motion in-between
  frames, bloom.
- The in-game menu and the browser's settings panel in tabs, with picture
  presets (Original, Enhanced) and per-game run-ahead caps.

## 0.4.0 (2026-11-09): Model 2A and the TGP

- Sega Rally Championship (`srallyc`) plays: the Model 2A board, the
  MB86234 TGP running the game's uploaded program, the 2A's polygon ROM,
  textures and fixed-function geometrizer.

## 0.3.0 (2026-11-09): the Model 2B games

- Over Rev (2B), Super GT 24h, Dynamite Baseball '97, Dead or Alive,
  Indianapolis 500, Fighting Vipers, Sonic Championship, Virtua Striker and
  Last Bronx on the Model 2B board (two SHARCs), with native geometrizers.
- The launcher with live attract previews, run-ahead, smooth motion,
  bezels, key and gamepad remapping.

## 0.2.0 (2026-11-06): the Model 2C games

- Sega Ski Super G, Sega Touring Car Championship, Sega Water Ski, Wave
  Runner, Over Rev, The House of the Dead (light guns) and Behind Enemy
  Lines join Top Skater on the Model 2C board.
- The browser build: a game list and a page per game, posters.

## 0.1.0 (2026-11-05): Top Skater

- Top Skater (`topskatr`, Model 2C) plays, in a native window and in the
  browser (WebAssembly and WebGPU): the i960 interpreter and recompiler,
  the Model 2C board, the MB86235 geometrizer, live sound.

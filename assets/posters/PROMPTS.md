# Poster and bezel prompts

Written by `make poster-record` from `posters.json` and `bezels.json`: do not edit by hand. How to write a new one is in
[POSTERS.md](POSTERS.md). Every picture was one call:

> Generate an image: SUBJECT STYLE Save it as NAME.png in the current directory. Reply with the file path only.

SUBJECT is the picture's own text below; STYLE is its look's style text with the picture's slots filled in.
`make poster-print LOOK=default ID=daytona` prints any of them whole.

## Default look

Style:

> Portrait 2:3 poster, 1024x1536. Style: a flat-shaded low-polygon 3D scene in the manner of mid-1990s arcade hardware: crisp facets, clean saturated colours, no outlines, no film grain. One main subject, large, caught in a moment of action, in the upper three quarters of the picture. The scene has no hard bottom edge: toward the bottom quarter {edge}, thinning out into pure black, where a cyan neon wireframe grid floor runs back to a horizon line; the bottom quarter holds nothing else and is kept clear for a title to be added later. Absolutely no text, letters, numbers, logos, brand marks, sponsor decals, signage or stickers anywhere, and no recognisable characters. Original generic design, not based on any existing game, character, cabinet, flyer, poster, film, product or artist.

The first posters were made before the bottom edge became a slot, with `its ground breaks apart into loose facets and fades into pure black` in place of `{edge}, thinning out into pure black`; they are marked "first wording".

### `daytona.webp` (Daytona USA), 2 tries

Idea: Three stock cars nose to tail at the wall, sparks and tyre smoke, low chase camera.

Subject:

> A pack of three boxy stock racing cars nose to tail and door to door at full speed, seen from a very low chase camera just behind the rear bumper of the nearest one, which is large and fills the lower middle of the frame, all tilted on the steep grey banking of an oval speedway that climbs to the right; sparks fly where the nearest car's side scrapes the white concrete wall, tyre smoke streams from the car ahead, the track surface and the catch fence blur past in speed streaks, a packed grandstand behind the fence and dark pines above it, under a deep saturated cloudless blue midday sky. Bright hard daylight. The cars are invented simple shapes in plain solid colours, the nearest red, the others blue and yellow, with no stripes, numbers or decals, not resembling any real car.

Edge: `tyre smoke and sparks trail down off the track`

### `indy500.webp` (Indianapolis 500), 2 tries

Idea: Slipstreaming at full speed under the start gantry, an open-wheeler filling the road.

Subject:

> Two low open-wheel single-seater racing cars at full speed, seen from a very low chase camera right behind the rear wing and fat rear tyres of the nearer one, which is large and fills the lower middle of the frame as it pulls out of the slipstream to pass the other; the grey track, a green catch fence, a row of trees and a long grandstand blur past in speed streaks, an overhead start gantry with blank panels ahead, city blocks beyond under a bright hazy sky. The cars are invented simple shapes, the nearer plain solid yellow and the other plain solid red, with no stripes, numbers or decals, not resembling any real car; each driver wears a plain helmet.

Edge: `the asphalt streaks away in speed lines`

### `srallyc.webp` (Sega Rally Championship), 1 try

Idea: One rally car sideways and close, the dust as the big shape.

Subject:

> A chunky invented three-door rally car with boxy flared wheel arches, a roof scoop and a row of four round rally lamps on its bonnet, caught sideways in a drift on a brown gravel road, seen from a low front three-quarter angle, front wheels turned into the slide, a huge billowing plume of tan dust behind it filling a third of the frame, the road curving away between green grassy hills dotted with round dark green bushes, under a pale blue sky with white clouds. Bright midday daylight. The car is an invented simple shape in plain solid white with no stripes, numbers or decals, not resembling any real car.

Edge: first wording

### `stcc.webp` (Sega Touring Car Championship), 2 tries

Idea: A saloon on two wheels over a chicane's kerb, harbour circuit, evening.

Subject:

> A touring saloon racing car bouncing over the red and white kerb of a tight chicane toward the viewer, seen from kerb level at a front three-quarter angle, its two inside wheels lifted clear of the ground and a puff of tyre smoke behind, the car filling most of the frame's width; a second car close behind it, tyre barriers, a long grandstand, harbour cranes and city blocks in warm low evening light with long shadows. The cars are invented shapes, a wedge-nosed three-box saloon with a deep front air dam and a tall rear wing, the nearer plain solid silver and the other plain solid orange, with no stripes, numbers or decals, not resembling any real car model.

Edge: `the kerb's stripes break up into loose blocks`

### `sgt24h.webp` (Super GT 24h), 2 tries

Idea: An endurance prototype at dusk on a mountain circuit, lamps at you, brake discs glowing.

Subject:

> A closed-cockpit endurance prototype racing car at dusk braking hard toward the viewer into a downhill corner of a mountain circuit, seen from low on the outside of the bend, large, its lamps blazing with long beams, front brake discs glowing orange through the wheels, the lights of two more cars strung out behind it up the hill, a steep forested mountainside and a guard rail close behind, the sky going from orange at the ridge to deep blue above with the first stars. The car is an invented shape in plain solid teal with no stripes, numbers or decals: a narrow teardrop cabin with a bubble canopy between two separate long pontoon front wings, each wing ending in one vertical strip lamp, a low pointed central nose with a single round intake, a tall shark fin behind the cabin and a wide rear wing on end plates; it does not resemble any real car model.

Edge: `the wet road's reflections of the headlights run down`

### `overrev.webp` (Over Rev), 2 tries

Idea: A coupe drifting on an expressway in bright daylight, seen from above the bend.

Subject:

> A two-door coupe drifting through a long curve of an elevated expressway in bright daylight, seen from high outside the bend looking down, the car large and angled across its lane, white tyre smoke curling off the rear wheels, a ribbed grey concrete sound wall and curved street lamps along the barrier, a second car ahead, green wooded hills and a blue sky with white clouds. The car is an invented shape in plain solid magenta with no stripes, numbers or decals: a short fastback with a glass roof that runs in one curve from the windscreen to the tail, a blunt rounded nose with one full-width lamp strip and no grille, wide flared rear arches, a ducktail lip and one full-width tail lamp strip; it does not resemble any real car model.

Edge: `tyre smoke curls down off the road`

### `manxtt.webp` (Manx TT Superbike), 1 try

Idea: A superbike leaned through a seafront corner past terraced houses.

Subject:

> A racing superbike and rider leaned hard over in a fast corner on a closed public road along a town's seafront, seen from low on the inside of the bend at a front three-quarter angle, the rider's knee almost on the road, a terrace of tall pastel-painted houses close on one side and a sea wall with blue railings on the other, blank advertising boards along the kerb, bright sun, blue sky with white clouds. The rider wears plain leathers and a plain helmet with a dark visor. The bike is an invented simple shape in plain solid green with no stripes, numbers or decals, not resembling any real bike.

Edge: `the road's stone wall crumbles into loose stones`

### `motoraid.webp` (Motor Raid), 1 try

Idea: A future bike rider thrusting a lance at you on a track under a red sky.

Subject:

> A rider in plain dark armour on a futuristic racing bike, seen from the front and slightly below, very close and large, leaning out of the saddle and thrusting a long glowing green lance toward the viewer, on an elevated metal race track that curves away behind over an orange desert, a rival bike close behind, under a heavy blood-red sky with dark towers on the horizon. The rider has a plain helmet with a dark visor. The bike is an invented simple shape in plain solid blue with no stripes, numbers or decals, not resembling any real bike.

Edge: `the tunnel's light rings stretch into streaks`

### `waverunr.webp` (Wave Runner), 1 try

Idea: A watercraft in mid-air off a wave by a chevron barrier, a rival in its spray, green headlands.

Subject:

> A sit-down personal watercraft and its rider leaping clear of the crest of a wave, large in the upper middle of the picture, nose high and hull dripping, a wall of white spray thrown out behind it and a rival craft bursting through that spray close at its side. Seen from very low on the water just ahead of it, at a front three-quarter angle. A tropical bay of bright turquoise water, a long floating barrier of red and blue arrow chevrons curving round the course, yellow floating pontoons, steep green headlands with rocky shores, a few palm trees and a pier with tiny faceless spectators. Hard midday sun, a deep blue sky with white clouds. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The rider wears a plain orange life vest, plain black shorts and a plain white helmet with a dark visor. The watercraft is an invented simple shape, a broad flat wedge hull with a blunt nose, a single raised saddle and a straight handlebar pod, in plain solid yellow with no stripes, numbers or decals, not resembling any real watercraft.

Edge: `the water breaks up into spray and falling droplets`

### `vf2.webp` (Virtua Fighter 2), 2 tries

Idea: A flying side kick straight at you, the opponent knocked off the stone ring.

Subject:

> One martial artist in a flying side kick coming straight toward the viewer, the body stretched out horizontal in mid-air and the sole of the kicking foot very large in the foreground, seen from a low camera on a wide square ring of grey stone tiles; behind, at the ring's far edge, a second fighter knocked backwards off balance with one foot over the edge. Behind the ring a courtyard wall with a long roof of orange clay tiles on red pillars, under a deep flat cloudless blue sky. Clear daylight. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The kicker wears white, the other dark blue.

Edge: first wording

### `fvipers.webp` (Fighting Vipers), 1 try

Idea: Thrown through the cage wall on a roof at night.

Subject:

> A square fighting ring on a city rooftop at night, fenced by a cage of red steel rails with hexagonal wire mesh panels, seen from a low camera just outside one corner. One panel of the cage is bursting outward toward the viewer: bent red rails, torn mesh and flat angular plates of body armour flying, and in the gap a fighter in plain padded armour of one solid yellow colour, thrown backwards through it, large. Behind, the dark blocks of towers with small lit windows under a deep blue night sky, cold white floodlight from above, long hard shadows. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours.

Edge: first wording

### `lastbrnx.webp` (Last Bronx), 2 tries

Idea: A staff swung at you on a rainy city crossing, barriers and blank billboards.

Subject:

> One street fighter swinging a long wooden staff in a wide arc straight toward the viewer, the staff's end huge in the foreground with a motion blur arc, seen from low, on the grey asphalt of a closed-off city crossing in flat bright daylight, ringed by yellow and black striped road barriers, tall office blocks and shop buildings with blank billboards and blank vertical banners on every side, a pale sky. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The fighter wears a plain red jacket, loose trousers and trainers.

Edge: `the wet street dissolves into puddle reflections and rain`

### `doa.webp` (Dead or Alive), 3 tries

Idea: Thrown off a red stage by a temple gate as its edge explodes beneath.

Subject:

> One martial artist caught in mid-air, hurled backwards off their feet by a throw, the body large, arched and almost upside down with arms and legs flung wide, sailing over the border of a square open-air stage of dark red tiles; the border is a band of yellow and black warning-striped tiles, and right under the falling body it is erupting in a burst of orange fire, smoke and flying tile fragments. Seen from floor level just outside the stage. At the far side the thrower, small, still in the follow-through. Behind, a wide stone gate with a red tiled roof, palms and a bright blue sky with heaped white clouds. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The thrown fighter wears a plain white sleeveless jacket and loose blue trousers, the thrower plain red.

Edge: `the floor's tiles blow apart into fragments and embers`

### `schamp.webp` (Sonic Championship), 1 try

Idea: A cartoon brawl cloud in a carpet ring among gold pyramids.

Subject:

> A bright cartoon fighting ring seen from a low wide-angle camera: a square crimson carpet with golden swirl patterns, thick twisted red and white ropes strung between fat ornate golden posts, golden desert pyramids behind under a rich blue sky. In the middle of the ring one big whirling cartoon brawl cloud of white puffs with curled motion swirls and yellow five-pointed stars popping out of it, and sticking out of the cloud at odd angles one plain round-toed green boot and one plain orange mitten fist, squashed and stretched like rubber. Candy-bright saturated colours, sunny. No animals, no animal ears, tails, spikes or quills, no faces.

Edge: first wording

### `dynamcop.webp` (Dynamite Cop), 1 try

Idea: A deck chair swung at you by a liner's pool, grey sea daylight.

Subject:

> One agent in a torn white shirt and dark trousers swinging a folding wooden deck chair over the shoulder straight toward the viewer, the chair large and splintering in the foreground, on the open pool deck of a huge ocean liner in pale daylight, steel railings, a green swimming pool, hanging chains and a funnel behind, a grey sea and overcast sky beyond. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours.

Edge: `the deck's planks splinter and fall away`

### `von.webp` (Cyber Troopers Virtual-On), 2 tries

Idea: A stocky robot skating across a platform on water, shoulder missiles away.

Subject:

> One giant battle robot caught in a fast sideways dash, skating low across a floating platform of grey concrete slabs on bright turquoise water, spray and chips flying from its feet, leaning into the dash while two box launchers on its shoulders fire a spread of small missiles on white smoke trails toward the right edge, seen from low and close so it towers, large, against a bright blue sky with white clouds, concrete ramps and pylons far behind. The robot is an invented stocky design in plain solid orange and charcoal grey: a low rounded dome head with one wide dark visor band and no horns, crests or antennae, broad square shoulders, thick forearms with plain fists, no hand-held weapon; it does not resemble any robot from an existing game, show, film or toy.

Edge: `turf and clods of earth fly up and scatter`

### `hotd.webp` (The House of the Dead), 1 try

Idea: A gaunt figure lunging at you in the mansion's courtyard.

Subject:

> Seen through the player's own eyes in the stone courtyard of an old mansion: a gaunt hunched figure in a torn grey lab coat lunging straight at the viewer with both arms reaching, very close and large, its head bowed so that the face is lost in shadow, one small red circular gun-sight ring on its chest. Behind it a two-storey arcade of round arches with stone balustrades and a dark doorway, thin bare trees with a few rust-red leaves. Grey-green weathered stone, pale flat overcast daylight, cold. No blood, no face.

Edge: first wording

### `vcop.webp` (Virtua Cop), 1 try

Idea: A gunman pops from behind a crate, the lock-on ring closing.

Subject:

> Seen through the player's own eyes on a sunny container dock: a man in a plain dark suit and sunglasses leaning out from behind a stack of orange cargo crates and aiming a pistol at the viewer, large, with one big bright green circular lock-on ring closing round him, made of four curved segments. Behind, a warehouse wall, a forklift, cranes and a bright blue sky. Hard midday sun, clean saturated colours. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. (The sunglasses are a plain dark band.)

Edge: first wording

### `vcop2.webp` (Virtua Cop 2), 1 try

Idea: Chasing a van down an avenue, a gunman at its back doors.

Subject:

> Seen from the front seat of a speeding car on a wide city avenue in bright daylight: just ahead, large, a plain white delivery van swerving with its rear doors flung open and a man in a plain dark suit braced inside aiming a pistol back at the viewer; the edge of the car's bonnet at the bottom, shop awnings, parked cars and tall buildings streaking past, a bank of glass skyscrapers ahead. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The van has no markings and resembles no real van.

Edge: first wording

### `gunblade.webp` (Gunblade NY), 2 tries

Idea: From the helicopter, the gun raking a city street in daylight.

Subject:

> Seen from the open side door of a helicopter banking low over a wide city street in flat grey daylight: in the foreground, large, a door-mounted rotary machine gun firing a line of yellow tracer down at the street, where a container truck is blowing apart in a yellow fireball and debris; grey office blocks with blank billboards on both sides, the helicopter's skid at the frame's edge, a white overcast sky.

Edge: `the towers' lit windows scatter into points of light far below`

### `bel.webp` (Behind Enemy Lines), 1 try

Idea: Through the gun's sight, a helicopter swooping over a jungle hill camp.

Subject:

> Seen through the player's own eyes over the twin grips and barrel of a mounted heavy machine gun, large at the bottom of the scene: a military helicopter swooping low over the treetops straight at the viewer, large, tracer rising to meet it, above a green jungle hillside with a dirt track, a wooden fence and thatched huts, tall dark trees, a bright blue sky with white clouds. Hot clear daylight. The helicopter is an invented simple design in plain olive with no markings, not resembling any real aircraft.

Edge: `the river breaks into ripples, reeds and falling water`

### `desert.webp` (Desert Tank), 1 try

Idea: A tank nose-up over a dune crest, gun firing.

Subject:

> A battle tank bursting over the crest of a sand dune, its nose in the air and tracks throwing sand, the main gun firing with a flash and ring of smoke toward the upper right, seen from low below the crest so the tank is large against a white-hot desert sky; rocky outcrops and a line of oil derricks far off. The tank is an invented simple angular design in plain sand colour with no markings, not resembling any real tank.

Edge: `the dune's sand pours away in streams and grains`

### `rchase2.webp` (Rail Chase 2), 1 try

Idea: A mine cart leaping a gap in the rails inside a stone ruin, blasts either side.

Subject:

> A small open mine cart with two riders in mid-air leaping a gap in a broken railway inside a vast hall of sandstone ruins, seen from below and to the side so the cart is large overhead, twisted rails curling at the gap's edges, two star-shaped yellow blasts bursting on the carved stone walls beside it, steel pipes and wooden scaffolds, shafts of daylight through the broken roof. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours.

Edge: `broken sleepers and sparks fall toward the lava glow`

### `skytargt.webp` (Sky Target), 1 try

Idea: A jet rolling through a missile's corkscrew trail over a blue sea.

Subject:

> A jet fighter seen from behind and slightly above, close and large, rolled onto its side with afterburners lit, threading through the corkscrew smoke trail of a missile it has just fired at a distant enemy aircraft, low over a bright blue sea with a few rocky islands, big white clouds on the horizon, a clear blue sky. The jet is an invented simple angular twin-tail design in plain grey with no insignia, markings or numbers, not resembling any real aircraft.

Edge: `the clouds break up into wisps`

### `zerogun.webp` (Zero Gunner), 2 tries

Idea: Seen from above, a gunship banking down an avenue between towers, rockets away.

Subject:

> An attack helicopter banking hard to one side as it dives along a city avenue between skyscrapers, large in the upper middle of the picture, its rotor a blurred disc, two rockets just leaving its stub wings on trails of white smoke toward a small enemy aircraft further down the street, an invented flat dark grey disc-shaped drone with four small ducted fans at its corners. Seen from high above and behind it, looking steeply down into the street canyon. A wide grey avenue with white lane dashes and a crossroads far below, tall tan stone towers and dark glass towers with grids of windows close on both sides, street lamps and a few tiny plain cars. Flat bright daylight with hard shadows across the road; the sky is not in view. The helicopter is an invented simple shape, a blunt box-nosed body with twin tail booms, a ducted fan between them and short stub wings, in plain solid orange with no insignia, stripes, numbers or decals, not resembling any real helicopter.

Edge: `the towers' lower floors come apart into falling window panels and blocks`

### `pltkids.webp` (Pilot Kids), 1 try

Idea: A toy biplane banking round a table leg in a sunny playroom.

Subject:

> A chunky toy propeller biplane, rounded like a wind-up tin toy, banking hard round the leg of a giant kitchen table in a sunny room, seen from floor level so the furniture towers like buildings, the plane large and close, firing a stream of little corks; plain wooden building blocks, a ball and a toy train on the floorboards, sunlight in dusty beams through a window. The plane is plain solid orange with no markings; its pilot is a small plain figure in a round helmet and goggles with no face.

Edge: `the floorboards end in a scatter of toy blocks and corks`

### `topskatr.webp` (Top Skater), 1 try

Idea: A skater in mid-air off a giant ramp, board grabbed, evening city.

Subject:

> A skateboarder in mid-air high off the lip of a giant downhill ramp, crouched and grabbing the board with one hand, seen from below and in front so skater and board are large against the sky, the underside of the board toward the viewer, a long descending course of ramps and rails with a crowd in a grandstand below, city hills with lit windows beyond under a deep blue evening sky. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The skater wears a plain T-shirt, shorts and a plain helmet; the board is plain with no graphics.

Edge: first wording

### `skisuprg.webp` (Sega Ski Super G), 1 try

Idea: A ski racer in a tuck bursting past a gate at you.

Subject:

> A downhill ski racer in a deep tuck bursting past a red gate flag straight toward the viewer, very close and large, skis on edge throwing a sheet of snow, seen from low on the piste, a steep white mountain face with a line of gates above, dark pines and jagged peaks under a brilliant blue alpine sky, hard sun and blue shadows. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The racer wears a plain one-colour race suit, plain helmet and goggles, with no bib number.

Edge: first wording

### `segawski.webp` (Sega Water Ski), 1 try

Idea: A water skier cutting hard off a tropical beach, a wall of spray, a dolphin, seen from the boat.

Subject:

> Seen from the stern of the tow boat, the tow rope running from the bottom of the frame out to a water skier cutting hard across the wake, leaning almost flat with one hand on the handle, throwing up a tall curved wall of white spray that fills a third of the frame, large; beside the skier a dolphin leaping clear of the water in an arc; orange marker buoys on a clear turquoise tropical sea, a white beach with palm trees, parasols and a tiny faceless crowd, heaped white clouds in a deep blue sky. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The skier wears a plain yellow life vest and shorts.

Edge: `the lake breaks into spray and ripples`

### `vstriker.webp` (Virtua Striker), 1 try

Idea: An overhead kick, the ball coming at you, a full stadium.

Subject:

> A footballer upside-down in mid-air at the moment of an overhead bicycle kick, seen from low in front of goal so the player is large, the plain white ball just struck and flying toward the viewer, large in the foreground, a packed stadium of tiny faceless spectators behind, a striped green pitch in bright afternoon daylight, a defender in blue reaching in from the side. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The player wears a plain red shirt and white shorts with no number, crest or sponsor.

Edge: `the pitch's turf tears away in divots`

### `dynabb97.webp` (Dynamite Baseball '97), 1 try

Idea: A batter's full swing, the ball leaving the bat at you, night game.

Subject:

> A baseball batter at the end of a full swing, seen from low in front and to the side, large, the bat wrapped round and the plain white ball leaving it straight toward the viewer with a streak, large in the foreground, dirt flying from the back foot; a floodlit stadium at night with a packed faceless crowd, the catcher and umpire crouched small behind. Every person is a plain low-polygon training mannequin with a smooth blank head, no face and no hair, in plain clothes of solid colours. The batter wears a plain white uniform and a plain blue helmet with no number, letters or crest.

Edge: `the infield dirt scatters in clods and dust`

## Three inks look

Style:

> Portrait 2:3 poster, 1024x1536. Style: a rich hand-pulled screenprint poster on dark paper. The paper is {paper} and shows wherever nothing is printed; only two inks are printed on it: {a} and {b}; where the two inks overprint they make a third, darker tone. Light and volume come from halftone dots and hatched line shading in those inks, never from smooth gradients; visible ink texture and a slight misregistration at the edges of shapes. Three depths: the one bold main shape described above, which must still read in a glance and as a thumbnail 50 pixels wide; behind it a second, quieter read in halftone and thin line: {behind}; and a few small crisp details in the foreground. Rewarding to look at closely, but not cluttered: the main shape stays dominant and the palette stays strictly limited. The {where} fifth of the poster is plain bare paper with nothing printed on it, kept clear for a title to be added later. Absolutely no text, letters, numbers, logos, brand marks, sponsor decals, signage or stickers anywhere, and no recognisable characters. Original generic design, not based on any existing game, character, cabinet, flyer, poster, film, product or artist.

### `daytona.webp` (Daytona USA), 2 tries

Idea: The banking as one red wedge.

Subject:

> The steep banked turn of an oval speedway seen from low on the track, as one huge diagonal wedge of red sweeping from the bottom left to the top right and filling the lower two thirds of the frame. One boxy stock car, a silhouette in the bare paper colour about a third of the frame wide, rides high on the banking just right of centre, tilted with the banking, one long tapering cream speed streak behind it reaching the left edge. A row of evenly spaced cream catch-fence posts with curved tops along the top edge of the wedge.

Paper `deep navy blue`; inks `signal red` and `pale cream`; bare fifth `top`. Behind:

> a tiered grandstand whose crowd is a field of halftone dots, a line of pines, the wire mesh of the catch fence, hatched tyre marks sweeping round the banking, and one more small car far ahead up the track

### `indy500.webp` (Indianapolis 500), 2 tries

Idea: The banked corner as one sweeping band, two cars side by side.

Subject:

> The banked corner of an oval speedway as one great sweeping band of yellow track curving from the bottom right corner up and round to the top left, the largest shape in the picture, seen from high above the outside wall; on it two low open-wheel racing cars in cream, the nearer one large enough to read clearly, side by side at full speed with long speed streaks trailing behind them along the band and a puff of tyre smoke.

Paper `very dark warm brown`; inks `golden yellow` and `pale cream`; bare fifth `bottom`. Behind:

> outside the curve the grandstand as rows of halftone dots with flag poles, inside it the infield with a pit lane and a pagoda-like timing tower in thin line, and rubber marks hatched along the track

### `srallyc.webp` (Sega Rally Championship), 2 tries

Idea: A road ribbon up a hill and a dust cloud.

Subject:

> A dirt road as one bold ochre ribbon that enters at the bottom edge and winds up a hillside in two hairpin bends to a crest. At the lower bend a small boxy hatchback in cream silhouette slides sideways, and from its rear wheels rises one big cream cloud of dust with a scalloped edge, the largest shape in the picture, drifting to the right edge.

Paper `very dark forest green`; inks `warm ochre` and `pale cream`; bare fifth `top`. Behind:

> hills in overlapping layers, round trees, a few small spectators standing on the bank above the bend, stones thrown up by the wheels, and hatched tyre tracks along the road

### `stcc.webp` (Sega Touring Car Championship), 3 tries

Idea: Kerb stripes as one diagonal band, a saloon bouncing off it.

Subject:

> The red and white striped kerb of a race circuit as one broad diagonal band of bold stripes crossing the poster from the lower left to the upper right, the largest shape in the picture. A racing saloon in the bare paper colour with cream keylines, a third of the frame wide, seen from the front three-quarter, bounces over the band with two wheels lifted off it: an invented plain boxy four-door three-box saloon, with a long flat bonnet at the front, an upright square cabin with four side windows, and a long flat boot at the back carrying a tall rear wing; flat slab sides, square corners, a smooth blank nose with no grille and two small square lamps; it does not resemble any real car model.

Paper `deep blue-black`; inks `signal red` and `pale cream`; bare fifth `top`. Behind:

> tyre barriers as rows of small circles, a marshal's post, a grandstand in halftone and rubber marks hatched along the kerb

### `sgt24h.webp` (Super GT 24h), 1 try

Idea: Two headlight beams cutting the night on a mountain circuit.

Subject:

> Two long headlight beams as one pair of pale wedges spreading from a small low racing car silhouette near the top right down to the bottom left corner, the largest shape in the picture, crossing a dark road.

Paper `near-black blue`; inks `pale yellow` and `burnt orange`; bare fifth `top`. Behind:

> the mountain circuit at night: a forested slope in halftone, a guard rail, the dashed centre line of the road inside the beams, two more pairs of headlights far up the hill, and a dawn glow of orange halftone on the ridge

### `overrev.webp` (Over Rev), 1 try

Idea: A rev counter's needle past the red.

Subject:

> The dial of a rev counter as one huge arc of thick tick marks sweeping across the poster, cropped by the edges, with no numerals at all; the last quarter of the arc is solid pink; one long needle in cream points deep into the pink zone.

Paper `near-black violet`; inks `hot pink` and `pale cream`; bare fifth `bottom`. Behind:

> seen through the dial like a windscreen: an expressway's lamps and sound wall converging in halftone, hills and clouds in thin line, and a faint steering wheel rim at the bottom

### `manxtt.webp` (Manx TT Superbike), 1 try

Idea: Bike and rider as one leaning diagonal.

Subject:

> A racing motorbike and its rider leaned over at a steep angle, as one bold diagonal silhouette in the bare paper colour crossing the middle of the poster, the knee almost touching a road drawn as one sweeping green band; behind it a long dry-stone wall in cream runs the width of the poster.

Paper `very dark green-black`; inks `leaf green` and `pale cream`; bare fifth `top`. Behind:

> a terrace of tall houses with bay windows and chimneys, a sea wall with railings, hills and clouds in halftone, and a few spectators leaning on the wall

### `motoraid.webp` (Motor Raid), 1 try

Idea: A light trail S down an elevated track, the bike at its tip.

Subject:

> One long S-shaped light trail in orange, thick at the bottom edge and tapering to a small futuristic motorbike and rider in cream silhouette near the top, the largest shape in the picture, running along an elevated track seen from behind.

Paper `near-black teal`; inks `hot orange` and `pale cream`; bare fifth `bottom`. Behind:

> the track's pylons and guard rails in thin line, dark towers on the horizon under a sky of red halftone, a second rider far ahead, and sparks along the trail

### `waverunr.webp` (Wave Runner), 2 tries

Idea: A floating barrier of arrow chevrons as one curving band round a bay.

Subject:

> A floating course barrier of arrow chevrons as one thick curving band of turquoise chevron marks, wide at the bottom left edge and sweeping up and round to the right across the poster to a far headland, the largest shape in the picture; hard against the inside of the bend, one personal watercraft and its crouched rider as a flat solid cream silhouette with no inner detail, large enough to read, the craft an invented blunt wedge shape not resembling any real watercraft, with a short plume of spray behind it.

Paper `very dark teal blue`; inks `bright turquoise` and `pale cream`; bare fifth `top`. Behind:

> two steep headlands with their rocky shores in hatched lines, wave ripples in halftone dots, three palm trees in thin line, a bare wooden pier on stilts in thin line, and tall cumulus clouds in thin line

### `vf2.webp` (Virtua Fighter 2), 3 tries

Idea: The ring as a diamond, two fighters and one long shadow.

Subject:

> A square stone fighting ring seen from high above at an angle, as one big cream diamond cropped by the left and right edges. Two fighter silhouettes in vermilion, each about a fifth of the poster's height, stand at opposite corners in low guard stances, each casting one very long thin shadow in the bare paper colour across the ring toward the other. The nearer fighter's back foot is on the very edge of the ring. Plain silhouettes, no faces, no hair detail.

Paper `deep indigo blue`; inks `pale stone cream` and `vermilion red`; bare fifth `bottom`. Behind:

> the courtyard round the ring: long tiled roofs on pillars, a stone stair, drifting cloud, and the joints of the ring's stone tiles as thin lines

### `fvipers.webp` (Fighting Vipers), 2 tries

Idea: A body-shaped hole torn in the mesh.

Subject:

> A fence of hexagonal wire mesh in steel blue fills the frame from the top edge down to a single thick orange rail four fifths of the way down. Torn through the middle of the mesh is one big ragged hole in the shape of a body thrown backwards with arms and legs flung wide, showing bare paper, the cut wire ends curling outward round it, and a few small angular orange plates of armour flying off round the hole.

Paper `near-black blue`; inks `steel blue` and `hot orange`; bare fifth `bottom`. Behind:

> seen through the mesh and the hole, a night city of tower blocks with small lit windows in halftone and two crossing floodlight beams

### `lastbrnx.webp` (Last Bronx), 1 try

Idea: A staff as one diagonal bar with its swing.

Subject:

> One long fighting staff as a thick diagonal bar in red crossing the whole poster from the top left to the bottom right, with three broad curved swing arcs fanning from it; at its near end a small crouching fighter silhouette in cream gripping it with both hands.

Paper `near-black warm grey`; inks `signal red` and `pale cream`; bare fifth `top`. Behind:

> a city crossing: office blocks with blank billboards and blank banners, striped road barriers, a pedestrian bridge, and hard shadows hatched on the asphalt

### `doa.webp` (Dead or Alive), 1 try

Idea: A square ring with one corner blown out.

Subject:

> A square arena floor seen straight from above as one thick square outline band in orange filling the poster, with one corner blown apart into a jagged burst of cream fragments flying outward; inside the square, small, one fighter silhouette in a low sweep.

Paper `near-black red-brown`; inks `hot orange` and `pale cream`; bare fifth `bottom`. Behind:

> the floor's tiles in thin line, concentric shock rings in halftone round the burst, and spotlights' pools of light on the floor

### `schamp.webp` (Sonic Championship), 3 tries

Idea: The brawl cloud, a boot and a fist.

Subject:

> One big cartoon brawl cloud with a scalloped edge in sunny yellow fills the upper middle of the frame, cropped by the left and right edges, with curled motion swirls cut out of it in the bare paper colour. Popping out of the cloud: a few crimson five-pointed stars, and sticking out at odd angles one plain round-toed boot and one plain mitten fist in crimson, squashed and stretched like rubber. No animals, no animal ears, tails, spikes or quills, no faces.

Paper `deep royal blue`; inks `sunny yellow` and `crimson`; bare fifth `bottom`. Behind:

> the ring round the cloud: thick twisted ropes on fat ornate posts at the left and right edges, and pyramids and sun rays far behind in the top of the picture

### `dynamcop.webp` (Dynamite Cop), 1 try

Idea: A liner's hull and a porthole with a fist through it.

Subject:

> The side of an ocean liner as one great dark-yellow hull shape filling the lower two thirds, cropped by the edges, with a single big round porthole in the middle; bursting out through the porthole's glass toward the viewer, one clenched fist and forearm in cream with shards flying.

Paper `deep navy blue`; inks `mustard yellow` and `pale cream`; bare fifth `top`. Behind:

> rows of rivets and smaller portholes in line, two funnels with halftone smoke, a string of deck lamps, a moon and waves along the bottom

### `von.webp` (Cyber Troopers Virtual-On), 2 tries

Idea: A braced robot and a fan of six missile trails across the poster.

Subject:

> One giant stocky battle robot braced in a firing stance at the lower left, drawn in orange with charcoal overprint shadows, and from the two box launchers on its shoulders a fan of six missile smoke trails in cream sweeping across the whole poster to the top right corner, widening as they go, the largest shape in the picture. An invented design: a low rounded dome head with one wide visor band and no horns, crests or antennae, broad square shoulders, thick forearms with plain fists, no hand-held weapon; it does not resemble any robot from an existing game, show, film or toy.

Paper `very dark teal`; inks `bright orange` and `pale cream`; bare fifth `bottom`. Behind:

> a floating platform of concrete slabs on water with ripples in halftone, ramps and pylons in thin line, heaped clouds, and panel lines on the robot's armour

### `hotd.webp` (The House of the Dead), 2 tries

Idea: A door ajar and the shadow of a hand in its light.

Subject:

> A tall panelled door standing slightly ajar, seen straight on from low down. Through the narrow gap a wedge of bone-white light falls across the floor toward the viewer, widening as it comes, and inside the light lies the long shadow of a reaching hand with spread fingers, in the bare paper colour. The door's panels are picked out by a few thin shapes of pale green.

Paper `very dark aubergine purple`; inks `pale sickly green` and `bone white`; bare fifth `top`. Behind:

> the hall round the door: a chequered tile floor in perspective, patterned wallpaper, a staircase with turned balusters going up into darkness, and a hanging lamp

### `vcop.webp` (Virtua Cop), 1 try

Idea: The lock-on ring round a man in a doorway.

Subject:

> One big target ring made of four thick curved segments in bright blue fills the middle of the poster, and inside it, small and centred, the silhouette in cream of a man in a suit stepping out of a doorway with a pistol raised.

Paper `near-black blue`; inks `sky blue` and `pale cream`; bare fifth `bottom`. Behind:

> a dockside in halftone: stacked cargo crates, a crane, a warehouse wall with a roller door, and hard noon shadows hatched on the ground

### `vcop2.webp` (Virtua Cop 2), 1 try

Idea: A windscreen with one bullet star, the van ahead through it.

Subject:

> A car windscreen filling the poster as one big rounded shape in pale cream line, with a single bullet hole in its upper right and a star of long cracks spreading from it across the glass, the largest shape in the picture; seen small through the glass, a van in orange silhouette with its rear doors open.

Paper `near-black brown`; inks `warm orange` and `pale cream`; bare fifth `bottom`. Behind:

> through the glass a city avenue in perspective in halftone, awnings and street lamps, and at the bottom the top of a steering wheel in line

### `gunblade.webp` (Gunblade NY), 1 try

Idea: A street canyon and one searchlight beam.

Subject:

> A canyon between two walls of skyscrapers seen from above, the towers as tall red wedges converging toward the bottom of the poster, and down the middle one broad searchlight beam in cream from a small helicopter silhouette at the top, the largest shape in the picture.

Paper `near-black blue`; inks `brick red` and `pale cream`; bare fifth `top`. Behind:

> windows as grids of halftone dots, water tanks on roofs, a bridge far below in thin line, and tracer dashes inside the beam

### `bel.webp` (Behind Enemy Lines), 1 try

Idea: Palm fronds parted on a hill camp and a helicopter.

Subject:

> Two huge jungle palm fronds in green, one from each side, as the largest shapes in the picture, parted in the middle to show a small helicopter in cream silhouette hovering over thatched huts on a hill.

Paper `very dark olive green`; inks `jungle green` and `pale cream`; bare fifth `bottom`. Behind:

> a dirt track and a fence winding up the hill in thin line, tall trees in halftone, vines and smaller leaves, and a column of smoke

### `desert.webp` (Desert Tank), 1 try

Idea: Two tread tracks over the dunes to a tank.

Subject:

> Two parallel tank tread tracks as one bold winding band of sand-yellow chevron marks, wide at the bottom edge and narrowing over three dune crests to a small tank in cream silhouette on the top crest, its gun raised.

Paper `very dark brown`; inks `sand yellow` and `pale cream`; bare fifth `top`. Behind:

> the dunes' shadow sides in hatched lines, wind ripples in halftone, a low sun, and distant derricks in thin line

### `rchase2.webp` (Rail Chase 2), 1 try

Idea: The track's plunge as one swooping line.

Subject:

> A mine railway as one bold pair of rails with sleepers in orange, swooping down from the top left, round a loop-like plunge and off the bottom right, the largest shape in the picture, with a small open mine cart and two riders in cream silhouette at the steepest point.

Paper `near-black red-brown`; inks `lava orange` and `pale cream`; bare fifth `top`. Behind:

> carved stone blocks and pillars of a ruin in thin line, wooden scaffolds, hanging vines, and a starburst of halftone where a shot strikes the wall

### `skytargt.webp` (Sky Target), 1 try

Idea: A contrail loop with the jet at its tip.

Subject:

> One long white contrail as a single looping ribbon in cream, rising from the bottom, turning a full loop in the middle of the poster and ending at a small delta-wing jet silhouette near the top right, the largest shape in the picture; round the jet, a thin diamond lock-on marker in blue.

Paper `deep sky blue-black`; inks `pale cream` and `bright blue`; bare fifth `bottom`. Behind:

> a sea with small rocky islands far below in thin line, cloud tops in halftone, a sun with line rays, and two distant jets as small darts

### `zerogun.webp` (Zero Gunner), 1 try

Idea: A rotor disc from above as one great ring over the street grid.

Subject:

> A helicopter's spinning rotor seen from straight above as one great ring of orange with four blurred blade strokes inside it, filling the width of the middle of the poster, the largest shape in the picture; under its centre the helicopter's body as a cream silhouette with twin tail booms, and its dark shadow thrown on the street below.

Paper `very dark slate grey`; inks `warm orange` and `pale cream`; bare fifth `bottom`. Behind:

> the avenue's lane dashes in thin line running from top to bottom, a crossroads in thin line, flat tower roofs as blocks of halftone dots on both sides, rows of windows down the towers' sides in hatched lines, and street lamps as small ticks

### `pltkids.webp` (Pilot Kids), 1 try

Idea: A toy plane through an arch of building blocks.

Subject:

> A great arch built of plain wooden building blocks in orange, with no letters or pictures on them, filling the poster and cropped by the edges, the largest shape in the picture; flying through the arch toward the viewer, a small chunky toy biplane in cream silhouette.

Paper `deep warm teal`; inks `toy orange` and `pale cream`; bare fifth `bottom`. Behind:

> floorboards in perspective in thin line, a ball and a toy train, and window light falling in halftone bars

### `topskatr.webp` (Top Skater), 1 try

Idea: A skateboard from underneath, filling the sky.

Subject:

> The underside of a skateboard seen from directly below, as one big rounded deck shape in lime green crossing the poster on a diagonal, cropped by the edges, with its two trucks and four wheels in cream, and the small silhouette of the skater's hand gripping its edge. The deck is plain, with no graphics.

Paper `deep blue-violet`; inks `lime green` and `pale cream`; bare fifth `bottom`. Behind:

> far below, a ramp course and grandstand in halftone, city hills with lit windows, and speed lines hatched past the board

### `skisuprg.webp` (Sega Ski Super G), 1 try

Idea: A mountain face with one S of ski track.

Subject:

> A steep mountain face as one big wedge of cream snow filling the poster from the top right down to the bottom left, with a single S-shaped ski track cut into it in the bare paper colour, a row of small blue gate flags along the track, and a tiny racer silhouette at its lower end throwing a fan of spray.

Paper `deep blue-black`; inks `pale cream` and `bright ice blue`; bare fifth `top`. Behind:

> pines along the piste's edge, rock bands and ridges in hatched line, safety netting, and blue halftone shadow across the snow

### `segawski.webp` (Sega Water Ski), 1 try

Idea: A fan of spray and the tow rope.

Subject:

> One tall curved fan of spray in cream sweeping up from the lower left to the top of the poster, the largest shape in the picture, and at its base a small water skier in orange silhouette leaning hard, with the tow rope as one straight thin line running to the bottom right corner.

Paper `deep sea blue`; inks `pale cream` and `warm orange`; bare fifth `top`. Behind:

> the wake as two diverging lines of halftone foam, marker buoys, a leaping dolphin, and a beach with palms and parasols in thin line under heaped clouds

### `vstriker.webp` (Virtua Striker), 1 try

Idea: A goal net bulging round the ball.

Subject:

> A football goal net seen from behind the goal, its mesh as a grid of cream lines filling the poster, bulging outward toward the viewer in the middle where a plain ball in green has just struck it, the largest shape in the picture; through the mesh, small, a player silhouette with arms raised.

Paper `very dark pitch green`; inks `pale cream` and `bright green`; bare fifth `bottom`. Behind:

> the stadium through the net: stands as bands of halftone dots, floodlight pylons, the goalposts and the pitch's stripes in thin line

### `dynabb97.webp` (Dynamite Baseball '97), 1 try

Idea: The ball huge over the floodlights.

Subject:

> A baseball as one big cream disc with two curved rows of red stitches, filling the upper middle of the poster and cropped by the right edge, flying over a stadium; far below it, small, a batter silhouette in the follow-through of a swing.

Paper `deep night blue`; inks `pale cream` and `signal red`; bare fifth `bottom`. Behind:

> floodlight towers with halftone glare, the stands as bands of dots, the infield's base paths in thin line, and a motion streak behind the ball

## Ink bezels

Style (no subject; five slots):

> Wide 16:9 image, 1672x941: {scene}, drawn as a rich hand-pulled screenprint on dark paper. In the upper middle is the screen opening: a 4:3 rectangle with slightly rounded corners, exactly 54 percent of the image width and 72 percent of the image height (903 by 677 pixels: its width is 1.33 times its height, it is not a widescreen), horizontally centred, its top edge 5 percent below the image top; it is filled with plain flat pure black and is completely empty. {round} The paper is {paper} and shows wherever nothing is printed; only two inks are printed on it: {a} and {b}; where they overprint they make a third, darker tone. Depth and detail come from halftone dots and hatched line shading, with a little ink texture and misregistration; the scene has a foreground, a middle and a background, the background only in faint halftone. The print is low in contrast and mostly dark, so that it stays quiet beside a bright picture in the opening: no large light areas, and the halftone fades out to bare paper toward the image's left and right edges, whose outer tenth is plain bare paper. Every lamp and button is drawn switched off: a plain dark disc inside a thin ring of ink. Absolutely no text, letters, numbers, logos, brand marks, sponsor decals, signage or stickers anywhere, and no recognisable characters. Original generic design, not based on any existing game, character, cabinet, flyer, poster, film, product or artist. Seen perfectly straight on, flat, symmetrical, no perspective, filling the whole image edge to edge.

### `kind-racing.webp`, 1 try

Scene: `a race-control gantry over a pit lane at night, built around a giant screen`. Paper `deep navy blue`; inks `signal red` and `pale cream`. Window as measured `384,47,903,677`; feather 134 px. Round the opening:

> A steel gantry beam frames the opening, with one narrow band of small chequer squares directly under it. Left and right of the screen one tall lattice tower each, carrying a column of three large round lamps; behind the towers, faint in halftone, grandstand roofs, a catch fence and pines. Across the bottom band a low console: in the exact centre one large round button, to the left of it a row of four identical rounded-rectangle buttons side by side; kerb stripes along the console's top edge.

### `kind-fighting.webp`, 1 try

Scene: `a martial arts courtyard at night, built around a giant hanging screen`. Paper `deep indigo blue`; inks `vermilion red` and `pale stone cream`. Window as measured `384,47,903,677`; feather 134 px. Round the opening:

> The opening hangs from two cords. Left and right of the screen the end of a tiled roof with upturned eaves on a pillar, and under each eave two round paper lanterns hanging on cords, one above the other; behind them, faint in halftone, more roofs, a stair and drifting cloud. Across the bottom band the front edge of a raised stone stage with a simple geometric border, and in its exact centre one round gong disc.

### `kind-shooting.webp`, 1 try

Scene: `a shooting gallery booth in the hall of an old house, built around a giant screen`. Paper `very dark aubergine purple`; inks `pale sickly green` and `bone white`. Window as measured `384,47,903,677`; feather 134 px. Round the opening:

> Along the top beam above the opening a row of ten small round bulbs. Left and right of the screen one tall arched window each, with bare tree branches outside it in line and halftone; round them faint patterned wallpaper and wood panelling. Across the bottom band a counter with two stations mirrored left and right: each a pistol-shaped toy light gun lying flat in a cradle, with one large round lens beside it; in the exact centre two small round buttons side by side.

### `plain.webp`, 1 try

Scene: `a plain print border for any picture, built around a giant screen`. Paper `very dark blue-grey charcoal`; inks `pale cream` and `muted cyan`. Window as measured `384,47,903,677`; feather 134 px. Round the opening:

> Round the opening a moulded picture frame drawn with thin keylines and hatched shading, a small quarter-circle ornament at each corner; round it, faint in halftone, a pattern of plain concentric arcs like sound waves spreading from the frame and fading out. Across the bottom band, centred, a row of three round buttons, the middle one larger.

### `kind-sports.webp`, 1 try

Scene: `a stadium at night, built around a giant scoreboard screen`. Paper `very dark pine green`; inks `pale cream` and `bright grass green`. Window as measured `385,47,903,677`; feather 230 px. Round the opening:

> A plain steel scoreboard frame surrounds the opening. Left and right of the screen one tall floodlight pylon each, carrying a block of four large round lamps, two above two; behind the pylons, faint in halftone, curved tiers of stands filled with a crowd of dots, and flags without emblems. Across the bottom band the edge of a pitch with mown stripes and one white touchline, and on it, in the exact centre, one large round button with one smaller round button on each side.

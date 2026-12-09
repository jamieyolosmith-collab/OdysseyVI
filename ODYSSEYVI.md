# OdysseyVI 1.1.3B69 (beta)

- Multiplayer: opt in to host-owned story actors and vehicles. Shared police and mission actors get priority over ambient spawns. Fixed shared NPC walking and running.
- Trainer → World: cycle streamed texture detail or hide the grass and tree G-buffer passes. These visual changes are local and last for the session.

- Direct IPv6: add a private server by IPv6 address, see its name and ping, and join it from the launcher.
- Multiplayer street races: share a map waypoint, type `/race create`, have friends type `/race join`, then line up in vehicles and type `/race start`. The server announces the first entered driver to reach the finish. The organiser can cancel, and entrants can leave.
- When player names are enabled, nearby off-screen friends appear at the edge of the HUD with their name and distance. The marker moves as the camera turns.
- Races require the B69 server. Compass markers require the B69 trainer. Both use the existing multiplayer protocol.

# OdysseyVI 1.1.3B68 (beta)

- The launcher displays and checks the packaged release version, including when it checks for a trainer update.
- The Windows release includes the matching trainer. Existing installations receive it when updating to B68.
- The updater checks the version marker when present before replacing an installation.

# OdysseyVI 1.1.3B64 (beta)

Smoother sync. Players only (the server stays on B61).

- **Running is smooth.** A new walk was started whenever the point a player runs towards moved 3 m (every
  half second at a run), each a small restart, and they were moved by hand at 2.5 m off (often, at a run).
  Now a new walk starts only when their way turns 25 degrees or more, or the walk nears its end; they're
  sped up a pace when 1 m behind and only moved by hand when 4 m off. (Your B63 log: legs moving in 82 to
  100% of frames: walking works.)
- **Cars turn with the driver.** Their vehicle is given the driver's own turning speed as well as the
  catch-up, so it turns as they do rather than late and then all at once.
- **Planes and helicopters bank smoothly.** In the air, a vehicle is turned towards the pilot's tilt and
  heading smoothly (B63 held it level and jumped it round when it banked).
- **Police are shared.** While a player is wanted, the police after them are sent to the players near
  them (they were left out as the game's "kept" things), so you see the fight.
- **The log says what the shared world is doing:** every 10 s, the cars and people sent, heard and drawn.
- **Joining asks for No traffic and No pedestrians.** The launcher says multiplayer needs both off (the
  traffic, pedestrians and police come from the players), with a button that turns them off and joins.

# OdysseyVI 1.1.3B63 (beta)

Players only (the server stays on B61).

- **Other players really walk (found in the game's own code).** The walk command was being turned down
  by the game every time: its arguments are packed tighter than the trainer was giving them, so the game
  read a time limit of 0 and dropped the walk at once. That's why the walk never showed since B47 (B62's
  log: "move ratio 0.0" every time). The walk now gets them as the game reads them, so other players'
  legs and arms move as they walk, run and sprint.
- **Other players' vehicles drive instead of floating.** Their vehicle had its rotation and its whole
  velocity (up and down too) set every frame, which held it off its springs with its wheels still. Now
  it's turned by a turning speed and moved by a speed, so the game's own physics carry it: wheels roll at
  the speed it goes (and it isn't held braked by the driver), the springs work and it sits on the road.
  Its rotation is only set outright when it's far off (a crash, a flip, a teleport).
- **No more remaking a player over and over.** B62's log showed a player's person made again several
  times in 10 seconds ("they changed character"). A change of character now has to last 1.5 seconds, and
  the log says which models it was between.

# OdysseyVI 1.1.3B62 (beta)

Fixes from your log. Only the players' games need updating; the server stays on B61 (same multiplayer
version, 11).

- **Other players' vehicles now show with No traffic on.** No traffic stops the game's vehicle makers, and
  that stopped the trainer's own too: every vehicle for another player (and every car of the shared world)
  timed out ("the game didn't finish making it in time"). The trainer's own vehicles are now let through
  while it makes them.
- **Other players walk instead of sliding.** Their person was moved by hand towards where they really are
  whenever it was more than 0.75 m off, which was nearly every frame, and that stops a walk from being
  drawn: they glided along standing still. Now the walk is left to catch up (a pace faster when they fall
  behind), and the person is only moved by hand when more than 2.5 m off. A new walk is also no longer
  started every second while their legs weren't seen moving (each one starts from standing).
- **The log says how walking goes:** every 10 seconds, for each player moving on foot, how often their
  legs were moving and the game's move ratio for them (0 still, 1 walk, 2 run, 3 sprint).

# OdysseyVI 1.1.3B61 (beta)

Voice chat, grenades and rockets that fly true, and server scripts. Update everyone and the server
(multiplayer version 11).

- **Proximity voice chat:** hold **N** to talk to the players near you (within 50 m), louder the closer
  they are. A player talking shows "(talking)" after their name, and "Talking" shows on your screen while
  you do. The microphone is only opened while you use N (and closed 10 seconds after). Uses the default
  microphone and speakers in Windows' sound settings.
- **Thrown and launched weapons:** grenades, molotovs, sticky bombs, flares, rockets and launcher rounds
  are sent as the thing itself (where it left the hand and how fast), and thrown or fired the same way in
  everyone else's game: the same arc, and rockets with their trails. Before, others only saw the shots
  along the aim.
- **Server scripts:** like FiveM's resources. Put a PowerShell, Python or Node script in the server's new
  `resources` folder: it hears joins, leaves, chat, deaths and its own chat commands (/like-this), and can
  say things, message, kick, ban, teleport, freeze or heal players. Comes with an example that welcomes
  each player and adds /online and /report (an alert for admins). How they work: `resources\README.txt`.
- **Vehicle mods:** looked into, but the game has no script command to set them (or paint) that can be
  trusted yet, so they still aren't shared.

# OdysseyVI 1.1.3B60 (beta)

**One shared world**, like FiveM's OneSync: players near each other see the same traffic, pedestrians,
parked cars and police. Update everyone and the server (multiplayer version 10).

- **Same street for everyone:** where players are together (within 300 m), only one game makes the traffic
  and pedestrians: the lowest player number's. The others make none there, clear their own, and draw copies
  of that player's cars (with their drivers) and people, moving as they do.
- **Every game shares what it made:** each player's game sends the cars and people around them (within
  150 m), so the police chasing a wanted player, and the parked cars they shove, are the same for all.
- **Kills and wrecks for everyone:** shooting a copied pedestrian or wrecking a copied car is sent to the
  game it belongs to, which does the same, so everyone sees it dead or burning.
- **How far:** copies are drawn within 200 m, up to 48 at once. Nothing to switch on.
- **Not shared yet:** smashed street furniture and fires (only what explodes with a car or a person).

# OdysseyVI 1.1.3B59 (beta)

Safer servers, more for admins, and a scoreboard. Update everyone and the server (multiplayer version 9).

- **Lasting player IDs (licenses):** each OdysseyVI install now has its own key, kept in
  `%LOCALAPPDATA%\victory\data\multiplayer-key.txt`. Servers know a player by it, like FiveM's `license:`,
  whatever name they use. Bans and the whitelist can go by license, so changing your profile name no longer
  gets round a ban.
- **Server passwords:** set one in OdzAdmin's Settings. The launcher's server list shows a Password badge
  and a box to type it in before Join.
- **A line when full:** players wait their turn ("you're 2 of 3 in line") instead of being turned away; the
  first in line gets the next free place.
- **Scoreboard:** hold **Page Up** in the game to see everyone on the server, with their number and ping.
- **OdzAdmin:**
  - *Player actions:* teleport a player to another player, freeze, unfreeze and heal them (their game does
    it at once and tells them in the chat).
  - *Player List:* everyone who has played here, by license, with first and last seen, time played and
    joins. Any of them can be banned by license even when they're offline.
  - *Notes and history:* each player's window has admin notes and everything admins did with them.
  - *Restarts & Messages:* daily restart times (UTC) and "restart in 1, 5 or 15 minutes, or now", counted
    down in the game's chat. Everyone's game joins again by itself. Plus timed messages, said in turn.
  - *Rules and alerts:* turn off trainer god mode and invisibility on your server (players are warned,
    then kicked after 30 seconds). Alerts for broken rules, players moving impossibly fast (often a trainer
    teleport), and restarts.
  - The first-time PIN now shows on its own lines in the server's window.
- **Game file check:** before Play, the launcher checks the game folder. Downloads that haven't finished
  (like `movies.rpf.!ut`), missing files and, for build 1.0.2.1, files of the wrong size are listed plainly,
  instead of the game stopping itself a second in.

# OdysseyVI 1.1.3B58 (beta)

**OdzAdmin**, a web admin panel for your server, in the style of txAdmin. It's built into the server: open
http://localhost:40120 on the server's PC, or http://your-server's-address:40120 from any browser.

- **First time:** the server's window (and server-log.txt) shows a PIN. Enter it in the panel and make your
  admin account. Add more admins on the Admins page.
- **Dashboard:** players online, uptime, network traffic, a 24-hour player chart, announcements and "kick
  everyone".
- **Live Console:** everything the server says as it happens (joins, chat, spawns, admin actions), with a
  filter, and announcements from there too.
- **Players:** a live list on the right of every page, plus a full table. Click a player to see their
  address, ping, time online, health, wanted level and where they are, and to message, warn, kick or ban
  them (2 hours to permanent).
- **Bans:** by name and by address (except the server's own machine), lifted any time, and added by hand.
  A banned player is told why and until when.
- **Whitelist:** only listed names can join while it's on.
- **Settings:** server name, message of the day (shown to each player as they join), most players, and on
  or off the server list. All saved at once, with no restart.
- **History:** every admin action, who did it and when.
- In the game: announcements, messages and warnings show in the chat as "Server". A kicked or banned
  player stays out until they reconnect, instead of joining again by themselves.
- What the panel keeps is in the `odzadmin` folder beside the server. Passwords are stored salted and
  hashed (PBKDF2-SHA256). It's plain HTTP, so use a strong password. `--no-admin` turns it off, and
  `--admin-port` moves it.
- The server scripts now also open TCP 40120. On a rented server, allow TCP 40120 in the hosting
  company's firewall too.
- Same multiplayer protocol as B57 (8). Update the server to get the panel.

# OdysseyVI 1.1.3B57 (beta)

More sync work: smoother, fairer and lighter on the network. Nothing new to switch on.

- **Smoother on bad connections:** each player's movement is now timed by when it happened on their side,
  not when it reached you, so a late packet no longer makes them stutter. How far behind they're drawn now
  adjusts per player: about 60 ms on a steady connection, more (up to 350 ms) on a shaky one.
- **Faster updates at speed:** while driving fast, you're sent 30 times a second instead of 20.
- **Far players cost less:** the server sends you players over 400 m away twice a second instead of every
  update. Their person isn't drawn past 400 m (taken away past 450 m), and they stay on the radar. This
  matches FiveM and keeps a full 32-player server light.
- **The driver leaving no longer deletes your ride:** if you're in another player's car when they leave
  (or go far away), the car stays and is yours to drive.
- **What a player spawned stays when they leave:** it's left to the game instead of vanishing. Clearing
  their spawns still removes them.
- **Two players in one seat:** when two players end up in the same seat of the same car, whoever was there
  first keeps it, and the other moves to a free seat (or gets out if there's none).
- **Interiors:** other players inside shops, garages and safehouses are placed in the same room on your
  side, so the game shows them.
- **Vehicle weapons:** shots from a vehicle's own guns (tanks, armed helicopters and cars) are shared, and
  shots from inside a vehicle now start just outside it instead of hitting the shooter's own car.
- **Not possible:** clothes (the game keeps them in the story character's own inventory, which other
  players' people don't have) and where someone is looking (no command to look at a spot was found).
- **Update everyone and the server:** multiplayer messages are now version 8.

# OdysseyVI 1.1.3B56 (beta)

Sync only: other players look and move more like they really are. Nothing new to switch on.

- **No more floating:** while someone's vehicle is still being made on your side, they're hidden instead
  of sitting in the air, and they appear in it once it's there. A passenger now waits for their driver's
  car instead of getting a second car of their own at the same spot.
- **Bumping into each other:** cars are no longer forced to their exact angle every frame. A crash or a
  bump now shows before the car settles back, and small position fixes go through the car's speed instead
  of shifting it, so you can push against each other.
- **Falling over:** other players' people now fall over like anyone when hit by a car or a blast (not when
  you just walk into them), and get up the game's own way. When someone falls over on their side, their
  person is knocked over on yours too. Thrown off a bike or jumping out of a moving car, they fall out
  instead of calmly climbing out. Passengers getting out now climb out of the car too.
- **Car doors, tyres and windows:** doors (including the bonnet and boot) open and shut as theirs do,
  burst tyres burst, and broken windows break. A repair puts them back.
- **Parachutes and reloading:** their parachute opens when theirs does, and their person reloads when they
  do.
- **No dropping through the world:** the ground is loaded around other players and their vehicles wherever
  they are, so far-away players don't fall through the map or hang in the air.
- **Still not shared, because the game has no command to set them:** paint, horn and siren.
- **Update everyone and the server:** multiplayer messages are now version 7.

# OdysseyVI 1.1.3B55 (beta)

Much more of each player is now shared, so you can properly interact.

- **Fighting:** punches, kicks, rams with a vehicle, and anything else that isn't a bullet now hurt the
  other player for real. The damage you do to their person is sent to them and they take it. Bullets
  already worked. Their god mode still protects them, and "Their shots can hurt me" off keeps you safe.
- **Their moves:** when they jump, climb or skydive, their person does too. When they get in a vehicle,
  their person walks up and gets in the game's own way, doors and all (if close enough). When they get
  out, they climb out and the vehicle stays parked where they left it.
- **Aiming:** when they aim, their person raises the gun and points it where they're aiming, standing
  or walking.
- **Health and wanted level:** shown with their name, for example "Jamie  45%  ★★". Their wanted stars
  also show on the radar.
- **Wrecks and explosions:** when their vehicle is wrecked, it blows up for everyone. Their explosive
  bullets explode for everyone too.
- **Steering:** their vehicle's front wheels turn as they turn.
- **Animations:** any trainer animation they play on themselves plays on their person for everyone. It
  stops when they move off.
- **Bodyguards:** their hired bodyguards appear for everyone and walk after them (up to 7).
- **Invisible:** when they turn invisible, they're invisible for you too, with no name tag or radar dot.
- **Pings and waypoints:** press **Num /** to ping where you're pointing. Everyone sees it over the spot
  and on the radar (a white diamond) for 12 seconds. On the Multiplayer page, "Share my map waypoint"
  shows yours to everyone for 3 minutes, and "Go to …'s waypoint" teleports you to the latest one shared.
- **Not shared, because the game has no command for it:** falling over (ragdoll), car doors outside
  getting in and out, paint, horn and siren. A shared waypoint is a marker, not a waypoint on the map.
- **Update everyone and the server:** multiplayer messages are now version 6.

# OdysseyVI 1.1.3B54 (beta)

- **Join starts the game.** On the launcher's Multiplayer page, Join (on a listed server, or on one added
  by its address) now starts the game straight onto that server. There's no need to go back to the main
  page and press Play.
  - If the game is already running, Join offers to restart it on the new server (or keep it for next
    time).
  - Multiplayer needs the trainer, so with the trainer off, Join says so instead.
- Same multiplayer protocol as B52 and B53, so no server update is needed.

# OdysseyVI 1.1.3B53 (beta)

- **1,414 named places to teleport to.** Teleport → Places: by region and district (Vice City, Vice
  Beach, the Keys, the towns, the counties), "Nearest to me", or search them all. You land on the ground
  there. The positions are the community's map markers (GTA VI Landmarks Data, through Kerosene), so a
  few may be a little off.
- **Search long lists by typing.** Every long page has a **Search…** row first: vehicles by class and A to
  Z, people, weapons, animations, places, saved spots and the wardrobe. Pick it and type. The list narrows
  as you type, matching every word in any order. Enter keeps the search, Esc clears it. While you type,
  the keyboard goes only to the search, never the game.
- **Every vehicle, A to Z.** Vehicles → "Every vehicle, A to Z (search)" lists every vehicle model the game
  has, named ones first, all in one list to search.
- **The menu on a controller.** RB + d-pad left opens and closes it. D-pad up and down move (hold to
  scroll), A or d-pad right picks, B or d-pad left goes back. While the menu is open, those buttons are
  the menu's only.
- **Relationship and criminal status** (Player page). Pin Jason and Lucia's relationship (1/4 Running on
  empty to 4/4 Hot together) and their criminal profile (Psycho, Violent, Hardened, Professional), or leave
  it to the story. A pin is set again every two seconds. The story can lock the relationship at times; the
  menu says when.
- **Wardrobe (experimental)** (Player page): what Jason or Lucia owns and wears, by category, from the
  game's own wardrobe. Put pieces on, take them off, take everything off, save up to three outfits and
  change back, or go back to the story outfit. Each change makes your character again in place so the
  new look shows; if that can't be done, the change stays in the wardrobe and shows after a reload.
- **Freeze everyone around** and **Riot** (World page). Freeze holds every person and vehicle within
  80 m still and lets them go when switched off. Riot arms everyone within 60 m and sets them on each
  other; "The riot includes me" adds you as a target.

# OdysseyVI 1.1.3B52 (beta)

- **Server list.** The launcher has a new **Multiplayer** page listing every OdysseyVI server running,
  each with its name, how many are playing (out of 32) and the delay to it. Click **Join** and that's
  where you play next time the game starts. Servers on your home network show too, and a private server
  can be added by its address.
  - Every OdysseyVI server tells the OdysseyVI server list (141.98.157.46) it's running, every 20
    seconds. It shows on the list within 20 seconds and drops off a minute after it stops.
  - Name a server in `server-name.txt` in its folder. `--private` keeps one off the list.
- **One game of 32 per server.** Rooms and room codes are gone: everyone on a server plays together,
  up to 32 players (was 16 a room).
- **Your name is your launcher profile's name.** The name box is gone from the launcher; rename your
  profile to change what others see. The Trainer page's multiplayer box is replaced by a button to the
  new page.
- **Update everyone and the server:** multiplayer messages are now version 5. The list host
  (141.98.157.46) must run B52 too for the list to fill.

# OdysseyVI 1.1.3B51 (beta)

- **Smoother players.** Each other player is drawn a tenth of a second behind, gliding between their
  real positions instead of guessing ahead of the last one. Late or bunched-up updates no longer make
  them jump. If updates stop, they carry on along their way for up to half a second.
- **Radar.** A round radar at the bottom right shows everyone in the room around you: your arrow in the
  middle, the way you face at the top. Players on foot are pink and players in a vehicle amber, each
  with their name. Anyone further than 300 m sits on the edge. It shows players who aren't drawn near
  you yet, too. The game's own map markers aren't known in this game's commands yet, so this is
  OdysseyVI's own.
- **Chat.** Press **T** in the game, type, and press **Enter** to send or **Esc** to cancel. While
  you type, your keys go only to the chat, not the game. Lines show at the left for 15 seconds, and
  everything said is also in the server's window and in log.txt.
- **Shooting.** The others hold the weapon they have out, and their shots are fired from their gun here,
  with the sound, tracer and hit. A shot aimed at you hits you where you are. "Their shots can hurt me"
  on the Multiplayer page turns that off for you, and then their shots pass over your head. When someone
  dies, their person falls here too and comes back when they do.
- **Vehicle details.** Their vehicle's damage (body and engine) is matched, and repaired when they
  repair theirs. Its lights come on at night. Paint colours, horn and siren aren't shared yet: this game
  has commands to read those, but none known to set them.
- **Shared spawns.** A vehicle or person you spawn with the trainer appears for everyone in the room, in
  the same place. "Delete spawned people" removes everyone's copies, and things a player spawned go when
  they leave. Up to 20 of each player's are kept. "Share what we spawn" on the Multiplayer page turns this
  off.
- **Update everyone and the server:** multiplayer messages are now version 4.

# OdysseyVI 1.1.3B50 (beta)

- **Names over the other players.** Each player's name floats over their head, or over their car while
  they drive. Past 50 m it also says how far away they are, and names further than 400 m aren't shown.
  The nearest name is drawn on top. "Names over players" on the in-game Multiplayer page turns them off.
- Same multiplayer protocol as B49: a B49 server works with B50.

# OdysseyVI 1.1.3B49 (beta)

- **Multiplayer: the others really run around.** In B48 they stood still and then jumped to where you
  were. The game's walk was being restarted five times a second, and a new walk starts from standing, so
  they never got going. Now each walk is left to run, aimed ahead of where they're going. It's only sent
  again when they turn, change pace or stop. A gentle pull each frame keeps them on the right spot
  without stopping their legs.
- **Their vehicles show.** Their car is checked twice a second and shown if the game left it hidden. Its
  pull no longer stops the car's own movement. A vehicle that can't be made is tried again every five
  seconds, and the log says why.
- **Shared time and weather.** The first player in the room sets the time of day and the weather for
  everyone. Anyone more than a minute off is put right, and a weather change is passed on. Turn it off on
  the in-game Multiplayer page ("Share time and weather"). "Time and weather from" shows who sets it.
- **The Multiplayer page shows how it's going:** how many updates you send a second, and how many you get
  from each player.
- **log.txt says what's happening every 10 seconds:** for each player, how many updates arrive a second,
  how far their person is drawn from where they really are, and whether their legs are moving or their
  vehicle is there. If anything still looks wrong, send log.txt.
- **Update everyone and the server:** multiplayer messages are now version 3 (they carry the time and
  weather). B47 and B48 trainers and servers won't see B49 ones.

# OdysseyVI 1.1.3B48 (beta)

- **The multiplayer server has a console window,** like other game servers. Install-Server.cmd (run as
  administrator) now starts it in its own window, showing everything live: a "Running: N players in M
  rooms (up 1h 05m)" line every 30 seconds, and everyone joining and leaving. It opens again whenever you
  log in, and restarts by itself if it ever stops. On a rented server, close Remote Desktop with the X
  (don't sign out) and it keeps running.
  - Installing replaces the B47 background server.
  - The background version is still there as **Install-Server-Background.cmd**, with
    **Watch-Server.cmd** to see it live.
- The server stamps each line with the time (UTC).
- **Start-Server.cmd and Install-Server.cmd check the server is in their folder,** and say plainly if it
  isn't (an unextracted zip, or Windows Security removed it) instead of "not recognized".
- Same multiplayer protocol as B47: a B47 server and B48 trainers mix.

# OdysseyVI 1.1.3B47 (beta)

- **Multiplayer: the other players walk and drive.**
  - **On foot:** they walk, run and sprint after where they really are, using the game's own walk, and stop
    and turn their way when they stand still.
  - **Driving:** a vehicle of their model is made with them at the wheel. It's driven by their speed and
    direction, with their tilt, so it moves, turns its wheels and leans like theirs.
  - **Passengers:** get in their vehicle and you ride along; they sit in yours when they ride with you.
- **Windows server, the easy way.** It's now in the release zip's `Multiplayer-Server` folder.
  - **Start-Server.cmd** (double-click) runs it on your PC. It lets it through the firewall and shows the
    addresses to give your friends.
  - **Install-Server.cmd** (as administrator) makes it start with Windows, for a PC or rented Windows
    server that stays on. **Uninstall-Server.cmd** removes it.
  - `docs/multiplayer.md` covers renting one.
- **Update everyone and the server:** multiplayer messages are now version 2, so B46 and B47 trainers (and
  servers) don't mix.
- **Launcher:** updates now always take the release's own OdysseyVI zip, even with other files beside it.

# OdysseyVI 1.1.3B46 (beta)

- **Multiplayer, first test.** Friends play in the same world. Everyone runs the trainer and joins the
  same room on the same server, and each sees the others as people where they really are.
  - **Launcher:** Trainer → Multiplayer has the server, your name and the room code. Leave the server
    empty to play alone.
  - **In game:** Num * → Multiplayer shows whether you're connected, the delay and who's in the room.
    Pick a player to go to them.
  - **Server:** `odysseyvi-server.exe` (Windows) and `odysseyvi-server-linux-x64` (a rented Linux
    server) come with this release. It's a small UDP relay on port 7788, up to 16 players a room, and it
    never talks to the game's own online services. `docs/multiplayer.md` has the setup.
  - **First version:** the other players slide rather than walk, and in a vehicle you see them without it.
    Walking, vehicles, shooting and a shared world are next.
  - Everyone needs this same version.

# OdysseyVI 1.1.3B45 (beta)

- **Far-away cars.**
  - World → **"Remove cars that appear far away"**: every second, cars found 40 to 400 m from you are
    removed with their drivers. It leaves alone your own car, your bodyguards', anything a mission or
    script keeps, and anything a player drives.
  - With the launcher's **No traffic** on, the parked-car makers across the whole map are now also turned
    off every two seconds (the game's own "vehicle makers in an area" command).
  - Experimental → **"Count the cars around me (to 400 m)"** says how many real cars there are at each
    distance (and puts each in log.txt). If far-away cars show on screen but this finds none, they're only
    drawn, not real cars, and that tells us where to look next.

# OdysseyVI 1.1.3B44 (beta)

More from the community's trainers, mostly Kerosene's (credits below). Untested in the running game
by us: save first and report what works.

- **People and bodyguards (new page).**
  - **Spawn a person:** about 2,300 people in 9 categories (story characters, police, gangs, animals,
    ambient men and women, workers, mission people). Each is checked to be a person in this game first.
    "Remove the people I spawned" clears them.
  - **Become a person:** you turn into any of them where you stand (in your seat if you're driving).
    Your story character is kept hidden under you, never deleted. **Back to my character** brings them
    back, and it happens by itself if the person you became dies.
  - **Become the nearest person** (not story or mission characters), and **switch to the other
    character** (Jason / Lucia). Save first for both.
  - **Bodyguards:** hire one or three (up to 7), choosing the kind (private security, SWAT, coast guard,
    bouncers, hitman...), their weapons and their health (up to invincible). They join your group, follow
    you, get in your vehicle and fight with you. "Dismiss them all" sends them away.
- **Weapons:** give any weapon by the game's own name, by group (pistols, rifles, shotguns...), give every
  weapon, and fill your ammo. They're given as inventory items, which is what the story characters keep.
- **Animations (new page):** the game's own 1,400 scenario animations in 19 groups (sit, lean, dance,
  smoke and drink, phone, workout...), on you or on the nearest person; "Stop the animation".
- **Free camera** (Teleport): fly anywhere while hidden; turning it off puts you back where you started.
- **Position and speed on screen** (Player): with the menu closed, the menu's card shows your map
  position and speed.
- **Saved spots by category:** name a line in `saved-spots.txt` "Category|Name X ... Y ... Z ..." and it
  goes under that category in Teleport → Saved spots. (No community menu has a built-in list of places
  yet, so this is how to build one.)
- **Run speed fixed:** B43's x1.25 to x3 did nothing (the game ignores a move rate above 1.15, as Kerosene
  found). It now goes up to x1.5, the game's own rate plus a small push, as Kerosene does.
- **How:** these run as jobs over several frames, on a fiber of the trainer's switched to from the game's
  script frame (ViceHook's and Kerosene's way). People are made with the game's own "make a person" task,
  held until it's done (ViceHook's research), with Kerosene's way of finding the game's thread block on
  VIctory layers. Only for the 1.0.2.1 game: anything else and these rows say why they did nothing.

Credits: Kerosene by ACDevkit (MIT): people and weapon lists, animations, the model changer, weapon
giving, bodyguard kinds, run speed; ViceHook by 0x000NULL (MIT): making people (tasks, tokens, holds);
command IDs from ScriptHook VI's NativeDB (CC BY 4.0).

# OdysseyVI 1.1.3B43 (beta)

The best parts of the community's trainers, brought into Txcizware (credits below).

- **Every vehicle by its name.** All 325 vehicles the game has a name for are built in, with the
  name the game shows ("'90 Annis Elegy", "Ubermacht Rebla GTS"...). Vehicles → "Every vehicle by
  class" lists them under Super, Sports, Sports Classics, Muscle, Coupes & Sedans, SUVs & Pickups,
  Off-Road, Vans & Buses, Motorcycles & Bicycles, Industrial & Utility, Emergency & Military, Boats,
  Helicopters, Planes, Trailers & Trains and Unsorted. "All vehicles in the game" now shows names too,
  named ones first. Each model's ID was checked against its name's hash.
- **Get in after spawning** (Vehicles, on by default): a vehicle you spawn puts you in its driver's
  seat once it appears.
- **Teleport page:** to the map waypoint (waits for the ground to load, then sets you on it), into the
  nearest vehicle, to the other character, forward / up / down 5 m, fly through anything (W/S along
  the camera, Space/Ctrl up and down, Shift faster), Save this spot, and **Saved spots**: every spot
  in `saved-spots.txt`, picked to go there. Rename a spot by editing the text before " X " in the file.
  In a vehicle, the vehicle goes with you.
- **Player:** god mode now also makes you truly invincible (not just healed every second); police
  ignore you, everyone ignores you, never fall over, invisible, unlimited stamina, run speed (up to
  x3), super jump, freeze in place, launch up, bring the other character here.
- **This vehicle** (Vehicles): repair and clean, indestructible, keep it repaired, engine power (up to
  x50), speed boost, stop, jump, fix the tyres, flip upright, open / shut / lock / unlock the doors,
  engine on, never fall off a bike.
- **Weapons page:** endless ammo, explosive bullets (what you aim at), one-shot kills.
- **World:** time -1 hour, morning / noon / evening / midnight, follow the PC's clock, game speed
  (slow motion), weather (11 kinds) and keep it, rain, wind, traffic and pedestrian amounts (none to
  x2), no random police / trains / boats, everyone runs away, gravity, clear the area (50 m).
- **No traffic / No pedestrians (launcher) work harder:** with either on, the game's own "this
  frame's traffic / pedestrian amount" commands are also set to none every frame.
- **Script hook fix:** call.txt now calls each command from its real start. Earlier builds jumped in
  a few bytes late, past the command's first pushes, which could crash the game on the way back.
- **How it works:** once a frame, inside the script command the game's scripts ask for most ("the
  player's character"), on one script thread, the trainer runs its own commands (ViceHook's way).
  Script hook → "Features in the game's scripts" says Running once you're in the game. Launcher:
  Trainer → "Turn off the menu's teleport, player, vehicle and world extras" turns all this off
  (`VICTORY_TRAINER_SCRIPT=0`) if it ever causes trouble.

Credits: features and command use from ViceMenu / ViceHook by 0x000NULL (MIT); command IDs and the
vehicle names table from ScriptHook VI's NativeDB by modpapi (CC BY 4.0); display names from GHST
Trainer by yrndeen (GPL-3.0-or-later); vehicle classes, spawn-and-get-in from Kerosene by ACDevkit
(MIT); the model-name hash from MandyMenu by Tsuremen (GPL-3.0-or-later). Untested in the running game
by us: please report what works.

# OdysseyVI 1.1.3B42 (beta)

- **Beach sand drawn.** The terrain asks for its beach pieces as "n wide, 0 high"; the Xbox runs
  that as one row, but the translation ran it as nothing, so the sand wasn't drawn (a dark band at
  the waterline). Mesh draws now run one-dimensional, as on the console (VIctory-NVIDIA #996, shown
  to bring the sand back in VIctory-AMD-Linux #55). On by default; Community fixes → Picture →
  "Turn off the beach sand fix" puts it back as it was (`VICTORY_MESH_ONE_DIM=0`). With "Fix
  smeared or blocky ground" on as well, the sand gets the right tiles.

# OdysseyVI 1.1.3B41 (beta)

- **Real map coordinates.** Player → "Position on the map" now shows where you are on the whole map.
  The game keeps a position as a 32 m square plus a spot within it; earlier builds showed only the spot
  within the square.
- **Save this spot.** Player → "Save this spot" adds your map coordinates to `saved-spots.txt` (trainer
  folder), ready for teleporting once the game's move-the-player code is found.
- **Traffic test walk-through.** Experimental → Traffic test switches → "Try each in turn" holds each
  switch at 0 for 8 s, one after another, saying which on the status line: watch the far-away cars and
  note the one that makes them go.

# OdysseyVI 1.1.3B40 (beta)

- **Vehicle types named.** "All vehicles in the game" now shows Planes, Quad bikes, Helicopters,
  Motorcycles, Bicycles, Boats, Kayaks, Train cars and Trains (types 1, 2, 5, 7, 8, 9, 10, 12, 13,
  found by spawning each). The other type numbers still show as "Type N" until they're identified.

# OdysseyVI 1.1.3B39 (beta)

- **All vehicles in the game.** Vehicles → "All vehicles in the game" lists every vehicle model the game
  has (read from its own model list), grouped by the type number in each model's info. What each type
  number is (car, bike, boat...) isn't known yet; unnamed ones show their model ID until named.
- **Model snapshot.** Vehicles → "Save a model snapshot" writes `model-snapshot.txt` (trainer folder):
  every vehicle model with its numbers and any text in its info, to work out real names and the
  muscle/sports/super groups.
- **Faster vehicle names in the log.** A spawned model's ID is read straight from its info (as the
  game's own "entity's model" command does) instead of searching the whole model list.
- **Script-command recorder (launcher: Trainer → "Record script commands").** Logs which of the game's
  script commands its scripts call, how often, and the values of the first calls of each
  (`script-calls.txt`, `script-call-counts.txt`). Ctrl+F10 in game drops a numbered marker. For test
  sessions only; off by default.
- **No traffic: the population's this-frame traffic multipliers held at 0 too** (as the game's own
  scripts do when they want no cars), and No pedestrians holds its people multiplier at 0.
- **Traffic test switches (Experimental).** Nine population switches and five multipliers the game
  keeps, each can be held at 0 (or 1) from the menu, to find the one behind the far-away cars.

# OdysseyVI 1.1.3B38 (beta)

- **B37's far-away car hook is gone** (it was in the way of every stand-in, every frame, and cost frame
  rate), and with it the Experimental page's "Remove far-away cars".
- **Far-away cars stopped where they're made.** The low-detail cars in the distance are stand-ins made
  from the world's placements of moving vehicles, by one function, before any real car. With No traffic
  on it now makes none, so none appear, near or far.
- **Lighter census.** The vehicle settings setup isn't counted any more (it ran tens of thousands of
  times a minute), and the model of a vehicle being made is only read while No traffic is off.

# OdysseyVI 1.1.3B37 (beta)

- **Far-away cars (experimental).** The low-detail cars in the distance aren't made by either vehicle
  maker: they're stand-ins, light entities in a pool of their own, drawn at low detail and turned into
  real cars as you near them (with the makers stopped, the turning fails and they vanish, which is why
  running through them makes them go). The trainer now counts the stand-ins the game looks at, and the
  menu's Experimental page has "Remove far-away cars": with No traffic on, every stand-in the game looks
  at is turned at once, however far away, so it vanishes. Save first: it's a test.

# OdysseyVI 1.1.3B36 (beta)

- **No traffic: the second vehicle maker stopped too.** B35's log showed its block working (tens of
  thousands of attempts a minute answered "none made") but some cars still appeared: the game has a
  second vehicle maker. With No traffic on it now answers "none made" as well.
- **Spawned vehicles no longer hang in the air.** The game's spawner puts them 10 m ahead and 2 m above
  the player's middle, and they stayed there; they're now put at the player's height.
- **Every spawn is logged with its model**, `spawned <name> = model 0x…`, so a vehicle identified in
  the game can be named (vehicle-names.txt now, built into the next versions).

# OdysseyVI 1.1.3B35 (beta)

- **No traffic, at the vehicle maker every car goes through.** B34's census showed the game making its
  traffic through its general vehicle maker (the one the vehicle cheats use too), not the two B34 stopped.
  With No traffic on, that maker now answers "none made" to everything but the trainer's own spawns;
  every caller takes that as no vehicle. The log counts calls by where they came from and how many were
  stopped. Missions that need a car may not get one while it's on.
- **More vehicles to spawn.** Every model the trainer sees the game make (with No traffic off: traffic,
  parked cars, mission cars) is added to the menu's Vehicles page and kept in seen-vehicles.txt, so the
  list grows as you play. Names come from vehicle-names.txt beside the log (`0x<hash> <name>` a line):
  the game's own names aren't readable from its data yet.
- **Txcizware looks better**: a gradient banner with the name, a bar with the page and the selected
  row's place, switches for On/Off, chevrons for pages, a scrolling list (ten rows at a time, with a
  scrollbar), and the status marked.
- **PortWatch estimate by the PC, not just the settings.** "OdysseyVI on this PC" now counts the
  processor as well as the graphics card next to the Lab's PC (RTX 4070, Ryzen 7 7700X), the PC's real
  video memory and RAM, and the picture size far less steeply (this layer's work is mostly the
  processor's, which doesn't shrink with the picture).
- No pedestrians: still not working (its switch says so).

# OdysseyVI 1.1.3B34 (beta)

- **No traffic, third try: stopping the vehicles where they're made.** B33's run showed the game asking
  the trainer for the traffic density (and getting 0) while cars kept coming, so density isn't what
  limits this game's traffic. Now the trainer goes to the game's vehicle makers instead: the one that
  makes a vehicle from a description (used by population code, never by scripts) answers "none made"
  while No traffic is on.
- **Vehicle census.** Every way the game makes a vehicle (its vehicle settings setup, called by all 36 of
  them) is counted by where it was called from, and the log lists them every 10 seconds while cars are
  being made, with how many No traffic stopped. If any traffic still gets through, the log shows exactly
  which maker it came from for the next beta.

# OdysseyVI 1.1.3B33 (beta)

- **No traffic and No pedestrians, for real this time.** A tester's B32 run showed the B30 hook
  working, yet cars still spawned: the seven-group density it holds at 0 isn't what the traffic count
  uses. The vehicle population works out how many cars it wants from its own traffic density (a
  number the game sets back to 1 every frame and scripts lower), and the people population from a
  people density; the trainer now answers both of those getters, with 0 while held empty. New
  launcher switches No traffic and No pedestrians (Trainer page); Empty streets is now everything
  (both, plus the seven groups). These are launcher-only now: the in-game menu's Traffic and people
  page is gone. The log says when
  the game first asks for each, so a run shows whether they're the ones it uses.

# OdysseyVI 1.1.3B32 (beta)

- **B31's trainer engine, built.** B31's release had no trainer engine (one missing line in the new
  money code stopped it compiling); this is B31 with that fixed, and the trainer now has a check of
  its own that builds and tests it before a release.

# OdysseyVI 1.1.3B31 (beta)

- **The trainer engine updates itself.** With the trainer on, Play now downloads this version's
  trainer engine first when the one installed is missing or from an older version (a tester's
  run of B30 was still on the B29 trainer, so B30's traffic fix never ran).
- **Money in one step.** The Money page is now Cash now, Set my cash to… and Find my cash (first
  time only). After the finder sets your cash once, the trainer traces where the game keeps it back
  to the game's own data (pointer paths, up to three deep), saves them to trainer-cash.txt in
  OdysseyVI's folder, and from then on Set my cash works straight away, every session. The amount
  most paths agree on is shown as Cash now, and only places holding it are written.

# OdysseyVI 1.1.3B30 (beta)

- **Money finder: only places still holding your last amount are written.** A tester's run wrote
  to 20 places, some of which had changed to other numbers since the last search (other things,
  not cash); now those are left alone. Three seconds after setting, the log says which places
  kept the new amount and which the game put back: that tells the shown copies from where the
  game really keeps it.
- **Map marker probe removed**: one of the 57 commands it called crashed the game.
- **Empty streets, for real.** 1.1.3B28 wrote 0 through the game's density setter every frame, but
  the game sets the densities back to normal every frame and its population code read them after
  that: traffic hardly changed. Now the game's density getter (what the population code reads,
  where 0 means "spawn none") goes through the trainer, which answers 0 for every group held empty.

# OdysseyVI 1.1.3B29 (beta)

- **The trainer menu is Txcizware, and opens with Num \*** (the number pad's star key; it was
  Ctrl+F2). Num \* never reaches the game; the whole number pad doesn't while the menu is up.
- **Money finder** (menu → Money): the game's cash command isn't identified yet, so the trainer
  finds where your cash is kept, as Cheat Engine does: type your cash with the number pad (Num +
  done, Num - delete, Num . cancel) and it searches the game's writable memory for it; spend or
  earn some, type the new amount, and the places narrow; with 64 or fewer left, type the amount
  you want and it's written to all of them. Each place is logged (in the executable, in your
  character, or elsewhere) so a later version can go straight to it. Save first.

# OdysseyVI 1.1.3B28 (beta)

- **Empty streets.** The game keeps a spawn density for seven groups of traffic and people, put
  back to normal every frame; the trainer can now hold any of them at zero every frame, through
  the game's own setter (the one its density commands call). Launcher: Trainer page → "Empty
  streets" (all seven, from the start). In the game: trainer menu → Traffic and people → Empty
  streets, or each group on its own (which group is cars and which is people isn't known yet).
- **Vehicles: the motorcycle, by name.** Of the game's nine cheat vehicles only the motorcycle's
  model is registered in this build (the other eight aren't, so even the game's own cheat makes
  nothing); the menu lists just that one.

# OdysseyVI 1.1.3B27 (beta)

- **Trainer menu → Player → Position**: where you are (X, Y, Z), live, read from your character's
  own position (where the game's "player position" code reads it).
- **Trainer menu → Script hook → Probe: map marker**: calls the 57 script commands that take
  nothing and give back a position, once each, and writes every answer to the trainer log; with a
  map marker placed, the one that gives the marker's spot is the one teleport needs. They only
  read, but it's a probe: save first.
- Vehicle 1's model isn't registered in this build of the game (the game's own cheat can't make
  it either); the other eight are untried.

# OdysseyVI 1.1.3B26 (beta)

- **The trainer engine builds again**, so the trainer menu, god mode and the vehicle fix from
  1.1.3B25 are in its download (1.1.3B25's trainer engine didn't compile, so that release had none).

# OdysseyVI 1.1.3B25 (beta)

- **Trainer menu in the game: Ctrl+F2**, worked with the number pad (Num Lock on): Num 8/2 up and
  down (hold to keep moving), Num 5 or 6 to pick, Num 0 or 4 back. While it's up the number pad
  reaches only the menu. Pages: Player (god mode, heal, never wanted, clear wanted, wanted +1),
  Vehicles (nine), World (next weather, weather back to normal, +1 hour, freeze the clock), Script
  hook (run call.txt) and Experimental (the game's cheats 0, 3 and 4, not yet named). The last
  thing done shows under the rows. Drawn by the overlay's window, at the right of the picture.
- **God mode**: the health cheat again about every second while it's on.
- **Vehicles spawn now.** The game's vehicle cheat makes nothing while the vehicle's model isn't in
  memory, and one pressed once never had it (a tester's nine presses ran nine cheats and made no
  vehicle). The trainer now asks for the model (and keeps asking), waits until it's in, then runs
  the cheat; up to 600 frames. All of it comes from the cheat's own code.
- The trainer engine is per version: on the Trainer page, download it again after updating.

# OdysseyVI 1.1.3B24 (beta)

- **Water works again (you fell through it).** 1.1.3B18 stopped copying one kind of the graphics
  card's small maps back to the game (128x128 R16G16_UINT) to try to fix the beach ground, and
  1.1.3B17's "Test: missing ground on beaches" stopped another; one of those is the water the
  game's own code stands you on. All four kinds are copied back again, as before 1.1.3B17, and
  the test toggle is gone (it did nothing for the beach). Everything else since stays.

# OdysseyVI 1.1.3B23 (beta)

- **Trainer page in the launcher** (Game → Trainer). "Download trainer" fetches this version's
  trainer engine (`victory-trainer.exe`, now built with every release) and puts it beside the
  engine; "Use the trainer" starts the game with it. The page lists the keys (Ctrl+F5 health and
  armour, F6 wanted, F7 wanted up, F8 vehicle, F9 weather, F11 script hook calls, F12 time) and
  how to use the script hook (natives.txt, call.txt, the trainer folder button).

# OdysseyVI 1.1.3B22 (beta)

- **Script hook (in trainer builds: `Build-OdysseyVI.cmd trainer`).** The game's script commands
  ("natives") are found by their own code: called with a negative argument count, each writes
  its 64-bit hash where its first argument goes, so a scan finds every one (6,867 in 1.0.2.1).
  They're listed in `%TEMP%\odyssey-trainer\natives.txt` (hash and offset), and **Ctrl+F11**
  runs the calls in `call.txt` beside it on the game's own thread, where its cheats run: one a
  line, `0x<hash> [args...]` (whole numbers, numbers with a point for floats, text in quotes),
  with what each returned in the log. The names aren't known yet: the hashes are neither GTA V's
  nor a plain hash of the names, so finding which is which is the next job.
- `Build-OdysseyVI.cmd trainer` builds the trainer engine (it was described but not wired up).

# OdysseyVI 1.1.3B21 (beta)

- **Easy graphics → Frame generation: Off, Low, Medium, High, Extreme.** Low is FSR 3 (one
  generated picture per real frame when the frame's data is ready), Medium FSR 3 with "More
  generated frames" (one before nearly every frame, up to 8 ms more delay), High and Extreme
  Lossless Scaling 4× and 8× (FSR 3 off with them; Lossless Scaling must be installed from
  Steam). FSR 3 makes one picture a frame at most. Input answers at the real rate whatever the
  level; past Medium the delay barely grows, and the screen is the limit: at about 20 real
  frames a second High fills an 80 Hz screen and Extreme a 160 Hz one; past the refresh rate nothing more is seen.

# OdysseyVI 1.1.3B20 (beta)

- **More generated frames** (Community fixes → Smoothness, off until turned on): with frame
  generation (FSR 3) on, a tester's run had a generated picture before only about 42 of 100
  frames: the game's work is turned into graphics card work on several threads, so a frame's
  depth and motion were often not copied yet when it was shown (5,258 presents with none, 4,974
  copies replaced unused). With this, a present waits up to 8 ms for them
  (`VICTORY_FSR_FG_WAIT_MS`, at most 16).

# OdysseyVI 1.1.3B19 (beta)

- **Q no longer brakes in a car.** The default keys had the bicycle's front brake on Q after the
  radio, and where the radio action isn't live the bike brake took Q, which in a car is the
  brake/reverse trigger. Q is now the radio (tap: next station; hold: the radio wheel) and cover
  on foot. New installs and "Reset" get it; an existing keys file is changed in Controls (remove
  "INPUT_VEH_PUSHBIKE_FRONT_BRAKE" from Q).

# OdysseyVI 1.1.3B18 (beta)

- **The ground under you on beaches should stay put.** The section of ground you stood on (the
  game's most detailed one) broke into a black mirror showing the sea, and only that one. The
  graphics card's 128x128 R16G16_UINT textures were being copied back into the game's memory
  every frame because the ocean has maps of that sort too; one of that size and format looks to
  be the terrain's page table, the map of which ground tile goes where, and copying it back put
  an old or scrambled one in its place. They're no longer copied back (`VICTORY_TEXTURE_BACK`
  is now the ocean's three maps); boats float on those and are unchanged.
- The radio is on **Q** in a vehicle already (tap: next station; hold: the radio wheel), and on
  comma, period and the mouse wheel.

# OdysseyVI 1.1.3B17 (beta)

- **The mouse is taken as soon as the game is in front, no click needed.** It used to wait for a
  left click inside the window; a tester's log had the game in front for five minutes with the
  mouse never taken, so moving it turned nothing (one punch later, it worked: that was the
  "works after a while" too). It's taken whenever the game's window is in front with the cursor
  in it; Alt-Tab and the other letting-go keys still let it go, and after those a click takes it
  back.
- **Community fixes → Picture → "Test: missing ground on beaches"**: copies back only the
  ocean's two maps, not the two smaller kinds that may be the ground around the player (the
  sand under Jason vanished and showed the sea).

# OdysseyVI 1.1.3B16 (beta)

- **The mouse's log line says whether its motion reached the game.** A tester's mouse turned
  nothing on foot or in a car while its raw reports came in (800 every 10 s). The line every
  10 s now also counts the polls that put the stand-in pad's right stick off centre and the
  game's reads of that pad: motion with no stick says the look lost it; stick with no reads says
  the game is reading something else.

# OdysseyVI 1.1.3B15 (beta)

- **Fix black sand and roads that stay black** (Community fixes → Picture, off until turned on;
  from crbns/victory-tapin r35, first found by crossducking, RAZDA4A-XEN 75333d7b): the game
  streams some textures in through a temporary second address of the same memory, and the
  texture drawn from the lasting address was never told, so sand, asphalt and car parts stayed
  black for 500 to 3,800 frames. With it on, a write through one address of pages the game shows
  at others (DirectStorage reads, views mapped over them, views let go) makes the textures at the
  others due again (`VICTORY_ALIAS_TEXTURES=1`). A tester's black beach stayed black with the gray
  stand-in for missing textures on, which is what pointed here: the texture was there, with old
  bytes.

# OdysseyVI 1.1.3B14 (beta)

- **"Copy every shader result back" now warns that it can break characters.** On a tester's PC
  it put black blocks on Jason's vest and spikes on his arms; turning it off fixed him.

# OdysseyVI 1.1.3B13 (beta)

- **Mouse look keeps working when the raw mouse reports stop.** Your last log had the mouse
  taken but no raw report for up to 40 s at a time while keys were being pressed, and
  registering for them again every 2 s didn't bring them back (something else in the game's
  process takes them). The cursor is put back in the middle of the window every 4 ms anyway, so
  how far it got from there is the mouse's motion too: after 150 ms with no raw report, the view
  turns by that instead, until raw reports come again. Windows' pointer speed and "Enhance
  pointer precision" affect it while it's in use. The log says each time it takes over.

# OdysseyVI 1.1.3B12 (beta)

- **The session summary's tip goes a step down from the texture quality you have** (it said
  Medium even on Low). On Low it points to the three Graphics card memory fixes instead, when
  they aren't all on.

# OdysseyVI 1.1.3B11 (beta)

- **F6 for lockpicking and hotwiring** (Community fixes → Smoothness, off until turned on):
  the two-ring minigames want each stick held at one point. Press F6 when the rings appear and
  the mouse moves the right stick to a place and leaves it there (look only turns while the mouse
  moves), and A/D walk the left stick round its ring in 4° steps, on each press and each of
  Windows' key repeats, staying put when let go; W/S do nothing meanwhile. F6 again puts mouse
  look and walking back. `VICTORY_PRECISE_KEY` takes another key (names as in the keys file).
- **Easy graphics → Shadows: Game, Lighter, Lightest.** Without ray tracing the game's bounce
  light finds nothing, and OdysseyVI's stand-in for it fills shaded places from the light on
  screen at 0.8 of it, with creases darkened at full strength: shadows came out too dark.
  Lighter gives them 1.15 of it with creases at 0.75, Lightest 1.5 with creases at 0.5
  (`VICTORY_AMBIENT`, `VICTORY_AMBIENT_SHADE`). Sunlit places stay as they are, and no pipeline
  is rebuilt. With ray tracing on, the game's own light, as before.

# OdysseyVI 1.1.3B10 (beta)

- **Hold R to mash (easier hotwiring)** (Community fixes → Smoothness, off until turned on):
  holding R presses it again on each of Windows' key repeats, about 30 times a second, so
  hotwiring and other tap-fast prompts don't need frantic tapping. The presses go through the
  game's own keyboard events, like every key press (not from a thread of OdysseyVI's, which is
  what brought "Controller disconnected" with smooth steering). `VICTORY_MASH_KEYS` takes other
  keys too (names as in the keys file, comma separated).

# OdysseyVI 1.1.3B9 (beta)

- **The menu's list of pages scrolls** when it doesn't fit the window; the title and the button
  at the bottom stay put.
- **Easy graphics: resolution and presets keep the texture sharpness in force.** With no
  sharpness of its own, a DLSS mode brings its own (Quality −0.58, Balanced −0.79, Performance
  −1.0, DLAA 0), and a new value rebuilds every pipeline. Picking a resolution or a preset on
  Easy graphics now writes the current value down first, so the pipelines stay as they are.
  **Sharp** is −0.58 (DLSS Quality's, what most caches were made with) whatever the mode.

# OdysseyVI 1.1.3B8 (beta)

- **Easy graphics presets no longer change texture sharpness.** Sharpness (`VICTORY_LOD_BIAS`)
  is built into every pipeline's samplers, so a new value makes them all again once: a black
  screen in game until they're made (about 2,000 here, 15–20 minutes). Picking Low in 1.1.3B6
  did exactly that. The sharpness row now says so ("Rebuilds pipelines") and points to Warm Used
  Pipelines. Going back to a value used before is instant.

# OdysseyVI 1.1.3B7 (beta)

- **Hard drive check:** before Play, the launcher says if the game or a cache folder is on a
  hard drive (a spinning disk) and why that makes textures late and the game stutter.
- **One cache folder:** changing the shader & pipeline cache's folder (Shaders & Tune or
  Advanced) offers to move the texture cache into the same folder, so both caches live together.
  (Choosing the texture cache's folder already takes the shader cache along when it's there.)
- **After-session summary:** when you close the game after two minutes or more, a short card
  says how it went in the world (menus, loading and warm-ups left out): average and lowest fps,
  how long the graphics card was over its memory budget, how many textures waited for room, and
  how low the PC's memory got, with a tip when one stands out. It's read from the log on your
  PC, and nothing is sent anywhere. "Don't show again" turns it off.
- **Fairer PortWatch estimate:** the "You" marker uses the in-world frame rate from those
  summaries, allows for your graphics card next to the Lab's RTX 4070 (roughly, from published
  averages), and shows its working.

# OdysseyVI 1.1.3B6 (beta)

- **New page: Easy graphics** (first in the menu). The main picture settings in plain words,
  like GTA V's menu:
  - **Preset:** Low, Medium, High or Ultra sets texture quality, sharpness and resolution at
    once.
  - **Texture quality** (new, `VICTORY_TEXTURE_MAX_SIZE`): Auto (the mode's size), Low 512,
    Medium 1024, High 2048, Ultra full size. Each step down needs a quarter of the memory for
    big textures, so fewer show up black or late.
  - **Texture sharpness:** Sharp (DLSS's own bias), Normal (0) or Soft (+0.5).
  - **Resolution, console detail (Series S/X), ray tracing, frame generation and the
    frame-rate cap.**

  Every row except texture quality is the same setting as on the Graphics page, so changing it
  on either page changes it on both. Shadows, reflections, grass and fog can't be set: the
  game's own shaders decide them.

# OdysseyVI 1.1.3B5 (beta)

- **Mouse look that doesn't work after some reboots:** with the mouse taken (clicked in), the
  camera didn't turn, and no controller was listed. Windows gives a program's raw mouse input to
  one window only, the last one to ask for it; if anything else in the process asks after
  OdysseyVI does, OdysseyVI's mouse goes quiet. Now, while the mouse is taken and no mouse report
  has come for 2 seconds, OdysseyVI asks for it again. The log says each time it does, and every
  10 seconds how many mouse reports came, so if the camera still doesn't turn the log shows why.

# OdysseyVI 1.1.3B4 (beta)

- **Copy every shader result back** (Community fixes → Picture, off until turned on): OdysseyVI
  leaves some shader writes on the graphics card instead of copying them back into the game's
  memory: ranges over 256 KB (`VICTORY_GPU_BACK_MAX_KB`) and write-combined writes over 1 MB
  (`VICTORY_WC_NO_BACK`). VIctory-NVIDIA dropped the same kind of shortcut (075750a4) after it
  pulled faces and hair out of shape on every card, for about 1 fps. With this on, neither limit
  is set. For the dark stripes and blocks around Jason's head in dark rooms.

# OdysseyVI 1.1.3B3 (beta)

Keyboard and mouse.

- **"Controller disconnected" while steering, fixed:** the keyboard's smooth steering (A/D eased
  in over 110 ms, `VICTORY_STEER_RAMP_MS`) sent its steps to the game from outside the game's
  input thread. In a run on 1 December the game put its "Controller disconnected" screen up
  within half a second of each turn; with it off, it didn't. It's now off by default, and
  **Community fixes → Smoothness → Smooth keyboard steering** turns it back on.
- **Mouse look that stops after a few seconds:** the mouse gives the camera back whenever
  Windows lists any controller, including one you aren't using, a wireless receiver, a wheel
  or Steam's virtual pad. The log now says when that happens and which controller slots were
  listed ("host pads now"). **Community fixes → Smoothness → Mouse look with a controller
  connected** (`VICTORY_MOUSE_WITH_PADS=1`) keeps the mouse working either way.

# OdysseyVI 1.1.3B2 (beta)

- **No black ground while textures are missing** (`VICTORY_NEUTRAL_SLOTS=1`, Community fixes →
  Picture, off until turned on): a texture slot whose texture was let go, or couldn't be made,
  now shows the gray stand-in instead of a null view. The game reads a null view as zeros:
  black sand and ground, green where a normal map is missing. From VIctory-NVIDIA c9c53541
  (EduardoMFOliveira, GPL-3.0), "black albedo on 8 GB cards". Its three places: a slot let go
  (`unmake`), a dynamic slot the host couldn't make (`make_at`), and a slot made from a
  recorded view that couldn't be made. If ground still goes black with this on, the black isn't
  a missing texture.

# OdysseyVI 1.1.3B1 (beta)

Graphics card memory. In a session on an RTX 3070 Ti (8 GB) the card held 8.2–8.4 GB against
Windows' 6.8 GB budget: about 1,700 textures waited for room (black ground until they loaded), and
1.5 GB of the texture blocks on the card sat free inside blocks that couldn't be given back. Three
new switches, in **Community fixes → Graphics card memory**, each off until you turn it on:

- **Hand back empty texture space** (`VICTORY_TEXTURE_EMPTY_BLOCKS=1`): near the card's budget,
  with 512 MB or more free inside the texture blocks, the two emptiest blocks (half full at most)
  are emptied. New textures go to other blocks first, and the textures in them are made again
  elsewhere the next time they're used (up to 96 MB a second). Once a block is empty, it's let go.
- **Quicker texture clear-outs** (`VICTORY_SWEEP_FAST=1`): near the budget, the search for
  textures to free read every texture each second (about 233,000 of them: 9.7 ms on average, up
  to 31 ms, holding the texture table's lock). Now each look reads a part, for at most 1.5 ms,
  and the next one carries on from there.
- **Lower texture detail only when memory is full** (`VICTORY_TEXTURE_SQUEEZE_OLD=1`, turns on
  `VICTORY_TEXTURE_PRESSURE_SKIP=1` too): over the budget, after the idle textures are freed, the
  largest textures already loaded drop one detail level (at most 48 a second, each at most once
  in 10 s), which frees three quarters of each. They sharpen again once there's room.

None of them changes how shaders are translated, so turning them on or off doesn't rebuild the
shader cache. The log's texture line counts what they did ("copies in use made a level
smaller", "made again elsewhere to empty a block").

# OdysseyVI 1.1.2

Hotfix: moving the cache to another drive.

- **Shaders & Tune → Pipeline & Shader Cache** has its own **Change folder** button. It's the
  same setting as Advanced → Cache & Data Folders, and the card shows the new folder straight
  away. Before, changing it in Advanced didn't update this card until a restart.
- **Engine & Textures → Texture cache → Change:** if the folder you pick already holds your
  shader & pipeline cache (you moved the whole OdysseyCache folder there), that cache moves
  too. Before, only the texture cache moved, and the shaders kept going to the old drive. If
  the old folder was gone, they were rebuilt from scratch there: a black screen while
  pipelines were made.
- The texture cache card and the shader cache card no longer share one status, so each shows
  its own folder.

# OdysseyVI 1.1.1

The 1.1.1 betas (B1–B21) as a finished release, unchanged from 1.1.1B21. Everything since 1.0.4 is
in the beta notes below: the new in-game stats panel, PortWatch Lab, the changelog tab, the update
check every minute, the community fixes (freezes, textures, water, terrain, shaders) and more.

- **Tip, from a recorded session:** keep the game and the cache folder on an SSD. On a hard drive
  each of the game's small texture reads took 110–150 ms under load, and textures waited 5–22 s
  in the streaming queue. Move the game folder, then pick its `game_scarlett_master.exe` again
  and point the cache folders at the new place.
- **"Keep unpacked textures on disk" is best left off on a hard drive:** reading the unpacked copy
  back cost more than unpacking it again.

# OdysseyVI 1.1.1B21 (beta)

- **New in-game stats panel** (F10): a dark glass card with the launcher's sunset accent, smooth
  anti-aliased text and shapes throughout. The frame rate large, a 30-second frame-rate graph with a
  30 fps guide line, the half-minute high / low / average as chips, CPU, GPU, RAM and VRAM as
  rounded gauges coloured by load, the processor's cores as rounded bars, then the worker threads
  and your hardware. F12 screenshots carry the same panel.

# OdysseyVI 1.1.1B20 (beta)

- **Record texture streaming** (Community fixes > Tools): writes every read the game makes from its
  files to `streaming.log` in the launcher's folder. It's the first step of the "unpack the whole
  game" option: from a few minutes of it, the layout of the game's texture packs (`.ttpf`) can be
  worked out, so every texture can be unpacked ahead of time into the B19 cache.

# OdysseyVI 1.1.1B19 (beta)

- **Keep unpacked textures on disk** (Community fixes > Textures, `VICTORY_DECODED_CACHE`): the game's
  textures stream in packed (BCPack, some data zlib) and the processor unpacked each one every time.
  Now the first unpack is saved, ready to use, in a `decoded` folder beside the texture cache (up to
  100 GB) and later streams copy it straight in: no read of the packed bytes, no unpacking. It
  fills as you play. Each entry carries a checksum and is written whole or not at all; anything
  that doesn't check out is unpacked as before.
- The log now has a streaming line every 5 seconds: requests, MB/s, how many unpacking workers were
  busy, and the cache's hits and misses. It shows whether unpacking is what holds textures up.

# OdysseyVI 1.1.1B18 (beta)

- **Fix dark blocks on water** (Community fixes > Picture; `VICTORY_WATER_LOCAL_PLAIN=1`,
  `VICTORY_WATER_ALL_WRITE=1`; from readmet3xt-lab/foxhound 85b56b9, GPL-3.0): on NVIDIA's 32-lane
  waves the water tiles near lamps were lit by a program that never finishes (dark rectangles, 8.5
  ms of the card a frame); they're now lit by the plain water program. And in that program every
  lane saves the tile's light, not one lane that sometimes wasn't running. foxhound's replay: the
  dark block gone, 55.6 to 45.9 ms of the card a frame. Changing the switch translates the shaders
  again once. (The water tile slot fix foxhound also has was already in OdysseyVI.)

# OdysseyVI 1.1.1B17 (beta)

Brought over from readmet3xt-lab/foxhound and trustno1-coder/VIctory-NVIDIA (both GPL-3.0), each
behind its own switch on the Community fixes page, off until you turn it on:

- **Fewer change checks on the card** (Smoothness, `VICTORY_CARD_BATCH=1`): a buffer's changed
  ranges are hashed and compared on the card in one dispatch, not one per range (foxhound 03cd747,
  from VIctory-NVIDIA 330d1c27 by Ethan Anderson).
- **Faster shaders on NVIDIA, and more particles** (Smoothness, `VICTORY_HOST_FLOAT=23`,
  `VICTORY_WIDE_MORE=1`): max/min/median and the zero-safe multiply in the card's own forms on NVIDIA
  (foxhound 03ab739: lighting 4.1 to 0.2 ms in their test), and the four particle emitters from
  models translated instead of dropped (foxhound 4ec928a). Turning it on or off translates the
  shaders again once (a long warm-up).
- **Fix smeared or blocky ground** (Picture, `VICTORY_UNORDERED_NOW_KB=1024`): the terrain's texture
  page table gets its copy on the card when the game sets it up, so the ground isn't drawn from one
  repeated tile (foxhound 39e33eb, from VIctory-NVIDIA cfa18bfb by seabed-dev).

# OdysseyVI 1.1.1B16 (beta)

- **Load textures faster** (Community fixes > Textures): up to 40 ms a frame uploading textures
  (instead of 16-24), textures still loading looked at every quarter second (instead of every
  second), and half-loaded ones checked every frame. B15's log: memory waits down from 425 s to 3 s,
  10-20 fps; what was left was textures taking up to half a minute to sharpen.

# OdysseyVI 1.1.1B15 (beta)

- **The freezes when moving, the real cause.** The B14 log named it: each command list the engine
  makes gets three small buffers of its own on the graphics card, and it makes tens of thousands of
  lists. 118,000 of those buffers were each made resident one at a time: 425 seconds of waiting in
  one session, 3.5 ms each with the PC's memory full. With "Fix freezes when driving" on, they now
  come out of blocks made once.
- Buffer blocks keep at most 2 empty blocks spare, so the pool can't hold on to RAM.

# OdysseyVI 1.1.1B14 (beta)

- **PortWatch page follows PortWatch's new site.** Since 30 November PortWatch ranks builds by
  PortWatch Lab, its community-tested scores, and so does the launcher now: the Lab's bar (the
  ladder up to Playable at 30%, then frame rate, graphical fidelity and memory use), the leader with
  its ray-tracing mode, furthest milestone, top-3 average, testers and builds ranked; the race with
  each build's testers, fps, crashes an hour and GPU brands; "Needs more testers" for builds under 25
  testers in one mode; and a **Test a build** button that opens the Lab.
- The "You" estimate uses the Lab's rules too (your frame rate turned into the Lab's 1440p-to-4K test).

# OdysseyVI 1.1.1B13 (beta)

- **What's new** in the menu (under Game): every version's changes, newest first, with the one you
  have marked. When a newer version is out it says so at the top, with a button to install it.

# OdysseyVI 1.1.1B12 (beta)

- **Updates are found within a minute.** While the launcher is open it looks for a new release once a
  minute (GitHub's releases feed, which has no hourly limit) and shows the update dialog as soon as
  one is out. Each new version is announced once; if the game is running, it waits until it closes.
  "Skip this version" still skips it.

# OdysseyVI 1.1.1B11 (beta)

- **"Fix freezes when driving" now covers every small buffer.** It only took the game's buffer copies
  before (about 1,000 of the 193,000 buffers made in one session). Now every upload buffer and every
  buffer shared with the card up to 4 MB, whoever asks for it (lists' uploads, scratch memory,
  texture staging, read-backs), is cut from 64 MB blocks made and waited for once.
- The B10 log line (which code makes the buffers) stays, to check what's left.

# OdysseyVI 1.1.1B10 (beta)

- The log's memory-wait line now names which parts of OdysseyVI make the buffers that are waited for
  (the B9 log: 193,000 buffers, 57 s of waiting; textures and blocks were only a few hundred), so
  the next freeze fix can pool exactly those.

# OdysseyVI 1.1.1B9 (beta)

- **"Don't overwrite what the card wrote" removed.** In a test it left about 1.6 GB of the game's own
  updates a frame off the card, and the ground drew from stale data (blocky, smeared terrain).
- The other Shared memory switches are marked experimental: on an RTX 3070 Ti they made the graphics
  card slower (its own time a frame went from about 1 ms to 25–29 ms).
- The log now says what the memory waits are for (blocks, buffers or textures), to aim the next
  freeze fix.

# OdysseyVI 1.1.1B8 (beta)

- **Automatic diagnostics reports removed.** The launcher no longer builds or sends session reports
  anywhere: the reporter, its setting, its collector address and its Advanced card are gone, not just
  switched off. The local copies it kept (`%LOCALAPPDATA%\OdysseyVI\build-logs`) are deleted on the
  next start. Your game log (`last-run.log`) stays on your PC as before.

# OdysseyVI 1.1.1B7 (beta)

- **PortWatch: where you stand.** The PortWatch page shows an estimate of OdysseyVI on your PC, scored
  with PortWatch's own rules: a "You" mark on the progress bar, a card with the estimated score and
  rank, and a dashed row in the race at that rank. It uses your recent benchmarks (or your sessions'
  average frame rate) and how many recent sessions crashed; story and rendering are fixed estimates.
  It's labelled as an estimate and never sent anywhere.

# OdysseyVI 1.1.1B6 (beta)

- **Use less RAM** (Community fixes > Freezes & memory): textures from the disk cache held in RAM
  128 MB (not 384), idle copies of game memory 1 GB (not 2).
- **Game buffers straight into video memory** now saves RAM on 8 GB cards too: it was turned down
  whenever video memory was over 80 % used, which in the world it nearly always is. It now follows
  the same line as the card copies it replaces, and each one it makes has no copy in RAM.

# OdysseyVI 1.1.1B5 (beta)

- **Fix freezes when driving** (Community fixes > Freezes & memory, `VICTORY_BUFFER_POOL=1`): while
  you move, the game makes about a thousand small buffers a second, and each one asked Windows for
  memory of its own and waited until the card had it mapped (one log: 67,000 waits in two minutes,
  23 s in all, the longest 551 ms, the processor and card idle meanwhile). Copies up to 1 MB are now
  cut from 64 MB blocks, each made and waited for once.

# OdysseyVI 1.1.1B4 (beta)

**Shared memory.** On the console the processor and graphics card share one memory; on a PC each has
its own, so OdysseyVI keeps the game's buffers twice and checks and copies them every frame. New in
Community fixes > Shared memory (CPU ↔ card), each off until switched on:

- **Game buffers straight into video memory** (`VICTORY_WC_BAR`, from victory-tapin): buffers the game
  only writes from the processor get one copy, in video memory the processor writes through Resizable
  BAR: no PC-side copy, no hash or compare passes, nothing copied back. Small buffers shaders also
  write keep two copies (the flicker fix); at most 512 MB, only while 20% of video memory is free.
  Needs Resizable BAR.
- **Don't overwrite what the card wrote** (`VICTORY_WC_KEEP_WRITTEN`): a refresh skips the ranges
  whose card-written results stay on the card, instead of putting older bytes back over them.
- **Read small buffers where the game keeps them** (`VICTORY_INPLACE_READONLY`): buffers up to 1 MB
  that shaders can never write are read by the card straight from game memory, like the console.
- **Game memory windows in video memory** (`VICTORY_WINDOWS_BAR_MB=1024`) on every quality mode,
  not only Performance.

The log now has a line for each: how many buffers went where and how many MB.

# OdysseyVI 1.1.1B3 (beta)

- **PortWatch page fixed**: every bar showed full and the steps under the main bar were drawn on top
  of each other (the launcher's security policy ignores inline styles; widths and positions are now
  set from script). Every effort is ranked, so the list agrees with who the header says leads.
- Your ports' cover colours showed blank for the same reason; fixed.

# OdysseyVI 1.1.1B2 (beta)

- **Record a performance timeline** (Community fixes > Tools): the next run uses a second engine
  built with diagnostics (`bin\victory-hud.exe`, shipped from now on) and records five frames at 2, 4
  and 6 minutes in: when each piece of work ran on the processor and on the graphics card. The files
  go to `%LOCALAPPDATA%\OdysseyVI\timeline` (a .json for ui.perfetto.dev and a .txt summary).

# OdysseyVI 1.1.1B1 (beta)

- **DLSS on RTX cards.** OdysseyVI now builds NVIDIA's DLSS add-on (`plugins/dlss`, built against
  NVIDIA's public DLSS SDK at a fixed version) and ships it with NVIDIA's signed `nvngx_dlss.dll` and
  licence in `bin\`. Graphics > DLSS turns it on; the game's upscale goes to DLSS instead.
- Community fixes > Textures, each off until switched on:
  - **Load what's on screen first** (`VICTORY_QUEUE_FRESH_FIRST=1`, after victory-tapin).
  - **Shrink textures the game dropped detail on** (`VICTORY_TEXTURE_SHRINK=1`).
  - **Pack texture memory tightly** (`VICTORY_TEXTURE_DEFRAG=1`): fullest block first, best fit.

# OdysseyVI 1.1.0: the low-end PC update

Everything from betas 1.1.0B1 to B10.

**Graphics > Low-end PC**
- Can my PC run it? A verdict from your graphics card, RAM and processor, and a check of your PC's
  settings (GPU scheduling, Resizable BAR, RAM speed, page file) with how to fix each.
- Tune for this PC, Lite mode, the OdysseyVI upscaler (720p without DLSS), sharpening, a frame-rate cap.
- Frame generation (AMD FSR 3), experimental: a generated picture between every two real frames,
  with the game's own upscaler kept.

**Benchmark auto-tune**: aim for 30, 40 or 60 fps and it lowers settings step by step.

**Shader packs** (Shaders & Tune): download, add or make packs of prepared shaders.

**Player profiles**: a name and picture, your stats, several players per PC.

**Community fixes** page, each off until switched on: fewer memory hitches, room for memory dips,
smaller copies when memory is full, texture retry after out-of-memory, render targets kept in
video memory, texture decoder fixes, black world after loading, washed-out surfaces, smoother
audio, a stats file and timed screenshots.

**Fixes**: the crash after the loading screen at 720p, the grainy picture, Backspace on the
autosave screens, the logo and background missing, updates not showing when GitHub's limit was
used up, a warning before Play when apps that use the graphics card are open.

---

# OdysseyVI 1.1.0B10 (beta)

- **Show a smaller copy when memory is full** (Community fixes > Textures,
  `VICTORY_TEXTURE_PRESSURE_SKIP=1`, after victory-tapin): over the texture line, a new texture is
  made one detail level smaller at once instead of being held back while its slot shows the
  texture before it. Stops at 97 % of the budget.
- **Your PC's settings** (Graphics > Low-end PC): checks hardware-accelerated GPU scheduling,
  Resizable BAR (NVIDIA), RAM speed (XMP/EXPO) and the page file, with how to fix each.
- **Before Play**: warns when browsers, Discord, Spotify, Wallpaper Engine or OBS are open, which
  use the graphics card's memory while you play.

# OdysseyVI 1.1.0B9 (beta)

Community fixes page, new **Freezes & memory** group (off until switched on):

- **Fewer memory hitches** (`VICTORY_MAP_GROUP=1`): one wait for new video memory covers every
  texture made before it, instead of one wait each behind a lock (a 25-minute session waited
  104,800 times, 21 s in all, up to 36.6 ms).
- **Leave room for memory dips** (`VICTORY_BUDGET_LOW=1`): video memory is planned for the lowest
  budget Windows gave in the last 30 s, so a dip while another program uses the card no longer
  pushes textures into PC memory.

# OdysseyVI 1.1.0B8 (beta)

New **Community fixes** page (menu > Advanced): fixes from other projects, each off until switched on.

- Retry textures after out-of-memory (`VICTORY_TEXTURE_OOM_RETRY`, upstream #3276 via victory-tapin).
- Keep render targets in video memory (`VICTORY_RESIDENCY_PRIORITY`, victory-tapin).
- Texture decoder fixes (`VICTORY_BCPACK_FIXES`, Marvisak PR #2648 and #2649 via VIcky/victory-tapin).
- Fix black world after loading (`VICTORY_EARLY_EXPOSURE`, victory-tapin r16).
- Correct washed-out or dark surfaces (`VICTORY_SRGB_VIEW_CAST`, fxceless #644).
- Smoother audio when the CPU is busy (`VICTORY_XMA_PRIORITY`, victory-tapin).
- Write a stats file (stats.csv in the launcher's folder) and timed screenshots (every 30 s).

Ported code is credited in place; victory-tapin and its sources are GPL-3.0, as OdysseyVI.

# OdysseyVI 1.1.0B7 (beta)

- **Backspace closes the "autosave is on again" screen** (and Enter accepts it), as it already did
  for the "autosave is off" one. That screen shows over play, where the game reads only the pad;
  the engine now spots it (the frontend's cancel is live while play is) and treats Enter and
  Backspace as A and B there.

# OdysseyVI 1.1.0B6 (beta)

- **Fixed the grainy picture.** The game draws shadows, hair, foliage and wires dithered and relies
  on its own upscaler (FidelityFX) to smooth them over several frames. Our upscaler set to Always,
  720p without DLSS, and frame generation (which used ours) skipped that, so everything looked
  grainy. Now frame generation copies its motion data at the game's own upscale and leaves the
  game's upscaler running; Tune for this PC and auto-tune no longer pick Always or 720p; and an
  update from an earlier beta sets those back once (1080p, our upscaler Where needed).
- Always is labelled "grainy"; 720p and 936p say they're grainy without DLSS.

# OdysseyVI 1.1.0B5 (beta)

- **Updates always show.** When GitHub's hourly API limit is used up (the Market's scans share
  it), the update check reads the releases feed instead, so new versions and betas still appear.

# OdysseyVI 1.1.0B4 (beta)

- **Frame generation (FSR 3)**, experimental: Graphics > Low-end PC > *Frame generation*. AMD
  FidelityFX frame interpolation shows a generated picture between every two rendered frames, on
  any DirectX 12 card (RTX 20/30, GTX 16, AMD). Controls respond at the real frame rate; pictures
  arrive about half a frame later. It uses our upscaler (the depth and motion vectors are taken
  there). Ported from crbns/victory-tapin's `fsr_fg` (GPL-3.0) onto OdysseyVI's present; AMD's
  signed DLL (FidelityFX SDK v2.4.0) ships in `bin\FidelityFX` with AMD's licence.
  `VICTORY_FSR_FG` (1 on Series S, all on Series X), `VICTORY_FSR_FG_DIR`.

# OdysseyVI 1.1.0B3 (beta)

- **Can my PC run it?** The Low-end PC card (Graphics) and the first-run guide give a verdict from
  the graphics card, RAM and processor, with what to set.
- **Benchmark auto-tune** (Benchmark page): pick 30, 40 or 60 fps. It benchmarks; if short, it
  lowers one thing (58 % render scale, then Lite mode), restarts the
  game, and measures again once you're back in the world, until the target is reached.
- **Shader packs** (Shaders & Tune): download the newest published pack, add one from a zip, or
  make one from this PC's prepared shaders to share. Only translated shaders are packed (they
  work on any PC); the card's own pipeline files never are.
- Fixed: the benchmark's progress bar didn't fill.

# OdysseyVI 1.1.0B2 (beta)

- **Player profiles.** On first start, create a profile: a name and a picture (a colour or your
  own image), saved on this PC only: no email, no password. Your avatar sits at the top right;
  click it for your Profile page: hours played, sessions, average fps, best benchmark,
  screenshots and version. Several players can share a PC: each profile keeps its own graphics
  and control settings, play history and benchmarks (game files and caches are shared).
  Your existing play history moves to your first profile.

# OdysseyVI 1.1.0B1 (beta: the low-end PC update, part 1)

Graphics has a new **Low-end PC** card; every item has its own switch.

- **Tune for this PC**: reads the graphics card's memory and the RAM and picks a tier
  (4 GB, 6 GB, 8 GB, 12 GB+ cards).
- **OdysseyVI upscaler** (Off / Where needed / Always): our own upscale answers the contexts the
  game's FidelityFX refuses, so 720p and 936p work without DLSS; *Always* stops the game's
  FidelityFX running at all (faster, slightly softer in motion). `VICTORY_OWN_UPSCALER`.
- **Upscale sharpening** (0-100 %): Catmull-Rom upscaling with contrast-adaptive sharpening,
  clamped to nearby texels so edges do not ring. `VICTORY_UPSCALE_SHARP`.
- **Lite mode**: textures up to 1024, 512 MB card buffers, less kept in RAM, 58 % render scale.
- **Frame-rate cap**: game's own, 30, 40, 60 or unlocked (`VICTORY_FRAME_INTERVAL_MS`).
- **Fixed**: the logo (top left) and the default background were missing from GitHub builds.

# OdysseyVI 1.0.5

- **Betas.** Help > Version & updates has **Get beta versions**. Turning it on opens the beta menu:
  every beta, newest first, with what's in it and **Install**. On the beta channel, new betas are
  offered when the launcher opens; turning it off returns at the next normal release. Betas are
  named after the version they lead to: 1.0.6B1, 1.0.6B2, … then 1.0.6 (1.0.6B1 < 1.0.6B2 < 1.0.6).
  On GitHub they're pre-releases, published by the build like any version (a B in VERSION).
- **Easier to read**: brighter quiet text, solid backings for the graphics modes and ports, warm
  links, a darker fade behind the controls, keyboard focus outlines.
- Build-OdysseyVI.cmd run from inside a zip says to extract it first.
- **PortWatch race** (top bar PortWatch, or Library > PortWatch): the leader's score and who's in
  the lead, the top-3 average, the furthest step anyone has reached, the leader's score over time,
  the ladder (Exe runs … Playable … Complete), every effort ranked with its bar, GPU, fps and GitHub,
  private teams' progress bars, the executable's status and headlines. From PortWatch VI's own
  tracker data, scored with their rules (their scoring.js); checked every 10 minutes.

# OdysseyVI 1.0.4

- **Updates itself.** Each time the launcher opens it asks this repository's GitHub Releases for the
  newest version (one request). A newer one is offered: Update now / Later / Skip this version.
  Update now downloads the release zip, unpacks it, and a small script waits for the launcher to
  close, keeps a copy of the current version (%LOCALAPPDATA%\\OdysseyVI\\previous), copies the new one
  over the install and starts it again. Settings, saves, ports and caches are elsewhere and stay.
- **Going back.** Help > Version & updates: Check for updates, Update to …, Go back to (the version
  kept before the last update), All versions. After an update the launcher says how it went.
- Builds now run on GitHub (Actions) for every push; a version tag publishes the release.

# OdysseyVI 1.0.3

- **Textures while driving now works on a controller too**: without native keyboard controls a
  small watcher reads the game's own vehicle action (4 times a second) and tells texture streaming
  when you're driving.
- **Saving, traced further**: besides XGameSave, every write the game makes on its own drives (its
  storage drive Z:) is logged: each refused one as "title storage: write refused" with Windows'
  reason, and the first 40 that work. Between this and 1.0.2's "game save" lines, the next
  "Couldn't autosave" shows where it goes wrong.

# OdysseyVI 1.0.2

- **Autosave: every save step is logged** (lines "game save": provider, quota, container, submit
  with sizes, and "game save: refused" with the code when something says no). The last log showed
  no save errors at all, so this is to see where "Couldn't autosave" comes from on the next run.
- **Low memory mode** (Engine & Textures, on by default): kept snapshots 128 MB (was 256),
  DirectStorage staging 128 MB (was 256), spare uploads at most 256 MB on High Quality / 4K (was
  512), texture cache in memory 384 MB (was 768). About 1 GB less of the PC's memory.
- **Textures while driving**: with textures waiting (64+ due), driving gets twice the texture
  bytes and time per frame (VICTORY_TEXTURE_DRIVE_BOOST=0: off). Driving is told by native keyboard
  controls (the game's vehicle actions); with a controller only, it stays as before.
- **Frame generation**: the Graphics page's Lossless Scaling row now has Get Lossless Scaling
  (Steam) and how to use it; its status is checked when Graphics opens. (FSR 3 frame generation from
  the tapin fork needs their FidelityFX and present layers, about 2,000 lines on parts this engine
  doesn't have, so it isn't ported blind.)
- **Screenshots page** (Library): the launcher takes screenshots itself (in game: Win+Alt+V >
  Screenshot; it goes back to the game first) into Pictures\OdysseyVI, and lists those with Windows'
  own (Pictures\Screenshots, Videos\Captures), newest first, with thumbnails; Open, Copy (to paste
  into Discord), Delete, Open folder. (F12 in the engine was never implemented.)
- **Activity page** (Library): every session's length, average fps, version/port, mode and whether
  it closed early; totals (all, this week, sessions, average fps, early closes).
- **Discord status**: "Playing OdysseyVI 1.0.2 · Performance · 58 fps" with a timer, through the
  Discord app's local connection; needs a (free) Discord application ID, with steps on the page.

# OdysseyVI 1.0.1

- **Installer**: the release zip has Install.cmd. It installs to %LOCALAPPDATA%\Programs\OdysseyVI
  (no administrator), adds Start menu and desktop shortcuts and an entry in Settings > Apps (Uninstall,
  which asks before removing settings and caches and always keeps saves), then starts it. Running it
  from inside the zip says to extract first. Updating = running a newer Install.cmd.
- **Benchmark** (menu > Game > Benchmark): 60 seconds of play, average fps, worst 5% and lowest, kept
  with version, port, mode and a note; the fastest highlighted. Readings come from the game window's
  frame counter every 0.4 s while it runs.
- **Settings per port**: switching ports in Your ports keeps the current port's settings and brings
  back the next one's (paths, GDKX, texture cache, keys and launcher options stay shared).
- **Controller in the launcher**: D-pad/left stick moves between buttons, A presses, B goes back,
  Start plays, LB/RB scroll. Only while the game isn't running.
- **After an update**: the first launch prepares graphics in the background (prebuild) when the cache
  is cold; Play turns into "Play when ready" and starts the game as soon as it's done.
- Help: two more entries (installing/updating/uninstalling, comparing with Benchmark).

# OdysseyVI 1.0.0

From here on there's one product with version numbers (1.0.0, 1.0.1, …) instead of numbered test
builds. `Build-OdysseyVI.cmd` builds it (for any AVX2 CPU) and makes `OdysseyVI-1.0.0.zip`, ready to
share; `dist\OdysseyVI\OdysseyVI.exe` runs it here. Update checks compare versions (a release tagged
`1.0.1` or `OdysseyVI 1.0.1` is newer than this).

## New in 1.0.0
- **First-run guide**: three steps (choose the game, check this PC, pick how it looks), shown until
  the game is chosen.
- **Checks before Play**: Windows 10 without the Direct3D 12 runtime (with an Install button), running
  from a temporary/zip folder, less than 6 GB of memory free (naming the programs using the most),
  less than 4 GB free on the game's or a cache's drive. Play anyway / Not now / Don't check again.
- **Each port keeps its own shader cache** (`%LOCALAPPDATA%\victory\cache-odyssey` for this one,
  `cache-<name>-<hash>` for others; set with VICTORY_CACHE_DIR), so one never picks up another's.
  (The first run after updating prepares graphics once.)
- **Crash catcher**: if the game closes within 90 s, the launcher reads the log and says why
  (Windows 10 runtime, no AVX2, graphics card lost, memory, temporary folder, a crash), with
  **Make a report**: a zip in Downloads with the log, settings (no tokens) and PC details.
- **Graphics preparing**: the stats window opens by itself while pipelines are being made and closes
  ~6 s after they're done (unless you press F10; VICTORY_OVERLAY_AUTO=0 turns it off).
- **Looks**: covers for each port, one entrance on start, menus that slide in, Last session time
  under Play, the menu grouped into Game / Library / Advanced, version beside the name.

# OdysseyVI

- Help page (top bar Help, or the menu): 17 common problems we have met, each a row that opens to
  why it happens and the steps to fix it, with buttons to the right place (log, Setup, Market,
  Controls, Graphics). Search box and Close all.

# OdysseyVI

- The home screen keeps the whole dashboard on the right again (This PC, PortWatch news,
  Before you drive off, Keys, Setup): two columns on wide windows (1920 px), one scrolling column on
  smaller ones. The drawer holds only the game's files and options.

# OdysseyVI: a game launcher, not a tool

- Home page rebuilt like a game launcher: the key art fills the window with a cinematic fade; the
  title set large in Bahnschrift Condensed (Windows' own face); one warm Play button with the
  graphics mode (a segmented control, ★ marks the best for this PC) beside it; Your ports below;
  PortWatch news on the right. Glows, grain and the animated ribbons are gone.
- Game files & options drawer: game folder, console profile, GDKX, engine, This PC, Setup, tips and keys.
  Setup stays on the front page only when this PC can't play without it (Windows 10 runtime).
- Top bar: quiet text tabs (Market, Controls, Settings).
- Menus and Market in the same style (sun-coloured main buttons, quiet panels, display headings).
- Microsoft GDKX shown as Optional: "Not needed: the game runs without it, using the built-in tiling."

# OdysseyVI

## Your ports (home screen)
A row above Play with every port this launcher can run:
- this build (its own engine),
- every Market fork you've downloaded and built (found in %LOCALAPPDATA%\OdysseyVI\market),
- builds you add by hand with **+ Add** (pick any bin\victory.exe, e.g. an older Odyssey; named after its folder).
Click one to use it (the Play button then starts it); its ▶ selects and plays at once; ✕ removes a
hand-added one from the list (files stay). Saved in market.json (`saved_engines`). Refreshes after
Market downloads/builds.

# OdysseyVI

- Keyboard: screens that read only the pad (the "Couldn't autosave" alert) can now be closed:
  in menus (native controls), Enter is also the pad's A and Backspace its B. Keys card says so.

# OdysseyVI

## Windows 10 fix (from tiadiff/VIctory-NVIDIA-LowStutter)
Windows 10's own Direct3D 12 stops at shader model 6.5; the engine's shaders are 6.6, so every
pipeline was refused and the game closed within seconds (a friend's RTX 3070 log: "Unsupported
bit-flag set (root signature flags c00)"). victory.exe now exports D3D12SDKVersion / D3D12SDKPath
(.\D3D12\), delay-loads d3d12.dll and, first thing in main, asks Windows for the version of the
D3D12Core.dll beside it, or for Windows' own where there is none (as LowStutter learned the hard way).
The build script fetches Microsoft's D3D12Core.dll 1.614.1 from nuget.org (SHA-256 and signature checked).

## Setup card (home screen)
Checks this PC and installs with one click (an administrator PowerShell window you can watch):
- Direct3D 12 runtime: needed on Windows 10 (shown at the top in amber when missing), into the engine's D3D12 folder.
- Git, Rust, Visual Studio C++ Build Tools: only for building Market forks; "Install all three".
Uses winget; says so if winget (App Installer) is missing. "Check again" re-checks.

# OdysseyVI

- Texture cache limit 200 GB by default (slider up to 400 GB). New profile field
  `texture_cache_limit_gb`, so a saved 100 from Odyssey19 doesn't carry over.

# OdysseyVI (test build, VI look)

Carries on from the OdysseyVI release look; tuned for this PC again (Zen 4 code).

## Texture cache on disk (Engine & Textures → Texture cache)
The engine's texture store (`VICTORY_TEXTURE_STORE`), now on by default: every texture read whole
has its full-detail levels kept on disk; when the title later views it from a smaller level
(streamed in again, this run or a later one) the host copy is made whole at once from the cache
instead of waiting seconds for the larger levels.
- Folder: automatic `D:\OdysseyCache\textures` (or `%LOCALAPPDATA%\OdysseyVI\texture-cache` with no D:),
  or any folder you choose.
- Size limit (default 200 GB, up to 400): at each start the least recently used files go until it's
  under 90%; while running, nothing more is written once full. Index rewritten without removed files.
- RAM: holds 768 MB of it in memory (`VICTORY_TEXTURE_STORE_KEPT_MB`; the engine default was 4 GB),
  at most 512 MB queued for writing (more is skipped, never waited for).
- Page shows used / files / free space, Refresh, Clear cache.
- It fills as you play: first visit to an area is as before; later visits are sharp at once.
- Its line is in the memory log lines ("texture store ... folder N MB of G GB").

## Market: PortWatch submissions
The launcher reads PortWatch VI's GitHub issues (all of them the first time, then only those
changed since) and lists every repo linked in them under "Submitted on PortWatch", newest first,
with the issue title, a Submission link and Add to my list. Stays updated on its own with the
Market's checks (1 extra request per check). PortWatch chip filter added.

# OdysseyVI (release, for reference)

A normal program anyone can run: unzip, start OdysseyVI.exe, pick the game's .exe, press Play.

## Making the release zip (once, on a PC with Rust)
Run `Build-OdysseyVI.cmd`. It builds the engine (for any AVX2 CPU, not just a Ryzen 7600X),
the launcher, and makes **OdysseyVI-Release.zip** (OdysseyVI.exe, bin\victory.exe, README.txt).
That zip is what you share: nobody else needs Rust or to build anything.

## What's new over Odyssey18
- New name, synthwave sunset look (pink/orange), new VI logo (window icon too).
- Built-in sunset background; **Change background** (bottom-left) picks your own, **Default background** goes back.
- **PortWatch news** on the home screen: the latest posts from PortWatch VI (from its public
  tracker on GitHub, every 10 minutes), click to read, plus Follow on X.
  (Reading X itself needs a paid X API key, so the feed comes from PortWatch's own data.)
- **Market, expanded**: 11 forks listed (Belobug removed: GitHub took it down), filters
  (NVIDIA, AMD, Has a release, Downloaded, This week), sort (updated, stars, A–Z), "Fork of" shown.
  Repo details come from GitHub's search API (its own allowance), so without a token it checks every
  31 minutes; with a free token every minute, and it also finds forks of every fork in your list.
  If GitHub's limit runs out mid-check, the last good list stays.
- Update check: release tags like `OdysseyVI-2` are offered as updates.

# OdysseyVI (emerald)

## New: Market
A **Market** button (top bar) lists other people's VIctory ports from GitHub:
your list (tapin, LowStutter, Marvisak's VIctory, the AMD forks and more) plus
**Discovered**: recently pushed forks of VIctory and Vertex.

Each fork shows its stars, last update, newest commits and release. Buttons:
- **Download**: their latest release (zip or exe) if they publish one, otherwise their source,
  into `%LOCALAPPDATA%\OdysseyVI\market\<owner>__<repo>`.
- **Build**: for source downloads, opens a window running `cargo build --release -p victory`
  (needs Rust and the VS Build Tools). Press **Check GitHub** when it says Finished.
- **Use this engine**: the launcher starts the game with that fork's `victory.exe`.
- **Back to Odyssey engine**: one click back.
- Re-download, Folder, GitHub, Delete, Hide. **Add a fork** takes any GitHub link.

Nothing is merged into Odyssey and nothing runs until you choose it. Forks are unchecked
code with full access to your PC: use ones you trust.

**Odyssey updates**: put the repo where you publish Odyssey releases in the Market page;
when a release numbered higher than 18 appears, the Market button glows and offers the download.

The Market re-checks GitHub by itself while the launcher is open: every 35 minutes without a token
(GitHub allows 60 requests an hour; one check is about 33), or every minute with a free GitHub token
(5000 an hour; paste it in the Market page, it needs no permissions). The token is kept in
`%LOCALAPPDATA%\\OdysseyVI\\market.json` and is passed to curl on stdin, not the command line.
Uses Windows' built-in `curl.exe` and `tar.exe`: no new crates.

## Also
- Odyssey17's fix stays: E5 render targets back to RGBA16F (black patches).
- Background picture: `background.jpg/.png/.webp` in `%LOCALAPPDATA%\OdysseyVI`.

# OdysseyVI

Indigo launcher. Each new build goes up one number and gets a new colour.

## What OdysseyVI changes

| Change | Why |
|---|---|
| Upload buffers reused (`host.rs`, `HostList::upload`) | Every texture copy the engine recorded made a brand-new upload buffer, made it resident and (with card steps on) waited for it to be mapped, then threw it away; the code itself said "one buffer per copy; pool them once uploads are frequent". Now buffers up to 16 MB come from a pool by power-of-two size and go back when the list is reset (its work done on the card); up to 96 MB of each kind kept, none when Windows' commit is critical. `VICTORY_UPLOAD_POOL=0` undoes it. |
| Launcher home page redesigned | Two columns: the controls, plus a dashboard with this PC's hardware (RAM shown in amber below 32 GB), what to do before driving off, and the keys. The mode that fits your graphics card is marked "Best for your PC" (it said Balanced was recommended). Mode cards say "Game upscaler" when the DLSS plugin is not there. The stats key shown is F10. Warning badges are amber again. |

## Odyssey14 changes (from the Odyssey12 run log, 29 Nov 2026 03:27-03:47)

The log of your last session showed where the remaining freezes come from: new GPU and upload memory made resident
was waited for 451,000 times, 266 seconds in total over about 20 minutes, the longest wait 0.75 s. Much of that
memory is pool blocks of 64 MB that were freed and made again, because under the PC's memory pressure (which a 24 GB PC
is in all the time) the pools kept only 1-2 empty blocks.

| Change | Why |
|---|---|
| Empty texture blocks are kept under RAM pressure while the card has room (`pool.rs`) | They are VRAM, not RAM: dropping them freed no RAM, and making them again cost a resident wait each time. Up to the Performance mode's 6 spare blocks while VRAM is under 85 %. Undo: `VICTORY_POOL_KEEP_PRESSED=0`. |
| 3 empty staging blocks kept under RAM pressure (was 1) | Fewer 64 MB upload blocks made and freed while textures stream in, for up to 128 MB more RAM. `VICTORY_STAGING_PRESSED_SPARES=1` undoes it. |
| `VICTORY_TEXTURE_LOOK_MS=1000` | A texture whose memory had not arrived was looked at again only every ~4 s: the log had a mean of 5.2 s from the last such look to its upload. Now at least once a second, so textures appear sooner while driving. |
| Profile version 9 -> 10 | Saved settings pick these up. |

Everything from Odyssey13 is kept (R11G11B10 lighting targets, Resizable BAR windows, the optional trainer build).

## Odyssey13 changes

| Change | Why |
|---|---|
| `VICTORY_E5_TARGETS=r11g11b10` (ported from VIctoryUnified, `resource.rs`) | The game renders some lighting targets in a format PCs cannot render to. The stand-in was 64-bit RGBA16F; now it is 32-bit R11G11B10, half the memory and bandwidth. VIctoryUnified measured 60.2 -> 51.2 ms a frame on an RTX 4060 8 GB with no banding. Undo: `VICTORY_E5_TARGETS=0`. |
| `VICTORY_WINDOWS_BAR_MB=1024` | Up to 1 GB of the game memory that shaders read is kept in VRAM that the CPU writes directly, instead of copied up each frame. Needs **Resizable BAR** (see below); without it nothing changes. VIctoryUnified measured 59.8 -> 48.8 ms on a 4060. Undo: `VICTORY_WINDOWS_BAR_MB=0`. |
| Trainer (new, opt-in build: `Build-OdysseyVI.cmd trainer`) | See "Trainer" below. |
| Profile version 8 -> 9 | Saved launcher settings pick these up. |

### Resizable BAR

Check: NVIDIA Control Panel -> System Information -> "Resizable BAR: Yes". If it says No: enter the BIOS and turn on
"Above 4G Decoding" and "Re-Size BAR Support" (on AM5 boards often under Advanced -> PCI Subsystem), and make sure Windows
boots in UEFI mode (CSM off). Your RTX 3070 Ti supports it.

### Trainer (experimental)

Build it with `Build-OdysseyVI.cmd trainer` (the normal build has no trainer). Hold **Ctrl** with the game in front:

| Keys | Does |
|---|---|
| Ctrl+F5 | health and armour (the game's own cheat) |
| Ctrl+F6 / Ctrl+Shift+F6 | clear the wanted level / never wanted on-off |
| Ctrl+F7 | raise the wanted level by one |
| Ctrl+F8 | spawn a vehicle in front of you (the game's nine vehicle cheats in turn) |
| Ctrl+F9 / Ctrl+Shift+F9 | next weather / let the weather run again |
| Ctrl+F12 / Ctrl+Shift+F12 | one hour later / stop or start the clock |

How: ported from Leonida Continued's game actions (ProjectLeonida/mandy, GPL-3.0). The game's own cheat functions are
found by their code and run on the game's own thread, where its typed cheats run. Neither Leonida nor this port has been
tried in the running game yet, and it was not compiled here: if the trainer build fails, use the normal build. What it
did is logged to `%TEMP%\odyssey-trainer\log.txt`. Back up your saves first: the game may mark a save as cheated.

**Money:** no money function has been found in the game's code yet. For testing, Cheat Engine works because the game's
code runs inside `victory.exe`: attach to `victory.exe`, search your cash as a 4-byte value, spend or earn some, search
the new value, and edit the address that is left. Single player only.

## Odyssey12 changes (from the Odyssey11 run log, 29 Nov 2026 03:00-03:15)

After the shader queue was empty the picture was right, but textures could not keep up while driving. The log shows
why: our side uploads each texture within about 70 ms of it being there, but half-streamed textures took 28 s on
average to be shown whole, and textures waiting for the game to stream them in 27 s. The game's streaming is the slow
part. On the console its files are unpacked by hardware; here our DirectStorage workers read and unpack them (zlib,
BCPack) on the CPU, and with every core busy they only got an ordinary share of it.

| Change | Why |
|---|---|
| `VICTORY_DSTORAGE_PRIORITY=above` (new engine switch, `dstorage.rs`) | Half of the 12 streaming workers run above normal priority, so the game's files are read and unpacked ahead of other work. The other half stay normal so a streaming burst cannot take every core from the frame. Expect a small fps cost while streaming hard. `VICTORY_DSTORAGE_PRIORITY=0` undoes it. |
| Partly streamed textures read again every 3 frames (was 6) | Newly streamed sharper levels appear sooner. Costs some CPU for the extra reads. |
| Profile version 7 → 8 | Your saved launcher settings pick these up on first start. |

## Odyssey11 changes

| Change | Why |
|---|---|
| Default build is the fast engine again (no diagnostics) | Odyssey8's fast build ran smoother; Odyssey9/10 went back to the diagnostics build only to get the F2 panel. |
| Stats without diagnostics: the engine's own stats window (`VICTORY_DEV_OVERLAY=1`, F10 hides it) | Shows FPS, frame time, the last 30 s low/high/mean, CPU per core, GPU, VRAM and RAM, sampled twice a second on its own thread. It was in the engine but switched off. The launcher turns it on with the Performance HUD setting. |
| `Build-OdysseyVI.cmd hud` still builds the detailed F2 panel | In that build the stats window stays off so the two do not overlap (`overlay.rs`). |
| Landing threads 3 → 4 on a 12-thread CPU | Landing what shaders wrote took 10-14 ms a frame in your Odyssey9 log; more landing threads measured 17.1 → 22.0 fps upstream (AnyXboxX #469, bigger CPU). `VICTORY_LAND_THREADS=3` undoes it. |
| Profile version 6 → 7 | Your saved launcher settings pick these up on first start. |

Everything from Odyssey10 is kept: texture cap 2048 (shorter VRAM residency waits), 24 ms texture staging, backlog
catch-up, faster in-game texture upgrades, shader compile threads at below-normal priority.

## Odyssey10 changes (from the Odyssey9 run log, 29 Nov 2026 02:26-02:37)

Odyssey9 worked: the shader queue emptied in the menu. Two problems remained.

**Freezes.** Each time the game creates new GPU memory, the engine waits for Windows to make it resident (a safety step
against crashes). Over the session that wait came to 90 s in total, and the longest single wait was 0.75 s. It gets slow when
the card is near its memory budget, and Odyssey8 raised the texture cap, which pushed VRAM from 5.0 to 5.9 of 6.8 GB.

**Slow textures.** About 5,600 textures were waiting to be uploaded, and each frame uploaded only 16 ms worth (~38 MB).

| Change | Why |
|---|---|
| `VICTORY_TEXTURE_MAX_SIZE` back to 2048 | Lower VRAM use, so the residency waits behind the freezes stay short. Smaller textures also upload faster. |
| Texture staging 16 → 24 ms a frame (Performance) | More textures uploaded per frame. |
| `VICTORY_TEXTURE_CATCHUP=1` (Performance) | While 1,000+ textures are waiting, triple time and bytes until the backlog drains. Frames get slower while it does. |
| Game setting `maxTexUpgradesPerFrame` 12 → 32 | The game swaps in sharper texture levels faster. |
| Profile version 5 → 6 | Your saved launcher settings pick these up on first start. |

**NVIDIA tip:** NVIDIA Control Panel → Manage 3D settings → Shader Cache Size → set it to 10 GB or Unlimited. About 1,600 shaders are
compiled every launch; a full driver cache makes that slower.

What software cannot fix: textures whose memory the game itself has not streamed in yet waited 23 s on average. That is the game
streaming slowly while RAM is full. 32 GB RAM is the fix for that part.

## Odyssey9 fixes (from the Odyssey8 run log, 29 Nov 2026 02:03-02:08)

The broken picture in Odyssey8 was missing draws, not bad textures: once you started driving, 600-2,000 draws a frame
were dropped because their pipelines were still being compiled ("dropped ... without a host pipeline (1810 being made)").
About 1,600 pipelines have to be compiled every launch: those with static samplers are never kept in the pipeline
library, on purpose (NVIDIA puts sampler positions into the compiled pipeline). The compile threads ran at the
lowest priority, and with the CPU at 100 % they barely got any time, so the queue took minutes to drain.

| Change | Why |
|---|---|
| `VICTORY_PIPELINE_LOWEST=0` in Performance mode | Compile threads run below normal instead of lowest, so the queue drains in a fraction of the time. Costs some CPU while the queue is full. |
| Library saves every 60 s on 24 GB (Odyssey6-8: up to 600 s) | A session closed before the first save lost the pipelines it compiled. Saves still do not hold frames up. |

Tip: give it a minute in a quiet spot after loading so the queue empties before driving fast.

Earlier changes, renamed from Odyssey6/7/8. Everything below "Odyssey6/7 history" is still in this build.

## Odyssey8 changes (found from your own run log, 29 Nov 2026)

Your log showed the game running the **diagnostics** engine: `target\odyssey` has no `victory.exe` (its final
link step never finished), so the `diag` build was used. That build adds counters and the F2 panel to every frame.

| Problem | Change |
|---|---|
| Optimised build never finished linking on 24 GB | `Cargo.toml` `[profile.odyssey]`: thin LTO instead of fat LTO + 1 codegen unit. Far less RAM and time to link. |
| A failed optimised build left you on the slow diagnostics one | `Build-OdysseyVI.cmd`: if the optimised build fails, it builds the plain release engine (still without diagnostics) and saves the error to `build-error.log`. `dist\OdysseyVI\bin\build.txt` says which engine you got. |
| Road and ground textures blurry at a distance | Game setting `anisotropicFiltering` 8 → 16 in Performance mode (cheap on an RTX 3070 Ti). |
| Close textures capped at 2048 | `VICTORY_TEXTURE_MAX_SIZE` 2048 → 4096 (your log: VRAM 5.0 of 6.6 GB used, so there is room). |
| Old values stuck in your saved launcher profile | Profile version 4 → 5: your saved settings are rebuilt from the new Performance mode on first start (game path, mouse and volume kept). |

**F2 stats panel:** on by default. `Build-OdysseyVI.cmd` builds the optimised engine with the panel (FPS, GPU, VRAM, CPU, RAM;
F2 hides it). The panel's bookkeeping costs some CPU; `Build-OdysseyVI.cmd fast` leaves it out for the most fps.

What the log says limits fps (per frame, submitting thread, about 50 ms): ~17 ms bringing copies of game memory up to
date (88 % of them turn out unchanged), ~10 ms copies in the card's memory, the rest waiting on the GPU. Textures:
partly streamed textures took 17 s on average to be shown whole, because the game itself streams slowly while RAM is
full ("host memory pressure" from minute 3). More RAM is still the biggest single fix.

## Odyssey6/7 history

Vertex, tuned for one PC: **RTX 3070 Ti (8 GB) · Ryzen 5 7600X (6C/12T) · 24 GB DDR5**,
with the launcher re-themed green and renamed OdysseyVI.

> **Read this first.** This is source code, not a pre-built program, and none of it has been
> compiled or run: the edits were made on a Linux machine with no Windows toolchain, no GPU and
> no game files. Every performance change below is reasoned from the code and the project's own
> notes, **not benchmarked**. Treat them as a starting point and A/B them (section 4).

## 1. Build (Windows 10/11)

Needs: Rust via rustup (the repo pins its own toolchain), Visual Studio Build Tools with the
"Desktop development with C++" workload and Windows SDK, WebView2 (already on Windows 11), Git not required.

    Build-OdysseyVI.cmd

Result: `dist\OdysseyVI\OdysseyVI.exe` (the green launcher) and `dist\OdysseyVI\bin\victory.exe` (the engine).
The engine uses fat LTO, so the first build is slow and memory-hungry; close other programs.
By default the engine is built **without diagnostics** (least CPU work). `Build-OdysseyVI.cmd hud` adds the
F2/F3 performance panel (costs some CPU), `Build-OdysseyVI.cmd safe` uses the project's ordinary `diag` profile
with diagnostics (use it if the optimised build misbehaves).

## 2. What changed

| Where | Change | Why |
|---|---|---|
| `Cargo.toml` | New `[profile.odyssey]`: `lto = "fat"`, `codegen-units = 1` (release/diag untouched) | Cross-crate inlining on the CPU-bound submission thread. No `panic = "abort"`: `victory-gpu/src/land.rs` uses `catch_unwind`. |
| `.cargo/config.toml` | `-C target-cpu=znver4` for `x86_64-pc-windows-msvc` | Code generated for Zen 4. **The binaries then only run on Zen 4 / Ice Lake or newer.** Use `x86-64-v3` or delete the block to build for other PCs. |
| `settings.rs` Performance preset | LOD bias `-0.79` → `-0.58`; texture room 94→90 %, spares 8→6, mip check 4→6 frames, stage 18→16 ms; card buffers 1536→1024 MB, windows 1024→768 MB; title detail distance 0.75→0.65, grass 0.5→0.25 | `-0.58` = log2(2/3), correct for the 2/3 render scale. Room/spares are the project's 8 GB entry. 1024/768 buffers are the README's Performance row and are reserved out of texture room, so smaller is safer on 8 GB (least certain change). Shorter detail distance means fewer draws for the CPU and GPU. |
| `settings.rs` `first_run()` | A first launch starts in Performance (Series S profile, 1080p, DLSS Quality) with the HUD off | The default was the 12 GB Balanced mode. |
| `tune.rs` | Auto Tune no longer overrides an 8 GB card to 85 % / 4 spares | Keeps it consistent with the preset. |
| `profiles/best.json` | New entry `rtx3070ti-8gb-7600x` (matches your GPU/CPU/RAM exactly) | Marked "not benchmarked yet" in the UI. |
| Launcher UI | Green theme, name OdysseyVI (window title, brand, texts), new logo/icon | Colours were remapped by hue across `style.css` and the animated background. |
| Tests | Preset assertions updated; new tests for the first-run profile and the best.json match | Not run (see top). |

Unchanged on purpose: **DLSS preset K** (NVIDIA says presets M/L cost more on RTX 20/30 cards),
DLSS Frame Generation (off: it needs an RTX 40 series), thread-pool sizes for 12 threads
(6/4/3/4 from the launcher's `< 16 threads` tier; no evidence to change them).

## v2: what changed after the first test (21 fps, GPU 88 %, CPU 100 %, VRAM 5.6/6.6 GB, RAM 21.6/23.1 GB)

| Problem seen | Change | Why |
|---|---|---|
| Textures slow to arrive, blurry road | Mip check 12→6 frames, staging 12→16 ms | v1's 12/12 slowed texture loading; v2 is back near the original 4/18 without the full CPU cost |
| VRAM nearly full (the card reports a 6.6 GB budget) | `VICTORY_TEXTURE_MAX_SIZE=2048` (Performance only) | Levels above 2048 texels are not kept on the card: far less VRAM and less to upload. Only the very largest textures lose their top detail. |
| RAM at the limit | `VICTORY_WINDOW_BUDGET_MB=2048` (Performance only) | Turns on the engine's own RAM-pressure sweep, which caps idle copies of title memory (1 GB while RAM is tight). Costs some re-copying (CPU). |
| Multi-second freezes | `VICTORY_MEMORY_MAP=0`; engine now built without diagnostics by default | Diagnostics builds walk the whole address space every ~5 minutes (about 0.9 s in a street, with the game's page faults waiting) |
| CPU and GPU both near the limit | Detail distance 0.65, grass 0.25 (the game's own settings, written at launch) | Fewer draws per frame |

**Apply them:** the launcher now detects the older saved profile (profile version 3→4) and rebuilds it from the tuned Performance mode on first start (your game path, mouse and volume are kept). If anything still looks old, click **Performance** in Graphics Mode, or delete `%LOCALAPPDATA%\\OdysseyVI\\launcher.json`. Relaunch the game so its settings file is rewritten.
**Performance** again (this re-applies the values; it keeps your folders and saves), or delete
`%LOCALAPPDATA%\OdysseyVI\launcher.json` for a clean start. Then relaunch the game so the settings file is rewritten.

### What software cannot fix
- **RAM.** The project's own measurement of the lightest profile (Series S) shows a working set up to ~27 GB. With 24 GB
  installed Windows must page, and a page-in is a multi-second freeze. A 32 GB kit (2×16 GB) is the real fix. Until then:
  system-managed page file on your fastest NVMe, close everything else, and watch **Resource Monitor → Memory → Hard Faults/sec**:
  if it spikes at each freeze, it is paging.
- **VRAM.** Windows gives the game ~6.6 GB of your 8 GB. Browsers (hardware acceleration), Discord and overlays take the rest.
- **CPU at 100 %.** All 12 threads are busy, so the engine's helper threads compete with the game. Not changed (no evidence either way).
  To test, add these in the launcher's extra switches and compare frame time: `VICTORY_THIN_THREADS=4`, `VICTORY_UNDER_THREADS=3`,
  `VICTORY_LAND_THREADS=2`, `VICTORY_PIPELINE_WORKERS=2`. If it gets worse, remove them.

## 3. Things you need to know for this PC

- **24 GB RAM is below the project's 32 GB recommendation** (the title holds 20–26 GB in the world).
  The launcher will show a low-RAM warning. Use a system-managed Windows page file on an NVMe drive,
  close browsers/launchers while playing, and check that EXPO/XMP is on. The Series S profile
  (what Performance uses) is the lighter one.
- **DLSS is not included.** The README and `docs/dlss.md` say to build `plugins\dlss`, but that folder is not in
  the repository, and I did not write one. Without `victory_dlss.dll` beside the engine (or in `bin\`), the launcher
  automatically uses the title's own upscaler at 2/3 scale (1280×720 → 1080p). With a DLSS plugin on a 3070 Ti, preset K is used.
- **Existing settings win.** If you already ran Vertex, `%LOCALAPPDATA%\OdysseyVI\launcher.json` is reused and the new
  first-run defaults won't apply. Either delete that file, or open Settings → Shaders & Tune → *Detect Hardware & Auto Tune*,
  or accept the "Apply Optimal" offer for the 3070 Ti profile.
- Run **Pre-Translate All Shaders** and **Warm Used Pipelines** once. The project's own notes blame most multi-second hitches on pipeline compilation.
- Enabling **Resizable BAR** (BIOS + a GPU VBIOS that supports it) may help CPU→GPU copies; I have not checked its effect on this engine.
- `cargo xtask policy` / `cargo test --workspace` will complain about the logo PNG when run in this unzipped folder (it is
  git-ignored in a normal checkout, `ui/assets/`). It does not affect the build.

## 4. How to check it helped

Same scene, same route, a second run (the driver caches pipelines per exe path). Compare against `Build-OdysseyVI.cmd safe`
and, separately, `plain`. Things worth trying one at a time in the launcher's extra switches if frame times are poor:
`VICTORY_CARD_BUFFERS_MB=1536` + `VICTORY_CARD_WINDOWS_MB=1024` (the old values), `VICTORY_TEXTURE_PARTIAL_FRAMES=4`.
Not-yet-decided switches from the project's notes (off by default): `VICTORY_THIN_SPLIT`, `VICTORY_PAR_REFRESH`,
`VICTORY_SETTLE_ROOM`, `VICTORY_COPIED_AT_ONCE`.

Licence: GPL-3.0-or-later, as the rest of the repository. `odyssey15.patch` is the full diff against the original tree.

## v3 engine recode (untested: the engine could not be compiled here)

Found by reading the engine's frame path and the project's own measurement notes. Every change has a switch to undo it.

| Problem | What was wrong in the code | Change | Undo |
|---|---|---|---|
| Freezes of seconds | `pipeline/library.rs`: every 20 s while new shaders are being compiled, the engine rewrote the whole pipeline library to disk (over 1 GB once warm; its own comment says a save takes seconds). During the save, every newly compiled shader was held back until it finished, so the frame waited. Writing a gigabyte also pushes the game's own memory out on a 24 GB PC. | (1) A shader compiled during a save is used at once and stored in the library after the save. (2) On PCs with 32 GB or less, the mid-game save runs every 180 s instead of 20 s, and every 600 s at most while Windows is short of memory. The save when you quit is unchanged. | `VICTORY_LIBRARY_SAVE_S=20` |
| Freezes of seconds | Engine default: a full-screen pass (lighting, post-processing) whose shader is still compiling could hold a frame for up to **10 s**. | Launcher Performance mode sets `VICTORY_SCREEN_WAIT_MS=500`. Worst case is now a short hitch, or a frame or two with that pass missing while it compiles. | `VICTORY_SCREEN_WAIT_MS=10000` |
| RAM full | `list.rs`: up to 512 finished command lists are kept for reuse, each with command allocators that keep the memory of their largest recording (the project's memory map counted 9 GB of allocators). Nothing shrank this pool when RAM ran out. | While Windows is short of memory (under ~3 GB free, which is your case), the pool is capped at 192 and the oldest extra lists are released once a second. | `VICTORY_LIST_IDLE_PRESSED=512` |
| CPU per draw | `draw.rs` `memory_ready`: three small lists allocated for each draw that reads game memory by address. | Reused per thread instead. Small saving. | revert the file from `odyssey15.patch` |

What to expect: fewer and shorter multi-second freezes, and somewhat lower RAM after a few minutes of play. Average fps is limited
by the engine's submission thread (the project's own figure: 21 fps on an RTX 4090 / 9950X3D with this profile), so a big fps rise is not expected.

If the engine fails to build, the error will name one of these files: `crates/victory-gpu/src/pipeline/library.rs`,
`crates/victory-gpu/src/list.rs`, `crates/victory-gpu/src/host.rs` (one line), `crates/victory-gpu/src/draw.rs`.

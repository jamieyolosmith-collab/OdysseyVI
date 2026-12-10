# OdysseyVI multiplayer (1.1.3B46; walking and driving 1.1.3B47; shared time 1.1.3B49; chat, radar, shooting and shared spawns 1.1.3B51; server list 1.1.3B52)

Friends play in the same world: each runs the game with the trainer, everyone joins the same **server**
(picked from the launcher's server list; up to 32 on one), and each sees the others as people where they
really are.

It only links OdysseyVI players to a server you run. The game's own online services are never used.

## Co-op story actors (B69)

Enable **Multiplayer → Share host story NPCs and vehicles** on the host and on each player who wants to see them. The first connected player supplies nearby script-owned pedestrians and vehicles even with zero wanted stars. The host supplies their health and death state. Killing a guest's visual copy cannot complete or fail a host mission. These are replicas: each game still runs its own mission objectives and AI.

The shared-world draw budget favours host story actors, then recognised law-enforcement personnel and vehicles with a law-enforcement driver, then nearby ambient traffic. Shared pedestrians use the same packed walk command as remote players.

## Direct IPv6 connections (B69)

In Multiplayer, add a server as `[IPv6-address]:port` or enter a bare IPv6 address for the default UDP port 7788. For a local test run `odysseyvi-server --bind ::1 --private --no-admin`, then add `[::1]:7788`. To host on an IPv6 interface use `--bind` with its address. Manually added IPv6 servers support discovery, ping and direct joins. The public directory and LAN broadcast still use IPv4. Internet play requires a reachable host and a firewall that permits the gameplay port.

## Street races and finding friends (B69)

Share your finish line with **Multiplayer → Share my map waypoint** and enter `/race create` in chat. Other drivers enter `/race join`. Gather within 40 m of the organiser, at least 100 m from the finish. The organiser enters `/race start`. The first entered driver within 15 horizontal metres of the waypoint wins. Type `/race finish` to refresh the finish marker. Use `/race leave` to withdraw or `/race cancel` as organiser. A lobby or running race expires after ten minutes. Leaving as organiser ends the race.

With **Names over players** enabled, nearby off-screen players show a camera-relative name and distance at the screen edge. Top is ahead, bottom is behind. The same 400 m range and visibility rules apply as for overhead names.

## How it fits together

```text
 player A (trainer)  --UDP-->  odysseyvi-server  <--UDP--  player B (trainer)
   sends A's character            passes A's to B           sends B's character
   20 times a second              and B's to A              draws A as a person
```

- **Server:** `server/` (`odysseyvi-server`). A small UDP relay, standard library only. Since 1.1.3B52 a
  server is one game of up to 32 players (no rooms). It passes each player's character on at once to
  everyone else and sends the player list every second. It drops a player it hasn't heard from for 10
  seconds.
- **Server list (1.1.3B52):** every server tells the list host (`141.98.157.46:7788`, the OdysseyVI
  project's own server) its name, port and players every 20 seconds (`Announce`). The list host is an
  ordinary OdysseyVI server: every server keeps a list of those that announce to it, and only the one at
  that address gets any. It forgets a server it hasn't heard from for 70 seconds, keeps at most 500,
  and gives the list to anyone who asks (`ListQuery` → `List`, 16 to a datagram, itself first as
  0.0.0.0). The launcher (`mp_find.rs`, shared with the server's tests) asks the list host, broadcasts
  on the home network, and asks any addresses the player added. It then asks each server found about
  itself (`InfoQuery` → `Info`: name and players), which also gives the delay. `--private` keeps a
  server off the list. The name comes from `--name` or the first line of `server-name.txt` beside it.
- **Messages:** `crates/victory-loader/src/mp_proto.rs`. The server includes this same file, so both
  sides always agree. Each datagram is `"OVMP"`, the protocol version (4 since 1.1.3B51), the kind, then the body. A
  server and a trainer of different versions ignore each other.
- **Trainer:** `crates/victory-loader/src/trainer_net.rs`. When the launcher sets a server, a thread
  joins the server and sends your character 20 times a second: position, heading, velocity, model,
  vehicle and seat, in a vehicle the vehicle's place and tilt, and (1.1.3B49) the time of day and the
  weather. Each other player's person is made
  once, with the same "make a person" job the People page uses. Those people are kept unhurt and ignore
  the world.
  - **On foot (1.1.3B47, reworked in 1.1.3B49):** their person walks, runs or sprints with the game's
    own "go straight to" task. It's aimed well ahead along their way and sent again only when they turn
    (the aim moves more than 3 m), change pace, or every 3 seconds. B47 re-sent it five times a second,
    and each new task starts from standing, so people never moved. A pull each frame (about a fifth of
    a second to close a gap, along the ground, keeping the task running) holds them on the spot. When
    they stop, it stops and turns their way. More than 12 m off, it's put there at once.
  - **Driving (1.1.3B47):** a vehicle of their model is made (the same "make a vehicle" task ViceHook
    found), with their person at the wheel. Each frame it gets their velocity, plus a pull towards where
    it should be, and their tilt, so it drives, leans and turns its wheels. More than 15 m off, it's put
    there at once. From 1.1.3B49 the pull keeps the vehicle's own movement going, the person and vehicle
    are shown again if the game hides them, and a vehicle that can't be made is retried every 5 seconds.
  - **Passengers:** a player in a passenger seat sits in their driver's vehicle, or in yours when they
    ride with you.
- **Launcher (1.1.3B52):** the Multiplayer page lists every server found, each with its players and
  delay. Join puts its address in `VICTORY_MP_SERVER` for the engine and (1.1.3B54) starts the game,
  or offers to restart it when it's already running. Your name is your launcher
  profile's (`VICTORY_MP_NAME`), kept in step whenever the profile is renamed or switched. A private
  server is added by its address. Rooms are gone (`VICTORY_MP_ROOM` is removed).
- **In game:** Num * → Multiplayer shows the connection state, the delay, the server, updates sent a
  second and received from each player. Pick a player to go to them.
- **Shared time and weather (1.1.3B49):** the server's host is the player with the lowest id (the first to
  join who is still there). Once a second, each other player's clock is set to the host's if it's more
  than 60 seconds off (either way round midnight), and the host's weather is applied each time it
  changes. "Share time and weather" on the Multiplayer page turns this off for you.
- **Names (1.1.3B50):** each frame, every other player's head (1.1 m over their person, 1.4 m in a
  vehicle) is put on the screen with the game's own "screen place of a world place" command. The names
  go to the overlay (`victory_core::menu::set_tags`), which draws each in its own small see-through
  window, moved about 30 times a second. Names vanish 0.3 s after the game stops updating them. "Names
  over players" on the Multiplayer page turns them off.
- **Drawn a moment behind (1.1.3B51):** each player's last second of states is kept with the time each
  arrived. They're drawn 120 ms behind now, between the two states either side of that moment
  (position, velocity, heading and tilt blended, angles the short way round). Past the last state, they
  carry on by its velocity for at most half a second. A jump of more than 30 m isn't slid across.
- **Room events (1.1.3B51):** chat lines, spawns and "spawns cleared" go to the server as `Event`
  messages, each sent three times (at once, then after 0.15 s and 0.4 s). The server passes them on to
  the rest of the room as `Relay`, with the sender's number filled in, and writes chat into its window.
  Each player numbers their events, so copies are used once.
- **Radar (1.1.3B51):** each frame the trainer works out where every player is from you (right, and
  ahead along your heading). The overlay draws it 10 times a second at the bottom right, out to 300 m.
  The game's map markers (`BLIP_ADD_FOR_ENTITY` and the rest) take marker style hashes that aren't known
  for this game yet, so OdysseyVI draws its own.
- **Chat (1.1.3B51):** the overlay holds the chat (`victory_core::chat`). T opens the typing line while
  the game is in front and you're in a room. A low-level keyboard hook on the overlay's thread then takes
  every key for the chat, so the game never sees it. Keys are only taken while the game is in front, and
  the line closes if anything else comes to the front. Enter hands the line to the trainer, which sends
  it.
- **Shooting (1.1.3B51):** states carry the weapon in hand (`GET_CURRENT_PED_WEAPON`) and a shot count
  (one each time `IS_PED_SHOOTING` is seen, at most one each 80 ms). While aiming or shooting they also
  carry the aim point: the other player's person nearest the camera's line (within 300 m), or a spot
  120 m along it. The camera's rotation units are learned as Kerosene does. Here, their person is given
  their weapon (the inventory give, as for bodyguards) and fires one bullet per shot from it
  (`SHOOT_SINGLE_BULLET_BETWEEN_COORDS`, owned by their person, 25 damage). An aim within 2.5 m of you
  is aimed at you where you are now. With "Their shots can hurt me" off, it goes 4 m over your head with
  no damage. When their state says they're dead, their person is killed here. When it says they're back,
  it's made again.
- **Vehicle details (1.1.3B51):** body and engine condition are matched once a second (`SET_VEHICLE_FIXED`
  first when theirs was repaired), and lights are on between 20:00 and 06:00 by their clock. Paint, horn
  and siren have readers in this game's commands but no known setters, so they aren't shared.
- **Shared spawns (1.1.3B51):** a vehicle from the trainer's spawner is found near you within a second
  and announced with its place and heading. People are announced as they're made. Each other player
  makes theirs (the same "make a vehicle/person" tasks), keeps at most 20 per player, and removes them
  when that player clears theirs or leaves.
- **More shared (1.1.3B55, `trainer_sync.rs`):** each state also carries health (0-100), wanted level,
  moves (jumping, climbing, swimming, diving, ragdoll, freefall, getting in, melee, invisible, god, explosive
  bullets, vehicle wrecked), the trainer animation playing, and bodyguards (count and model).
  - *Moves and aiming:* a move's start replays the game's own task (jump, climb, skydive). Aiming uses
    "go to while aiming" towards their aim point. Getting in uses the enter-vehicle task when within 6 m
    (3.5 s before they're put in anyway). Getting out uses the leave-vehicle task, and the vehicle stays
    parked: it's reused when they get back in, and removed when they're 200 m from it.
  - *Wrecks, explosions, steering:* a wrecked vehicle runs `EXPLODE_VEHICLE` once. An explosive shot runs
    `ADD_EXPLOSION` at the aim point. Steering is worked out from how fast their heading turns
    (`SET_VEHICLE_STEER_BIAS`), since there's no steering reading.
  - *Hits:* other players' people now take damage, with 10,000 health topped up each frame. Damage from
    this player or their vehicle that isn't a bullet (no shot in the last 0.6 s, or driving) is sent as
    `Hit { target, amount }`. The target takes it with `APPLY_DAMAGE_TO_PED`, from the hitter's person, if
    "Their shots can hurt me" is on.
  - *Markers:* `Ping { kind, x, y, z }` events. A ping is Num /, at the aimed entity, the aim point, or 40 m
    along the camera, and lasts 12 s. A waypoint is shared from the Multiplayer page and lasts 3 minutes.
    Each shows as a tag over the spot and a white diamond on the radar.
- **Physics and parts (1.1.3B56, protocol 7):** each state also carries the vehicle's doors fully open
  (0-5, with the bonnet and boot), tyres burst (0-5) and windows broken (0-7), a bit each, read about seven
  times a second, plus the parachute-open and reloading moves.
  - *Vehicles:* the rotation is blended towards theirs (all the way when more than 30° off) instead of set
    each frame. The position is corrected through the velocity, with a nudge only beyond 3 m (was 1.5 m),
    and a jump beyond 15 m. Rotation units are learned from this player's own vehicle (heading against yaw).
  - *Parts:* doors are opened or shut, tyres burst or fixed, and windows removed as theirs change, and
    checked against the vehicle once a second. Doors are left alone while getting in or out.
  - *Waiting:* while their vehicle (or their driver's) isn't here yet, their person is hidden, with no tag,
    and put straight in once it is. A passenger never gets a vehicle of their own while their driver (same
    model, within 8 m plus 0.3 s of travel) is in the room.
  - *Falling over:* their people can ragdoll (not from being walked into); while down or getting up they
    aren't walked. Their own fall is copied once on foot with a push (`APPLY_FORCE_TO_ENTITY`, as there's no
    known ragdoll command), and falling out of a vehicle skips the climb-out. Ground collision is loaded
    around their people and vehicles.
- **Timing, culling, seats and rooms (1.1.3B57, protocol 8):** each state also carries `time_ms` (the
  sender's clock when taken) and `room` (its interior room key, 0 outside).
  - *Timing:* a state is placed at its sender's time on this clock: the clock offset is the smallest
    arrival-minus-sent seen, creeping up 2 ms a second to follow drift. Each player is drawn behind by one
    gap between states plus how late they come plus twice its spread (averaged), times 1.1, kept within
    60-350 ms. States go out every 33 ms above 15 m/s, else every 50 ms.
  - *Culling:* the server sends a state on in full to players within 400 m of it (`NEAR_METRES`), and to
    the rest every 500 ms (`FAR_EVERY_MS`). People are made within 400 m and put away past 450 m, unless
    this player rides in their vehicle.
  - *Handovers:* a leaving (or far) player's vehicle this player sits in, and what a leaving player spawned,
    are left to the game (`SET_ENTITY_AS_NO_LONGER_NEEDED`) instead of deleted.
  - *Seats:* two players in the same seat of the same model within 1.5 m are in one vehicle. The server
    tells the later one (`SeatTaken`, every 2 s while so), who moves to a free passenger seat or gets out.
  - *Rooms:* their people and vehicles are put in their room (`FORCE_ROOM_FOR_ENTITY`, every 2 s) and
    taken out (`CLEAR_ROOM_FOR_ENTITY`) when they leave it.
  - *Vehicle weapons:* with nothing in hand in a vehicle, the vehicle's weapon is sent as the weapon. Shots
    from a vehicle start 3 m out from it towards the aim.
- **OdzAdmin (1.1.3B58, `server/src/admin.rs`, `admin.html`):** the server serves a web panel on TCP 40120
  (`--admin-port`, `--no-admin`): a standard-library HTTP server, one built-in page, and a JSON API behind a
  session cookie (HttpOnly, SameSite=Strict). Changes also need the `X-Odz: 1` header. Logins are limited
  to 8 failures per address per 15 minutes. The first admin is made with a PIN printed by the server.
  Admins are stored with PBKDF2-SHA256 (20,000 rounds, 16-byte salt). Bans (name and/or address, until a
  time or for ever), whitelist, settings (message of the day, most players) and history are kept in
  `odzadmin/` beside the server.
  - The server sends its own lines as `Relay` chat events from player 0 (three copies, its own count). The
    trainer shows them as "Server". A `Refused` starting with "Kicked" or "Banned" stops the trainer
    joining again until it reconnects.
  - The server pings each player every 5 s (`Ping` with its own clock; the trainer's `Pong`) for the ping
    shown, and counts players each minute for the chart.
- **Licenses, passwords, queue, scoreboard, admin commands (1.1.3B59, protocol 9):** `Hello` carries the
  install's 16-byte key (`%LOCALAPPDATA%\victory\data\multiplayer-key.txt`) and the password
  (`VICTORY_MP_PASSWORD` from the launcher). The server knows the player as `license:` plus the first 20 hex
  digits of the key's SHA-256. `Info` says whether a password is needed. When full, players queue by license
  (dropped after 15 s without asking), and the first in line takes the next free place. `Pings` (each
  player's delay, measured by the server) goes to everyone each second for the scoreboard (PageUp, drawn by
  the overlay). `Admin { kind, x, y, z }` teleports, freezes, unfreezes or heals the player, sent three times.
  - *OdzAdmin:* the player list (`odzadmin/players.txt`: license, last name, first and last seen, time
    played, joins, notes), bans by license (an eighth column in `bans.txt`), restarts (`restarts=` times in
    UTC; a restart puts everyone off with a reason their trainers join again after), timed messages
    (`messages.txt`, `message_every=` minutes), rules (`no_god`, `no_invisible`: a warning, then a kick
    after 30 s) and alerts (rules, moves over 150 m faster than 250 m/s, restarts).
- **Shared world (1.1.3B60, protocol 10, `trainer_world.rs`):** each player's game sends its world things,
  every 0.2 s (looked for every 0.4 s), as `World` datagrams of up to 12. These are the vehicles (with
  driver model) and people on foot within 150 m that aren't mission entities, players or the trainer's. The
  server passes them to players within 400 m of the sender.
  - *Copies:* receivers draw copies within 200 m (at most 48; not where a copy of a player's own vehicle of
    the same model is), made by `Job::WorldCopy` and kept as mission entities. They're moved like players'
    vehicles and people (velocity, nudges, snaps, rotation blend, walks), and put away 2 s after their
    owner stops sending them.
  - *Who makes traffic:* the game makes none (all density multipliers 0 each frame) while a lower-numbered
    player is within 300 m (again past 350 m). Its own cars and people within 150 m are then cleared every
    2 s, unless the player is wanted (the police stay).
  - *Kills and wrecks:* a copy killed or wrecked here while alive at its owner's is sent as a `WorldHit`
    room event. The owner kills or explodes the real one, and the dead flag carries it to everyone.
- **Thrown and launched weapons (1.1.3B61, protocol 11):** while a player holds a weapon that throws or
  fires something that flies (by name: grenades, molotovs, sticky bombs, flares, rockets, launchers), their
  game looks for their own projectile each frame (`GET_PROJECTILE_OF_PROJECTILE_TYPE_WITHIN_DISTANCE`,
  owned by them, within 80 m). The first two sightings, at least 40 ms apart, give where it started and its
  velocity, sent once as a `Throw` room event. Others' games fire the same weapon from that spot along that
  velocity at that speed (`SHOOT_SINGLE_BULLET_BETWEEN_COORDS`, their avatar as the owner), so a grenade
  follows the same arc and a rocket flies with its trail. Those weapons' shots aren't replayed along the aim.
- **Voice (1.1.3B61, protocol 11, `trainer_voice.rs`):** hold N (not while typing). The microphone is read
  through `winmm` at 16 kHz mono in 40 ms pieces, each IMA ADPCM (3 bytes of state, then 4 bits a sample:
  323 bytes), sent as `Voice` datagrams. The server passes each to the players within 60 m of the sender
  (30 a second at most from anyone). Each voice waits for two pieces (80 ms), keeps at most eight, drops
  late or repeated pieces, and is mixed at a loudness by distance (full within 5 m, falling to nothing at
  50 m). The microphone opens on the first N and closes after 10 s without it; the sound out opens when
  someone talks and closes after 30 s of quiet. A talking player's name tag says "(talking)", and
  "Talking" shows low in the middle while you do.
- **Server scripts (1.1.3B61, `server/src/scripts.rs`):** every `.ps1`, `.py`, `.js`, `.cmd`, `.bat` and
  `.exe` in the `resources` folder beside the server (not starting with `_`) is started with it, events
  written to its input and commands read from its output as JSON lines (the folder's `README.txt` lists
  them: join, leave, chat, registered `/commands`, deaths, the player list; say, tell, alert, kick, ban,
  teleport, freeze, unfreeze, heal). A registered command's chat line goes to its script only. Scripts
  that stop start again after 10 s, five times at most. `welcome-and-report.ps1` ships as an example.
- **Log:** every 10 seconds, log.txt gets a "multiplayer:" line with the send rate and, for each player,
  updates a second, how far they're drawn from where they are, and whether their legs move or their
  vehicle is there.

- **Worn wardrobe over state bags (1.1.3B66, still protocol 12):** each player's worn wardrobe pieces (the
  wardrobe's item ids, the same ones the Wardrobe page shows) go to the server in a state bag (`wardrobe`), so
  they need no new message: a 1.1.3B65 server carries them unchanged. Every other trainer decodes it, and their
  name tag says how many pieces that player is wearing. The pieces aren't put on their person here: a copy is a
  plain ped with no inventory, so there is nothing to equip (see "What comes next").

## Running a server

The server is tiny: almost any machine or the cheapest rented server will do. It uses next to no CPU,
and about 0.3 Mbit/s each way per player (about 10 Mbit/s for a full 32).

### On a rented Linux server (a "VPS")

1. Rent the smallest Linux server near your players: 1 CPU and 512 MB to 1 GB of RAM is plenty, with
   Ubuntu or Debian. Note its public IP address.
2. Copy `odysseyvi-server-linux-x64` from the release to it, for example with
   `scp odysseyvi-server-linux-x64 root@SERVER_IP:/usr/local/bin/odysseyvi-server`, then run
   `chmod +x /usr/local/bin/odysseyvi-server`.
3. Open UDP port 7788. On the server: `ufw allow 7788/udp`. On the hosting company's own firewall, if it
   has one, allow UDP 7788 coming in.
4. Make it run all the time. Save this as `/etc/systemd/system/odysseyvi-server.service`:

   ```ini
   [Unit]
   Description=OdysseyVI multiplayer server
   After=network-online.target

   [Service]
   ExecStart=/usr/local/bin/odysseyvi-server --port 7788
   Restart=always
   DynamicUser=yes

   [Install]
   WantedBy=multi-user.target
   ```

   Then run `systemctl daemon-reload && systemctl enable --now odysseyvi-server`. To see who joins:
   `journalctl -u odysseyvi-server -f`.
5. It shows on everyone's server list within 20 seconds. Name it with `--name "My server"` in
   `ExecStart`. A private one (`--private`) is added by its IP on the launcher's Multiplayer page.

### On Windows (1.1.3B47: the easy way)

The server comes in every release zip, in the `Multiplayer-Server` folder where OdysseyVI is installed,
with its scripts, `server-name.txt` (its name on the list: the first line) and a README.

- **Host on your own PC:** double-click `Start-Server.cmd`. The first time, it asks Windows to let UDP
  7788 through the firewall. The server shows on everyone's list within 20 seconds. It also shows the
  addresses to give out, for a friend who can't see it:
  - `127.0.0.1` for yourself on the same PC.
  - Your `192.168...` address for friends at home.
  - Your internet address for friends anywhere else. Your router must forward UDP 7788 to this PC.

  Close the window to stop the server.
- **On a PC or rented Windows server that stays on (1.1.3B48):** copy the folder there, then right-click
  `Install-Server.cmd` → Run as administrator. It opens the firewall and starts the server in its own
  console window, like other game servers. The window shows everything live, every line stamped with
  the time (UTC): a "Running: N of 32 players" line every 30 seconds, and everyone who joins or
  leaves. The window opens again whenever you log in, and the server restarts by itself if it ever
  stops. Closing the window stops it.
  - On a rented server, disconnect Remote Desktop (close it with the X) rather than signing out, and the
    window keeps running. After the machine restarts, log in once.
  - **No window instead:** `Install-Server-Background.cmd` runs it in the background through restarts,
    logged in or not. `Watch-Server.cmd` then shows its log live (it opens whenever you log in).
  - `Uninstall-Server.cmd` removes either. Everything is also kept in `server-log.txt`.
- **Renting a Windows server:** any small Windows Server VPS works (2 GB of RAM; Windows hosting usually
  costs more than Linux). Connect with Remote Desktop, copy the folder over, and run
  `Install-Server.cmd` as above. Also allow UDP 7788 in the hosting company's firewall panel, if there is
  one.

### Options

```text
odysseyvi-server [--port 7788] [--bind 0.0.0.0] [--name "My server"] [--private] [--list HOST:PORT]
                 [--log FILE]
```

`--rooms` (before 1.1.3B52) is still accepted and does nothing.

The server and the trainers must be from versions with the same protocol: 1.1.3B47 moved to protocol
2, 1.1.3B49 to 3, 1.1.3B51 to 4, 1.1.3B52 to 5, 1.1.3B55 to 6, 1.1.3B56 to 7, 1.1.3B57 to 8, 1.1.3B59 to 9, 1.1.3B60 to 10 and 1.1.3B61 to 11, so update the server along with
everyone's OdysseyVI.

## What comes next

1. **Vehicle paint, mods, horn and siren**, once commands to set them are found (1.1.3B61 looked again:
   the game's script commands have no mod or paint setter that can be confirmed; the one beside
   `SET_VEHICLE_MOD_KIT` works on the model, not the vehicle). The public community native table
   (`NotHGM/gta6-hash-database`) names `SET_VEHICLE_LIVERY` and `SET_VEHICLE_EXTRA` for 1.0.2.1 but no reader for
   either, so a shared livery can only be one the trainer chooses, not one read off the sender's car.
2. **Clothing on other players' people**, which needs an avatar with an inventory: the story characters'
   persistent characters (make, spawn, and equip on that character's own wardrobe) rather than a plain ped of
   their model.
3. **The game's own map markers**, once its marker styles are known.
4. **Server console commands** (list, kick, say) and **server passwords**.

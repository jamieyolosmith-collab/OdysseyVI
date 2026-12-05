# OdysseyVI multiplayer (1.1.3B46, walking and driving from 1.1.3B47, shared time from 1.1.3B49)

Friends play in the same world: each runs the game with the trainer, everyone joins the same **room**
on the same **server**, and each sees the others as people where they really are.

It only links OdysseyVI players to a server you run. The game's own online services are never used.

## How it fits together

```text
 player A (trainer)  --UDP-->  odysseyvi-server  <--UDP--  player B (trainer)
   sends A's character            passes A's to B           sends B's character
   20 times a second              and B's to A              draws A as a person
```

- **Server:** `server/` (`odysseyvi-server`). A small UDP relay, standard library only. It keeps rooms
  (up to 16 players each), passes each player's character on at once to the rest of their room, and sends
  the room's player list every second. It drops a player it hasn't heard from for 10 seconds.
- **Messages:** `crates/victory-loader/src/mp_proto.rs`. The server includes this same file, so both
  sides always agree. Each datagram is `"OVMP"`, the protocol version (3 since 1.1.3B49), the kind, then the body. A
  server and a trainer of different versions ignore each other.
- **Trainer:** `crates/victory-loader/src/trainer_net.rs`. When the launcher sets a server, a thread
  joins the room and sends your character 20 times a second: position, heading, velocity, model,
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
- **Launcher:** Trainer page → Multiplayer: server, your name, room code. These become
  `VICTORY_MP_SERVER`, `VICTORY_MP_NAME` and `VICTORY_MP_ROOM` for the engine.
- **In game:** Num * → Multiplayer shows the connection state, the delay and the room, updates sent a
  second and received from each player. Pick a player to go to them.
- **Shared time and weather (1.1.3B49):** the room's host is the player with the lowest id (the first to
  join who is still there). Once a second, each other player's clock is set to the host's if it's more
  than 60 seconds off (either way round midnight), and the host's weather is applied each time it
  changes. "Share time and weather" on the Multiplayer page turns this off for you.
- **Names (1.1.3B50):** each frame, every other player's head (1.1 m over their person, 1.4 m in a
  vehicle) is put on the screen with the game's own "screen place of a world place" command. The names
  go to the overlay (`victory_core::menu::set_tags`), which draws each in its own small see-through
  window, moved about 30 times a second. Names vanish 0.3 s after the game stops updating them. "Names
  over players" on the Multiplayer page turns them off.
- **Log:** every 10 seconds, log.txt gets a "multiplayer:" line with the send rate and, for each player,
  updates a second, how far they're drawn from where they are, and whether their legs move or their
  vehicle is there.

## Running a server

The server is tiny: almost any machine or the cheapest rented server will do. It uses next to no CPU,
and for 16 players about 0.3 Mbit/s each way.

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
5. Everyone puts the server's IP (or a domain name pointing at it) in the launcher, with the same room
   code.

### On Windows (1.1.3B47: the easy way)

The server comes in every release zip, in the `Multiplayer-Server` folder where OdysseyVI is installed,
with three scripts and a README.

- **Host on your own PC:** double-click `Start-Server.cmd`. The first time, it asks Windows to let UDP
  7788 through the firewall. It then shows the addresses to give out:
  - `127.0.0.1` for yourself on the same PC.
  - Your `192.168...` address for friends at home.
  - Your internet address for friends anywhere else. Your router must forward UDP 7788 to this PC.

  Close the window to stop the server.
- **On a PC or rented Windows server that stays on (1.1.3B48):** copy the folder there, then right-click
  `Install-Server.cmd` → Run as administrator. It opens the firewall and starts the server in its own
  console window, like other game servers. The window shows everything live, every line stamped with
  the time (UTC): a "Running: N players in M rooms" line every 30 seconds, and everyone who joins or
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
odysseyvi-server [--port 7788] [--bind 0.0.0.0] [--rooms 64] [--log FILE]
```

The server and the trainers must be from versions with the same protocol: 1.1.3B47 moved to protocol
2 and 1.1.3B49 to protocol 3, so update the server along with everyone's OdysseyVI.

## What comes next

1. **Shooting and harm:** aiming and shooting shown, and damage passed on.
2. **Shared world:** what each spawns shown to all (time and weather are shared from 1.1.3B49).
3. **Vehicle details:** colours and damage, horn and lights.
4. **Room passwords** and a server list, if there's a need.

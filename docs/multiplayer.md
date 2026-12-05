# OdysseyVI multiplayer (1.1.3B46, first test)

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
  sides always agree. Each datagram is `"OVMP"`, the protocol version (1), the kind, then the body. A
  server and a trainer of different versions ignore each other.
- **Trainer:** `crates/victory-loader/src/trainer_net.rs`. When the launcher sets a server, a thread
  joins the room and sends your character 20 times a second: position, heading, speed, model, vehicle
  and seat. Each game frame, another player's person is made (once, with the same "make a person" job
  the People page uses) and moved to where that player is: smoothly when near, at once when far away.
  Those people are kept unhurt, ignore the world, and have no collision.
- **Launcher:** Trainer page → Multiplayer: server, your name, room code. These become
  `VICTORY_MP_SERVER`, `VICTORY_MP_NAME` and `VICTORY_MP_ROOM` for the engine.
- **In game:** Num * → Multiplayer shows the connection state, the delay and the room. Pick a player to
  go to them.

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

### On your own Windows PC

Run `odysseyvi-server.exe` from the release; Windows asks to let it through its firewall. Friends outside
your home network also need your router to forward UDP 7788 to that PC. A rented server avoids this.

### Options

```text
odysseyvi-server [--port 7788] [--bind 0.0.0.0] [--rooms 64]
```

## What comes next

1. **Walking and running:** others play their walk instead of sliding, by giving their person a "go to"
   task with their speed.
2. **Vehicles:** the other player's vehicle made from its model, with their person seated, and moved with
   them. The state already carries the vehicle's model and seat.
3. **Shooting and harm:** aiming and shooting shown, and damage passed on.
4. **Shared world:** one player's time and weather for everyone, and what each spawns shown to all.
5. **Room passwords** and a server list, if there's a need.

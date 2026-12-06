OdysseyVI multiplayer server for Windows
========================================

Play together: everyone runs OdysseyVI with the trainer on, opens the launcher's Multiplayer page and
joins this server from the list. Up to 32 players play together on one server.

NAME IT
  Put its name in server-name.txt in this folder (the first line; up to 32 letters), then start or
  restart it. It shows in everyone's server list within 20 seconds. To keep it off the list, add
  --private after odysseyvi-server.exe in Start-Server.cmd; friends then add it by its address.

HOST ON YOUR OWN PC (easiest)
  1. Double-click Start-Server.cmd. Say Yes when Windows asks about the firewall (the first time only).
  2. It shows on the list, and the addresses to give out if a friend can't see it:
       - you, playing on this same PC:   127.0.0.1
       - friends on your home network:   the 192.168... address it shows
       - friends anywhere else:          the internet address it shows. Your router must forward
                                         UDP port 7788 to this PC (search your router's model and
                                         "port forwarding").
  3. Keep the window open while you play. Close it to stop the server.

ON A PC OR RENTED WINDOWS SERVER THAT STAYS ON
  1. Copy this folder there (for example to C:\OdysseyVI-Server) and extract it if it's a zip.
  2. Right-click Install-Server.cmd -> Run as administrator. The server starts in its own console
     window, showing everything it does live (a "Running" line every 30 seconds, who joins and
     leaves), and opens again whenever you log in. If it ever stops, it starts again by itself.
     Closing the window stops the server.
       - On a rented server: disconnect Remote Desktop (close it with the X) rather than signing out,
         and the window keeps running. After the machine restarts, log in once and it's back.
  3. On a rented server, also allow UDP 7788 in the hosting company's own firewall panel, if it has one.
  4. Give everyone the server's internet address (the window shows it).
  Prefer no window, running through restarts without logging in? Use Install-Server-Background.cmd
  (as administrator) instead; Watch-Server.cmd then shows what it's doing.
  Uninstall-Server.cmd (as administrator) removes either.

ADMIN PANEL (OdzAdmin)
  The server has a web admin panel, like txAdmin: open http://localhost:40120 on the server's PC, or
  http://the-server's-address:40120 from any browser (TCP 40120 must be allowed through the firewall,
  and on a rented server through the hosting company's firewall too).
  - The first time, it asks for a PIN: the server's window (or server-log.txt) shows it. Then make your
    admin account. Add more admins on the Admins page.
  - Dashboard: players online, uptime, traffic, a 24-hour chart, announcements, kick everyone.
  - Live Console: everything the server says, as it happens, and announcements.
  - Players: click a player to message, warn, kick or ban them (by name and address; 2 hours to
    permanent). Bans, History (what every admin did), Whitelist, Settings (name, message of the day,
    most players, on or off the server list) and Admins pages.
  - What it keeps is in the odzadmin folder beside the server. Passwords are stored salted and hashed.
  - It's plain HTTP: use a strong password. To turn it off: --no-admin. Another port: --admin-port 40200.
  - Also: teleport, freeze and heal players; a player list by license (a lasting ID per install) with
    notes; bans by license; a join password; daily restarts and timed messages; rules against trainer
    god mode and invisibility; alerts.

SERVER SCRIPTS (1.1.3B61)
  Scripts in the resources folder start with the server, like FiveM's resources (PowerShell, Python or
  Node): they hear joins, leaves, chat and their own /commands, and can message, kick, ban, teleport,
  freeze or heal players. welcome-and-report.ps1 is an example (a welcome, /online and /report). How
  they work: resources\README.txt. Put _ at the front of a script's name to leave it off.

VOICE CHAT (1.1.3B61)
  Players hold N to talk to those within 50 m. The server only passes it on; nothing to set up.

Notes
  - Up to 32 players on a server. Everyone on it plays together.
  - Everyone needs the same OdysseyVI version.
  - It uses almost no CPU, and about 0.3 Mbit/s per player each way.
  - The window also shows the chat as it happens ("Name: line"), when someone spawns something, and
    when the server list sees a server.
  - It only passes players' positions, chat and spawns between their trainers, and tells the
    OdysseyVI server list (141.98.157.46) its name and how many are playing; it never talks to the
    game's own online services.
  - Another port: Start-Server.cmd 7800 (and put address:7800 in the launcher).

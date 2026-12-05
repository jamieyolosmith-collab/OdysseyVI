OdysseyVI multiplayer server for Windows
========================================

Play together: everyone runs OdysseyVI with the trainer on, and in the launcher (Trainer page ->
Multiplayer) puts this server's address and the same room code.

HOST ON YOUR OWN PC (easiest)
  1. Double-click Start-Server.cmd. Say Yes when Windows asks about the firewall (the first time only).
  2. It shows the address to give out:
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

Notes
  - Up to 16 players a room; any room code works, and whoever types the same one plays together.
  - Everyone needs the same OdysseyVI version.
  - It uses almost no CPU, and about 0.3 Mbit/s per player each way.
  - The window also shows the room chat as it happens ("[room] Name: line") and when someone spawns
    something.
  - It only passes players' positions, chat and spawns between their trainers; it never talks to the
    game's own online services.
  - Another port: Start-Server.cmd 7800 (and put address:7800 in the launcher).

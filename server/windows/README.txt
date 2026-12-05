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
  1. Copy this folder there (for example to C:\OdysseyVI-Server).
  2. Right-click Install-Server.cmd -> Run as administrator. The server runs now and whenever Windows
     starts (in the background, logged in or not). A live window, Watch-Server.cmd, opens whenever you
     log in: it says the server is running, prints a "Running" line every 30 seconds, and shows who
     joins and leaves (all also kept in server-log.txt). Closing that window doesn't stop the server.
  3. On a rented server, also allow UDP 7788 in the hosting company's own firewall panel, if it has one.
  4. Give everyone the server's internet address (Install-Server shows it).
  Uninstall-Server.cmd (as administrator) removes it.

Notes
  - Up to 16 players a room; any room code works, and whoever types the same one plays together.
  - Everyone needs the same OdysseyVI version.
  - It uses almost no CPU, and about 0.3 Mbit/s per player each way.
  - It only passes players' positions between their trainers; it never talks to the game's own online
    services.
  - Another port: Start-Server.cmd 7800 (and put address:7800 in the launcher).

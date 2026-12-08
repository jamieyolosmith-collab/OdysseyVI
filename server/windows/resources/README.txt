OdysseyVI server scripts (1.1.3B61)
===================================

Every script in this folder starts with the server, like FiveM's resources: PowerShell (.ps1), Python
(.py), Node.js (.js), .cmd/.bat and .exe. Python and Node need installing on the server's PC; PowerShell
comes with Windows. Put _ at the front of a script's name to leave it off (_my-script.ps1). The server's
window shows each script starting, anything it prints that isn't a command, and its errors. A script
that stops is started again after 10 seconds (five times at most). Restart the server after adding,
changing or removing a script.

welcome-and-report.ps1 is an example (and on): a welcome for each player, /online and /report.

HOW A SCRIPT TALKS TO THE SERVER
  The server writes events to the script's input, and the script writes commands to its output: one
  JSON object a line each way. Flush after each line (Python: print(..., flush=True) or run with -u,
  which the server does; PowerShell: [Console]::Out.Flush()).

EVENTS (the script reads these)
  {"event":"start","server":"My server"}                     when the script starts
  {"event":"join","id":3,"name":"Bob","license":"license:..."} a player joined
  {"event":"leave","id":3,"name":"Bob","license":"..."}        left, timed out, kicked or banned
  {"event":"chat","id":3,"name":"Bob","license":"...","text":"hello"}
  {"event":"command","id":3,"name":"Bob","license":"...","command":"heal","args":"me now"}
                                                             /heal me now, when this script took /heal
  {"event":"died","id":3,"name":"Bob","license":"..."}
  {"event":"players","players":[{"id":3,"name":"Bob","license":"...","x":1.0,"y":2.0,"z":3.0}, ...]}
                                                             the answer to {"do":"players"}
  {"event":"bag","id":3,"name":"Bob","license":"...","scope":0,"ent":0,"key":"job","value":"police"}
                                                             1.1.3B65: a player's bag was set or cleared
                                                             (scope 0 the player, 1 one of their world things).
  {"event":"custom","id":3,"name":"Bob","license":"...","kind":"hud","text":"..."}
                                                             1.1.3B65: a player's game sent a script event of
                                                             its own (kind names it; text carries anything).
  "license" is a player's lasting ID (empty for an older OdysseyVI). "id" is their number on the server now.

COMMANDS (the script writes these)
  {"do":"command","name":"heal"}           /heal in the chat comes to this script only, and isn't shown
                                           to the other players
  {"do":"say","text":"..."}                  to everyone, in the chat
  {"do":"tell","id":3,"text":"..."}          to one player
  {"do":"alert","text":"..."}                an alert in OdzAdmin and the server's window
  {"do":"kick","id":3,"reason":"..."}
  {"do":"ban","id":3,"hours":24,"reason":"..."}      hours 0: for good. By name, address and license.
  {"do":"teleport","id":3,"x":0,"y":0,"z":70}      or "to":5 for beside player 5
  {"do":"freeze","id":3}   {"do":"unfreeze","id":3}   {"do":"heal","id":3}
  {"do":"players"}                         who's on, and where (a "players" event back)
  {"do":"bag","id":3,"scope":"player","key":"job","value":"police:3"}
                                           1.1.3B65: a state bag on player 3, kept by the server and passed
                                           to the others and to every player who joins later ("scope":"entity"
                                           with "ent":<world thing id> puts it on one of their world things
                                           instead). value "": cleared. 64 bags a player at most, 96 letters
                                           a key or value.
  Chat lines are 110 letters at most. Kicks and bans show in OdzAdmin's History as "script <name>".

A SMALL ONE IN PYTHON (hello.py)
  import sys, json
  def send(d): print(json.dumps(d), flush=True)
  for line in sys.stdin:
      e = json.loads(line)
      if e["event"] == "join":
          send({"do": "say", "text": e["name"] + " is here"})

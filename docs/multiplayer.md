# Playing a match with other people

This is the guide for players. How it works and what has been checked is in `docs/multiplayer-implementation.md`.

Every player needs the game's data and `btm-playtest` of the same build. One player hosts and gives the others an
invite code; the others join with it.

## From the game's menus

Start `btm-playtest` as for a single-player game and choose **MULTI** in the main menu. Select Connection lists:

- **Host a game on the local network**: everyone is on the same network.
- **Host a game over the internet**: a box first names the public servers that are asked for your address from
  outside, and says that they see your public IP address and nothing else; OK asks them, Cancel asks nobody. Your
  own router is also asked to forward the game's port (NAT-PMP or UPnP, nothing outside your network); when it does,
  the invite code is all a player needs.
- **Join a game with an invite code**: paste the code with Ctrl+V (or type it) and press Enter.
- Under these, **the games hosted on your local network**, for example `Join Alice's game  (Painted Desert, 1/4)`:
  the host's name, the map, the seats taken and in all. Select one to join it; no code is needed. The list follows
  the network while the screen is open (about every second); a game that is full, has begun or was closed leaves it.
  It shows three games at most.

The first time, a box asks for your name (when you join with a code, after the code box, so that the code is not
pasted into the name box; the name box refuses a code). **Your Name** on the same screen changes it. A name is at
most 12 characters. It is kept in `btm-net/player-name.txt`.

The host's battle room shows the invite code in its message lines and copies it to the clipboard (a click on the
message lines copies it again and shows it again at the foot of the lines). A host **on the local network** is seen
by everyone on that network in their list, who can join without the code. A host **over the internet** is in nobody's
list: give its code only to the people you invite, it holds your address. If a player cannot get in, the room says
what to do: on the local network, let btm-playtest through the host's firewall (below); over the internet it says
whether your router opened the port. The room has four seats:

- **Each player chooses their own side, colour and team.** A click on your side button changes ARM to CORE and back;
  a click on your colour square gives the next colour nobody else has; a click on your team button (under "Team")
  goes through "-" (no team), 1, 2, 3 and 4. Players with the same team number are allies.
- **Computer players.** The host clicks an "Open" seat and a computer player takes it; a click on "Computer" opens
  the seat again. The host sets the computer players' sides, colours and teams. People who join take only open
  seats.
- A click on a guest's name offers the host to remove them.

The host also chooses the map (Select Map) and the four options. **Start Game** works once two seats are taken, by
people or computer players (the host and one computer player is a match). With everybody on one team the match
would be over at once, so Start is refused and the messages say why. Only when the host is over the internet and
its router did not open the port, a guest that cannot get through is shown a reply code, copied to its clipboard:
the guest sends it to the host, who pastes it into the room's message box and presses Enter. On the local network,
or when the router opened the port, there is no reply code: a guest that gets no answer is told the host does not
answer, and the host's firewall is what to look at.

When the host leaves its room (Previous Menu, or closing the program), every guest's room closes at once with "The
host closed the game." When a guest leaves, its seat is free at once and the host's messages say so. A player who
is lost without a word (the network, a crash) is noticed after 15 seconds.

After the match the score screen's Main Menu button goes back to the main menu; another match can be hosted or
joined without restarting. When something fails, a box says what and goes back to Select Connection.

## From the command line

The match is chosen on the host's command line and starts when everyone has joined and loaded.

## Hosting

```
btm-playtest --game "<game data>" --host --map "Painted Desert" --players 2 --lan
```

| Option | What it does |
| --- | --- |
| `--map NAME` | the map. `--scenario FILE` gives a whole scenario file in its place |
| `--players N` | how many seats the match has, people and computer players together, 2 to 10 (default 2) |
| `--sides ARM,CORE` | the side of each seat, in the order of their slots (default: ARM and CORE in turn) |
| `--teams 1,2` | the team of each seat, in slot order: 0 is no team, 1 to 4 a team (default: no teams) |
| `--colors 0,1` | the colour of each seat, in slot order, 0 to 9, each different (default: the slot's number) |
| `--ai 2,3` | the seats of computer players (not slot 0, which is yours) |
| `--commander-death 0` or `1` | 1 (the default): a player whose commander dies is out. 0: the match goes on |
| `--max-units N` | the most units of each player, 20 to 3200 (default 250, the game's own). See the note below |
| `--search-steps N` | the pathfinding steps of a tick, up to 100000 (default 0: the game's own 1333). 6665 lets a large army find its way sooner |
| `--name NAME` | your name, shown in the lobby and on the score screen (for a guest too) |
| `--port P` | the UDP port to listen on (default: any free one; for a guest too) |
| `--secret -` | read the session's secret, 10 hex digits, from the first line typed (or piped) in, in the place of a random one |

`--max-units` and `--search-steps` also work without `--host`: they then set the skirmishes you start and the matches you host from the menus.
Every player's computer runs the whole match, so the slowest one sets how many units are playable, whatever the limit allows.

The host must say how the others reach it, with one of:

| Option | When |
| --- | --- |
| `--lan` | everyone is on the same network. The code holds this machine's address on that network |
| `--advertise IP` | you know the address the others should use: a public address, or a router you forwarded the port on |
| nothing | over the internet. Two public STUN servers are asked what address your connection has from outside. Before it asks, the program says which servers, and that they will see your public IP address and nothing else |
| `--stun HOST:PORT` | ask this server in their place (may be given more than once) |
| `--no-stun` | ask no server; needs `--lan` or `--advertise` |

The host prints an invite code, `BTM-` and 20 characters (`BTM-XXXX-XXXX-XXXX-XXXX-XXXX`; a code of the older, longer
form is refused as from another version). **The code is not a password that hides anything:** it
holds your address and the secret of this one session, and anyone who sees it can read both. Give it only to the
people you invite. It stops working when the match starts or you quit.

The host's terminal is the lobby. The match does not begin until the host types `start` and Enter. Before that:

| Type | What it does |
| --- | --- |
| `players` | shows who has joined, and each seat's side, colour and team |
| `map NAME` | changes the map (for a match made with `--map`) |
| `kick NAME` or `kick SLOT` | removes a player; their seat is free again |
| `computer SLOT`, `open SLOT` | puts a computer player in a free seat, and takes it out (a match made with `--map`) |
| `side SLOT ARM`, `color SLOT 0-9`, `team SLOT 0-4` | a seat's side, colour and team (0 is no team) |
| `start` | begins the match with the players who have joined |

(`--auto-start` begins the match by itself as soon as every seat that is not a computer player's has a person.)

## Joining

```
btm-playtest --game "<game data>" --join
```

The program asks for the code. (You can also put the code after `--join`, but then it stays in your shell's
history.) The host gives you your slot and the match; your window shows your commander when everyone has loaded.

If the program says **"no answer from the host's address"**: the host's firewall or router did not let you in.

- On one network: the host must allow the program when Windows asks (on private networks; the same rule lets the
  others' lists find the game: it answers on UDP port 40917). Windows does not always ask (it did not on
  the first try between two machines, where the network was marked Public). Then, in a PowerShell run as
  administrator on the host, with the path of your copy:
  `New-NetFirewallRule -DisplayName "btm-playtest" -Direction Inbound -Action Allow -Protocol UDP -RemoteAddress LocalSubnet -Program "C:\path\to\btm-playtest.exe"`.
  There is no reply code on one network: the firewall rule is the way.
- Over the internet: after 5 seconds with no answer the program shows a **reply code**. Send it to the host the
  same way the invite came; the host pastes it into its terminal and presses Enter. The reply code holds your
  address and the session's secret, like the invite.
- If the host's program said its router "maps per destination", joining works only if the host forwards its port
  and uses `--advertise`.

If it says the host "refused", the reason follows: other game data, a match that has begun. A guest with another
build of the program is let in, and the host's room warns about it: the match may go out of step, and if it does, it
stops with a desync.

`btm-playtest --version` shows, on one line, the program's version (from the release tag) and the short commit it was
built from, for example `btm-playtest 0.1.3 (a7e3c43)`. Two players whose lines differ run different builds.

## In the match

- Each player sees the match at the size of its own `--size` (the players' sizes may differ).
- Your orders reach every machine a few ticks after you give them (the input delay).
- The pause key pauses the match for everyone, and any player can let it go on. The other players' terminals say
  the match is paused.
- `+` and `-` change the game's speed for everyone.
- Chat and the console are not carried.
- A player who closes the window leaves: their units are destroyed. If the host leaves, the match ends for
  everyone.
- The match ends when only allies are left. Teams are chosen in the room and stay as they are for the whole
  match: a change of allies during a match is not carried between the machines.

## If something goes wrong

The program's exit status says how the match ended: 0 it ended (decided, or a player left), 1 an error, 2 it never
started (the join failed, or the players never all arrived), 3 the connection was lost, 4 a desync.

Each machine writes to `./btm-net` (or `--net-out DIR`):

- `replays/match-<date>-slot<N>.btmrec`: the record of the match. `btm-netplay --game DIR --out DIR --replay FILE`
  plays it again with no network and checks it.
- `desync-<tick>-slot<N>/`: written when the machines stop agreeing on the match. The match stops. To find the
  cause, the people who work on btm need this directory and the record **from every machine**.

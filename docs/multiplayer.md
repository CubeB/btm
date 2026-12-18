# Playing a match with other people

This is the guide for players. How it works and what has been checked is in `docs/multiplayer-plan.md`.

Every player needs the game's data and `btm-playtest` of the same build. One player hosts and gives the others an
invite code; the others join with it.

## From the game's menus

Start `btm-playtest` as for a single-player game and choose **MULTI** in the main menu. Select Connection lists:

- **Host a game on the local network**: everyone is on the same network.
- **Host a game over the internet**: a box first names the public servers that are asked for your address from
  outside, and says that they see your public IP address and nothing else; OK asks them, Cancel asks nobody.
- **Join a game with an invite code**: paste the code with Ctrl+V (or type it) and press Enter.

The first time, a box asks for your name; **Your Name** on the same screen changes it. It is kept in
`btm-net/player-name.txt`.

The host's battle room shows the invite code in its message lines and copies it to the clipboard (a click on the
message lines copies it again). Give it only to the people you invite: it holds your address. The room has four
seats:

- **Each player chooses their own side, colour and team.** A click on your side button changes ARM to CORE and back;
  a click on your colour square gives the next colour nobody else has; a click on your team button (under "Team")
  goes through "-" (no team), 1, 2, 3 and 4. Players with the same team number are allies.
- **Computer players.** The host clicks an "Open" seat and a computer player takes it; a click on "Computer" opens
  the seat again. The host sets the computer players' sides, colours and teams. People who join take only open
  seats.
- A click on a guest's name offers the host to remove them.

The host also chooses the map (Select Map) and the four options. **Start Game** works once two seats are taken, by
people or computer players (the host and one computer player is a match). With everybody on one team the match
would be over at once, so Start is refused and the messages say why. If a guest cannot get through, its screen
shows a reply code, copied to its clipboard: the guest sends it to the host, who pastes it into the room's message
box and presses Enter.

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
| `--players N` | how many people play, 2 to 10 (default 2) |
| `--sides ARM,CORE` | the side of each player, in the order of their slots (default: ARM and CORE in turn) |
| `--commander-death 0` or `1` | 1 (the default): a player whose commander dies is out. 0: the match goes on |
| `--name NAME` | your name, shown in the lobby and on the score screen (for a guest too) |
| `--port P` | the UDP port to listen on (default: any free one) |

The host must say how the others reach it, with one of:

| Option | When |
| --- | --- |
| `--lan` | everyone is on the same network. The code holds this machine's address on that network |
| `--advertise IP` | you know the address the others should use: a public address, or a router you forwarded the port on |
| nothing | over the internet. Two public STUN servers are asked what address your connection has from outside. Before it asks, the program says which servers, and that they will see your public IP address and nothing else |
| `--stun HOST:PORT` | ask this server in their place (may be given more than once) |
| `--no-stun` | ask no server; needs `--lan` or `--advertise` |

The host prints an invite code, `BTM-` and 32 characters. **The code is not a password that hides anything:** it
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

(`--auto-start` begins the match by itself as soon as `--players` people are there.)

## Joining

```
btm-playtest --game "<game data>" --join
```

The program asks for the code. (You can also put the code after `--join`, but then it stays in your shell's
history.) The host gives you your slot and the match; your window shows your commander when everyone has loaded.

If the program says **"no answer from the host's address"**: the host's firewall or router did not let you in.

- On one network: the host must allow the program when Windows asks. Windows does not always ask (it did not on
  the first try between two machines, where the network was marked Public). Then, in a PowerShell run as
  administrator on the host, with the path of your copy:
  `New-NetFirewallRule -DisplayName "btm-playtest" -Direction Inbound -Action Allow -Protocol UDP -RemoteAddress LocalSubnet -Program "C:\path\to\btm-playtest.exe"`.
  Or, with no administrator: the guest's reply code, as below.
- Over the internet: after 5 seconds with no answer the program shows a **reply code**. Send it to the host the
  same way the invite came; the host pastes it into its terminal and presses Enter. The reply code holds your
  address and the session's secret, like the invite.
- If the host's program said its router "maps per destination", joining works only if the host forwards its port
  and uses `--advertise`.

If it says the host "refused", the reason follows: other game data, a match that has begun. A guest with another
build of the program is let in, and the host's room warns about it: the match may go out of step, and if it does, it
stops with a desync.

## In the match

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

Each machine writes to `./btm-net` (or `--net-out DIR`):

- `replays/match-<date>-slot<N>.btmrec`: the record of the match. `btm-netplay --game DIR --out DIR --replay FILE`
  plays it again with no network and checks it.
- `desync-<tick>-slot<N>/`: written when the machines stop agreeing on the match. The match stops. To find the
  cause, the people who work on btm need this directory and the record **from every machine**.

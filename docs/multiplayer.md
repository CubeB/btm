# Playing a match with other people

This is the guide for players. How it works and what has been checked is in `docs/multiplayer-plan.md`.

Every player needs the game's data and `btm-playtest` of the same build. One player hosts and gives the others an
invite code; the others join with it. There are no menus for this yet: the match is chosen on the host's command
line and starts when everyone has joined and loaded.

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
| `players` | shows who has joined |
| `map NAME` | changes the map (for a match made with `--map`) |
| `kick NAME` or `kick SLOT` | removes a player; their seat is free again |
| `start` | begins the match with the players who have joined |

(`--auto-start` begins the match by itself as soon as `--players` people are there.)

## Joining

```
btm-playtest --game "<game data>" --join
```

The program asks for the code. (You can also put the code after `--join`, but then it stays in your shell's
history.) The host gives you your slot and the match; your window shows your commander when everyone has loaded.

If the program says **"no answer from the host's address"**: the host's firewall or router did not let you in.

- On one network: the host must allow the program on private networks when Windows asks.
- Over the internet: after 5 seconds with no answer the program shows a **reply code**. Send it to the host the
  same way the invite came; the host pastes it into its terminal and presses Enter. The reply code holds your
  address and the session's secret, like the invite.
- If the host's program said its router "maps per destination", joining works only if the host forwards its port
  and uses `--advertise`.

If it says the host "refused", the reason follows: another build of the program, other game data, a match that has
begun.

## In the match

- Your orders reach every machine a few ticks after you give them (the input delay).
- The pause key pauses the match for everyone, and any player can let it go on. The other players' terminals say
  the match is paused.
- `+` and `-` change the game's speed for everyone.
- Chat and the console are not carried.
- A player who closes the window leaves: their units are destroyed. If the host leaves, the match ends for
  everyone.
- The match ends when only allies are left.

## If something goes wrong

Each machine writes to `./btm-net` (or `--net-out DIR`):

- `replays/match-<date>-slot<N>.btmrec`: the record of the match. `btm-netplay --game DIR --out DIR --replay FILE`
  plays it again with no network and checks it.
- `desync-<tick>-slot<N>/`: written when the machines stop agreeing on the match. The match stops. To find the
  cause, the people who work on btm need this directory and the record **from every machine**.

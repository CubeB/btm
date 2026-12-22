#!/usr/bin/env python3
"""scrollexport.py SCENARIO OUT: a recording in the form `scrollrun.js` reads (the camera part's input only).

The frames carry their inputs, events and the first 421228 bytes of the view (the header, the players and the units); a frame
whose view equals the one before has a view length of 0xffffffff, a frame with no view 0. The file also holds the made-up
game files the camera needs (the mission file with the start position the stored first `scroll` record gives, `sidedata.tdf`
and unit definitions whose commander types have the `Category` word `commander`), as JSON next to OUT.
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scrollcheck as sc  # noqa: E402


def main():
    name, out = sys.argv[1], sys.argv[2]
    hdr, frs = sc.frames(f"{sc.REC}/{name}/presentation.bin.xz")
    oscroll, _, _ = sc.read_ui(name)
    o = open(out, "wb")
    mp = hdr["map"].encode()
    o.write(struct.pack("<IIiiiiiI", hdr["seed"], hdr["itype"], hdr["from_save"], hdr["cam"][0], hdr["cam"][1],
                        hdr["difficulty"], hdr["side"], len(mp)) + mp)
    last = None
    cmd = {}
    maxdef = 1
    n = 0
    for f in frs:
        v = f["view"]
        if v is None:
            vl = 0
        elif v is last:
            vl = 0xffffffff
        else:
            vl = len(v)
        if v is not None and not cmd:
            info = sc.view_info(v)
            for p in range(10):
                mine = [u for u in info["units"] if u["owner"] == p]
                if mine:
                    cmd[info["players"][p]["side"]] = min(mine, key=lambda u: u["id"])["df"]
            maxdef = max([u["df"] for u in info["units"]] + [1])
        o.write(struct.pack("<IIIIIII", f["n"], f["tick"], f["steps"], f["match"], len(f["inputs"]), len(f["events"]), vl))
        for i in f["inputs"]:
            o.write(struct.pack("<iii", *i))
        for t, k, a in f["events"]:
            o.write(struct.pack("<iHH6i", t, k, 0, *a))
        if vl not in (0, 0xffffffff):
            o.write(v)
        if v is not None:
            last = v
        n += 1
    o.close()
    files = {}
    px, pz = (oscroll[0][1] + 256, oscroll[0][2] + 208) if oscroll else (0, 0)
    ota = "[GlobalHeader]\n{\n"
    k = 0
    for ty in ("Easy", "Medium", "Hard", "Network 1", "Network 2", "Network 3", "Network 4"):
        ota += f"[Schema {k}]\n{{\ntype={ty};\n[specials]\n{{\n"
        for j in range(10):
            ota += f"[special{j}]\n{{\nspecialwhat=StartPos{j + 1};\nXPos={px};\nZPos={pz};\n}}\n"
        ota += "}\n}\n"
        k += 1
    ota += "}\n"
    files["maps\\" + hdr["map"] + ".ota"] = ota
    side = ""
    for s, d in sorted(cmd.items()):
        side += f"[SIDE{s}]\n{{\ncommander=u{d:04d};\n}}\n"
    files["gamedata\\sidedata.tdf"] = side
    cmds = set(cmd.values())
    for d in range(1, maxdef + 1):
        files[f"units\\u{d:04d}.fbi"] = (
            "[UNITINFO]\n{\nversion=3;\ncopyright=Copyright 0000 Humongous Entertainment. All rights reserved.;\n"
            f"unitname=u{d:04d};\ncategory={'ARM COMMANDER NOWEAPON' if d in cmds else 'ARM LEVEL1'};\n}}\n")
    json.dump(files, open(out + ".json", "w"))


if __name__ == "__main__":
    main()

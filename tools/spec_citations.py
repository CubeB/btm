"""Citations in specs/ that leave the folder: btm is built from specs/ and the oracle kit each spec pins.

usage: spec_citations.py            fails on a citation that is not in the baseline, on a baseline entry that is gone, and
                                    on a kit citation that its spec's kit doesn't have
       spec_citations.py --update   drops the baseline entries that are gone
       spec_citations.py --report   counts the citations by target and by spec, pins and issues included

An implementer builds from a spec and the kit (mounted read-only at /data), so a spec cites the kit rather than copying it,
in one form: kit:<path> in backticks. The kit isn't in btm, but each kit's MANIFEST.json is, unchanged, as
kit/manifests/<interfaces-vNN>.json. A kit citation passes when its path is in the manifest of the spec's own pin, the
"Kit `interfaces-vNN`" line that opens section 8. A spec that cites the kit without that line fails, except
TEMPLATE.md, which checks against the newest manifest. A path names a file of the kit or a directory with files below it
(with or without a trailing /), and <...> or * stands for a run of characters within one path component, as in
<name>.txt. A pin with no manifest fails. Two slips fail too: kit:<path> outside backticks, and a ticked path that is
the tail of a kit file (fuel/metered.wat for reference/core/fuel/metered.wat), which names the file without its folder,
unless the same line cites the file with its folder.
A path inside a quotation ("...") is the kit's own words, quoted exactly, so it is checked as a kit citation.

Any other citation is a path under one of ROOTS, a .md file that is not in specs/, a .h or .json file, or a URL. A URL that
matches a pattern of the allow-list (a well-established standard) passes. The rest are gaps: either a kit file missing its
prefix or something outside both inputs. The baseline holds the gaps that were there when the check started; --update only
drops the ones that are gone, so a new gap gets in only by an edit of the baseline a reviewer sees.

Version pins (interfaces-v64) and issue references (ozgb/btm#25) are reported and never fail.
"""
import bisect
import collections
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPECS = os.path.join(ROOT, "specs")
MANIFESTS = os.path.join(ROOT, "kit", "manifests")
BASELINE = os.path.join(ROOT, "tools", "spec_citations_baseline.txt")
ALLOW = os.path.join(ROOT, "tools", "spec_citations_allow.txt")

ROOTS = ("docs", "interfaces", "data", "wasm", "runtime", "reference", "tests", "tools", "scenarios")
# gamedata/units.fbi and the like are files of the game, not documents: the lookbehind keeps a root from matching
# inside a longer word, and the colon keeps kit:docs/x.md from also reading as a bare path
PATH = re.compile(r"(?<![\w/.\\:-])(?:\.{1,2}/)*/?(?:%s)/[^\s`)\]'\",;]*" % "|".join(ROOTS))
TICKED = re.compile(r"`([^`\s]+)`")
KIT = "kit:"
UNTICKED = re.compile(r"(?<![\w`])kit:[^\s`)\]'\",;]+")
KIT_IN = re.compile(r"(?<!\w)kit:([^\s`)\]'\",;]+)")
# a code span may break across lines, but not across a blank line
CODE = re.compile(r"`(?:[^`\n]|\n(?![ \t]*\n))+`")
FENCE = re.compile(r"^\s*(```|~~~)")
MOUNT = "/data/"
# a quotation stops at a blank line, so a stray quote mark can't reach past its paragraph
QUOTE = re.compile(r'"(?:[^"\n]|\n(?![ \t]*\n))*"')
TEMPLATE = "specs/TEMPLATE.md"
URL = re.compile(r"https?://[^\s)`>\]]+")
PIN = re.compile(r"\b(?:interfaces|reference-traces)-v\d+\b")
OWN_PIN = re.compile(r"^Kit `(interfaces-v\d+)`", re.M)
SECTION_8 = re.compile(r"^## 8\.[^\n]*\n(.*?)(?=^## |\Z)", re.M | re.S)
ISSUE = re.compile(r"\b[\w.-]+/[\w.-]+#\d+\b")
FAILING = ("path", "doc", "url")
REPORTED = ("kit", "pin", "issue")
NAME = "name"


def clean(target):
    return target.rstrip(".,:;")


def kit_path(path):
    """A path quoted from the kit, as the kit names it: /data is where the kit is mounted."""
    path = re.sub(r"^(\.{1,2}/)+", "", path)
    return path[len(MOUNT):] if path.startswith(MOUNT) else path.lstrip("/")


def spans(text):
    """Where the text has code (spans, which may break across lines, and fenced blocks) and where it has quotations."""
    blank = lambda m: re.sub(r"[^\n]", " ", m.group(0))
    text = URL.sub(blank, text)
    fences, start, opened = [], 0, None
    for line in text.split("\n"):
        if FENCE.match(line):
            if opened is None:
                opened = start
            else:
                fences.append((opened, start + len(line)))
                opened = None
        start += len(line) + 1
    for a, b in fences:
        text = text[:a] + re.sub(r"[^\n]", " ", text[a:b]) + text[b:]
    code = fences + [m.span() for m in CODE.finditer(text)]
    prose = CODE.sub(blank, text)
    return code, [m.span() for m in QUOTE.finditer(prose)], prose


def citations(text, own_specs):
    """(line, kind, target) of every citation in a spec's text; own_specs is the set of .md names in specs/. A kit
    citation's target is its path, without the prefix."""
    starts = [0] + [m.end() for m in re.finditer("\n", text)]
    line_of = lambda at: bisect.bisect_right(starts, at)
    code, quoted, prose = spans(text)
    early = collections.defaultdict(list)
    for a, b in code:
        for m in KIT_IN.finditer(text, a, b):
            early[line_of(m.start())].append(("kit", m.group(1)))
    for m in UNTICKED.finditer(prose):
        early[line_of(m.start())].append(("unticked", m.group(0)))
    out = []
    for n, line in enumerate(text.split("\n"), 1):
        seen = set()

        def add(kind, target):
            target = clean(target)
            if target and (kind, target) not in seen:
                seen.add((kind, target))
                out.append((n, kind, target))

        for m in URL.finditer(line):
            add("url", m.group(0))
        bare = URL.sub(lambda m: " " * len(m.group(0)), line)
        for m in PATH.finditer(bare):
            inside = any(a <= starts[n - 1] + m.start() < b for a, b in quoted)
            add("kit", kit_path(m.group(0))) if inside else add("path", m.group(0))
        for kind, target in early[n]:
            add(kind, target)
        for m in TICKED.finditer(bare):
            t = clean(m.group(1))
            if t.startswith(KIT) or PATH.fullmatch(t) or "://" in t:
                continue
            name = t[len("specs/"):] if t.startswith("specs/") else t
            if t.endswith(".md"):
                if name not in own_specs:
                    add("doc", t)
            elif t.endswith((".h", ".json")):
                add("doc", t)
            else:
                t = re.sub(r"^(\.{1,2}/)+", "", t)
                if "/" in t.strip("/") and not t.endswith("/") and not t.startswith(("<", "*")):
                    add(NAME, t)
        for m in PIN.finditer(bare):
            add("pin", m.group(0))
        for m in ISSUE.finditer(bare):
            add("issue", m.group(0))
    return out


def own_pin(text):
    """The interfaces pin a spec is judged at, from the Kit line that opens its section 8, or None."""
    s = SECTION_8.search(text)
    m = s and OWN_PIN.search(s.group(1))
    return m.group(1) if m else None


def manifest_paths(manifest):
    """The file paths of a kit, from its MANIFEST.json."""
    files = manifest.get("files", manifest) if isinstance(manifest, dict) else manifest
    paths = set(files) if isinstance(files, dict) else {f["path"] if isinstance(f, dict) else f for f in files}
    # The manifest can't hold its own hash, so it never lists itself.
    return paths | {"MANIFEST.json"}


def manifests(where=None):
    """{pin: set of paths} of every manifest in kit/manifests/."""
    where = where or MANIFESTS
    out = {}
    if os.path.isdir(where):
        for f in os.listdir(where):
            if re.fullmatch(r"interfaces-v\d+\.json", f):
                with open(os.path.join(where, f), encoding="utf-8") as h:
                    out[f[:-len(".json")]] = manifest_paths(json.load(h))
    return out


def newest(kits):
    return max(kits, key=lambda p: int(p.rsplit("v", 1)[1])) if kits else None


def path_pattern(target):
    parts = re.split(r"(<[^>]*>|\*)", target.rstrip("/"))
    return "".join("[^/]+" if p.startswith(("<", "*")) else re.escape(p) for p in parts)


def in_kit(target, paths):
    """Whether the kit has the file, or the directory, a kit citation names."""
    pattern = re.compile(path_pattern(target) + "(/.*)?")
    return any(pattern.fullmatch(p) for p in paths)


def kit_folder(target, paths):
    """The kit folder whose file a ticked path names without that folder, or None."""
    pattern = re.compile("(.+/)" + path_pattern(target))
    return min((m.group(1) for m in map(pattern.fullmatch, paths) if m), default=None)


def scan(specs=None, allow=None):
    """Every citation of specs/: a list of (spec, line, kind, target), allowed URLs left out, and {spec: own pin}."""
    specs = specs or SPECS
    allow = [re.compile(p) for p in (read_lines(ALLOW) if allow is None else allow)]
    names = sorted(f for f in os.listdir(specs) if f.endswith(".md"))
    out, pins = [], {}
    for name in names:
        with open(os.path.join(specs, name), encoding="utf-8") as f:
            text = f.read()
        pins["specs/" + name] = own_pin(text)
        for line, kind, target in citations(text, set(names)):
            if kind == "url" and any(p.match(target) for p in allow):
                continue
            out.append(("specs/" + name, line, kind, target))
    return out, pins


def read_lines(path):
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return [l.rstrip("\n") for l in f if l.strip() and not l.startswith("#")]


def pairs(found):
    return sorted({f"{spec}\t{target}" for spec, _, kind, target in found if kind in FAILING})


def check(found, pins, baseline, kits):
    """The messages of a failed check, or none."""
    have, known = set(pairs(found)), set(baseline)
    where = os.path.relpath(MANIFESTS, ROOT)
    msgs = []
    for spec, pin in sorted(pins.items()):
        if pin and pin not in kits:
            msgs.append(f"{spec}: its kit {pin} has no manifest: add that kit's MANIFEST.json as {where}/{pin}.json")
    for spec in sorted({spec for spec, _, kind, _ in found if kind == "kit" and not pins.get(spec) and spec != TEMPLATE}):
        msgs.append(f"{spec}: cites the kit but no Kit line opens its section 8: add \"Kit `interfaces-vNN`\" there")
    cited = {(spec, line, target) for spec, line, kind, target in found if kind == "kit"}
    for spec, line, kind, target in found:
        pin = pins.get(spec) or (newest(kits) if spec == TEMPLATE else None)
        if kind == "unticked":
            msgs.append(f"{spec}:{line}: {target} is outside backticks: write it as `{target}`")
        elif kind == NAME:
            pin = pin or newest(kits)
            folder = pin in kits and not in_kit(target, kits[pin]) and kit_folder(target, kits[pin])
            if folder and (spec, line, folder + target) not in cited:
                msgs.append(f"{spec}:{line}: {target} names a file of the kit {pin} without its folder: cite it as kit:{folder}{target}")
        elif kind == "kit" and not pins.get(spec) and spec != TEMPLATE:
            continue
        elif kind == "kit":
            if pin is None:
                msgs.append(f"{spec}:{line}: kit:{target} has no kit to check against: {where}/ holds no manifest")
            elif pin in kits and not in_kit(target, kits[pin]):
                msgs.append(f"{spec}:{line}: kit:{target} is not in the kit {pin} ({where}/{pin}.json)")
        elif kind in FAILING and f"{spec}\t{target}" not in known:
            msgs.append(f"{spec}:{line}: {target} is outside specs/: cite a kit file as kit:<path>, state what it says in specs/, or allow a well-established standard in {os.path.relpath(ALLOW, ROOT)}")
    for gone in sorted(known - have):
        spec, target = gone.split("\t")
        msgs.append(f"{spec}: no longer cites {target}: run tools/spec_citations.py --update to shrink the baseline")
    return msgs


def report(found):
    by_target = collections.Counter((kind, target) for _, _, kind, target in found)
    by_spec = collections.Counter(spec for spec, _, kind, _ in found if kind in FAILING)
    lines = [f"{len(pairs(found))} (spec, target) pairs that leave specs/ and the kit, {len({t for k, t in by_target if k in FAILING})} distinct targets"]
    for kind in FAILING + REPORTED:
        rows = sorted(((n, t) for (k, t), n in by_target.items() if k == kind), reverse=True)
        lines.append(f"\n{kind}: {len(rows)} distinct")
        lines += [f"  {n:4} {t}" for n, t in rows]
    lines.append("\nlines with a failing citation, by spec:")
    lines += [f"  {n:4} {s}" for s, n in by_spec.most_common()]
    return "\n".join(lines)


def main(argv):
    found, pins = scan()
    if argv == ["--update"]:
        have = pairs(found)
        old = read_lines(BASELINE)
        new = sorted(set(old) & set(have)) if os.path.exists(BASELINE) else have
        with open(BASELINE, "w", encoding="utf-8") as f:
            f.write("# Citations in specs/ that leave the folder and the kit, as (spec, target): gaps to close. Written by tools/spec_citations.py --update.\n")
            f.writelines(p + "\n" for p in new)
        added = len(set(have) - set(new))
        print(f"baseline: {len(old)} -> {len(new)} pairs" + (f"; {added} new citations left out, see the check" if added else ""))
        return 0
    if argv == ["--report"]:
        print(report(found))
        return 0
    if argv:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    msgs = check(found, pins, read_lines(BASELINE), manifests())
    for m in msgs:
        print(m)
    if not msgs:
        kits = sum(kind == "kit" for _, _, kind, _ in found)
        print(f"spec citations: no new citation outside specs/ and the kit ({kits} kit citations checked, {len(read_lines(BASELINE))} known gaps)")
    return 1 if msgs else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

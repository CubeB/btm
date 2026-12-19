"""Citations in specs/ that leave the folder: a host and every module must be buildable from specs/ alone.

usage: spec_citations.py            fails on a citation that is not in the baseline, and on a baseline entry that is gone
       spec_citations.py --update   rewrites the baseline from the specs as they are
       spec_citations.py --report   counts the citations by target and by spec, pins and issues included

A citation is a path under one of ROOTS, a .md file that is not in specs/, a .h or .json file, or a URL. A URL that
matches a pattern of the allow-list (a well-established standard) passes. The baseline holds the citations that were
there when the check started, as gaps to close: --update only drops the ones that are gone, so a new gap gets in only by
an edit of the baseline a reviewer sees.

Three kinds are reported and never fail, because they say how a result is checked or where a spec came from, not what to
build: test material (recordings, vectors and frames under TEST_ROOTS, but not a .md file there, which states rules),
version pins (interfaces-v64) and issue references (ozgb/btm#25).
"""
import collections
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPECS = os.path.join(ROOT, "specs")
BASELINE = os.path.join(ROOT, "tools", "spec_citations_baseline.txt")
ALLOW = os.path.join(ROOT, "tools", "spec_citations_allow.txt")

ROOTS = ("docs", "interfaces", "data", "wasm", "runtime", "reference", "tests", "tools", "scenarios")
# gamedata/units.fbi and the like are files of the game, not documents: the lookbehind keeps a root from matching
# inside a longer word
PATH = re.compile(r"(?<![\w/.\\-])/?(?:%s)/[^\s`)\]'\",;]*" % "|".join(ROOTS))
TICKED = re.compile(r"`([^`\s]+)`")
URL = re.compile(r"https?://[^\s)`>\]]+")
PIN = re.compile(r"\b(?:interfaces|reference-traces)-v\d+\b")
ISSUE = re.compile(r"\b[\w.-]+/[\w.-]+#\d+\b")
TEST_ROOTS = ("reference/", "tests/", "runtime/vectors/")
FAILING = ("path", "doc", "url")
REPORTED = ("test", "pin", "issue")


def clean(target):
    return target.rstrip(".,:;")


def citations(text, own_specs):
    """(line, kind, target) of every citation in a spec's text; own_specs is the set of .md names in specs/."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        seen = set()

        def add(kind, target):
            target = clean(target)
            if target and (kind, target) not in seen:
                seen.add((kind, target))
                out.append((n, kind, target))

        for m in URL.finditer(line):
            add("url", m.group(0))
        bare = URL.sub(" ", line)
        for m in PATH.finditer(bare):
            t = clean(m.group(0)).lstrip("/")
            test = t.startswith(TEST_ROOTS) and not t.endswith(".md")
            add("test" if test else "path", m.group(0))
        for m in TICKED.finditer(bare):
            t = clean(m.group(1))
            if PATH.fullmatch(t) or "://" in t:
                continue
            name = t[len("specs/"):] if t.startswith("specs/") else t
            if t.endswith(".md") and name not in own_specs:
                add("doc", t)
            elif t.endswith((".h", ".json")):
                add("doc", t)
        for m in PIN.finditer(bare):
            add("pin", m.group(0))
        for m in ISSUE.finditer(bare):
            add("issue", m.group(0))
    return out


def read_lines(path):
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return [l.rstrip("\n") for l in f if l.strip() and not l.startswith("#")]


def scan(specs=None, allow=None):
    """Every citation of specs/: a list of (spec, line, kind, target), allowed URLs left out."""
    specs = specs or SPECS
    allow = [re.compile(p) for p in (read_lines(ALLOW) if allow is None else allow)]
    names = sorted(f for f in os.listdir(specs) if f.endswith(".md"))
    out = []
    for name in names:
        with open(os.path.join(specs, name), encoding="utf-8") as f:
            text = f.read()
        for line, kind, target in citations(text, set(names)):
            if kind == "url" and any(p.match(target) for p in allow):
                continue
            out.append(("specs/" + name, line, kind, target))
    return out


def pairs(found):
    return sorted({f"{spec}\t{target}" for spec, _, kind, target in found if kind in FAILING})


def check(found, baseline):
    """The messages of a failed check, or none."""
    have, known = set(pairs(found)), set(baseline)
    msgs = []
    for spec, line, kind, target in found:
        if kind in FAILING and f"{spec}\t{target}" not in known:
            msgs.append(f"{spec}:{line}: {target} is outside specs/: state what it says in specs/, or allow a well-established standard in {os.path.relpath(ALLOW, ROOT)}")
    for gone in sorted(known - have):
        spec, target = gone.split("\t")
        msgs.append(f"{spec}: no longer cites {target}: run tools/spec_citations.py --update to shrink the baseline")
    return msgs


def report(found):
    by_target = collections.Counter((kind, target) for _, _, kind, target in found)
    by_spec = collections.Counter(spec for spec, _, kind, _ in found if kind in FAILING)
    lines = [f"{len(pairs(found))} (spec, target) pairs that leave specs/, {len({t for k, t in by_target if k in FAILING})} distinct targets"]
    for kind in FAILING + REPORTED:
        rows = sorted(((n, t) for (k, t), n in by_target.items() if k == kind), reverse=True)
        lines.append(f"\n{kind}: {len(rows)} distinct")
        lines += [f"  {n:4} {t}" for n, t in rows]
    lines.append("\nlines with a failing citation, by spec:")
    lines += [f"  {n:4} {s}" for s, n in by_spec.most_common()]
    return "\n".join(lines)


def main(argv):
    found = scan()
    if argv == ["--update"]:
        have = pairs(found)
        old = read_lines(BASELINE)
        new = sorted(set(old) & set(have)) if os.path.exists(BASELINE) else have
        with open(BASELINE, "w", encoding="utf-8") as f:
            f.write("# Citations in specs/ that leave the folder, as (spec, target): gaps to close. Written by tools/spec_citations.py --update.\n")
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
    msgs = check(found, read_lines(BASELINE))
    for m in msgs:
        print(m)
    if not msgs:
        print(f"spec citations: no new citation outside specs/ ({len(read_lines(BASELINE))} known gaps)")
    return 1 if msgs else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

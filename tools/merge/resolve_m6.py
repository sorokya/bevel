#!/usr/bin/env python3
"""Resolve `git apply --3way` conflicts in docs/milestones/M6.md.

Both sides usually add a numbered `### N.` section before "Remaining M6 work".
This keeps ours, appends theirs renumbered after ours, and renumbers
"Remaining M6 work" to come last. Only the first heading of theirs is
renumbered: if theirs adds several sections, fix the later numbers by hand.

Usage: python3 tools/merge/resolve_m6.py docs/milestones/M6.md
"""
import re
import sys

CONFLICT = re.compile(r"<<<<<<< ours\n(.*?)\n=======\n(.*?)\n>>>>>>> theirs\n", re.S)


def remaining(lines):
    hits = [i for i, l in enumerate(lines) if l.startswith("### ") and "Remaining M6 work" in l]
    return hits[-1] if hits else None


def resolve(m):
    ours, theirs = m.group(1).split("\n"), m.group(2).split("\n")
    r = remaining(ours)
    if r is None:
        return m.group(1) + "\n\n" + m.group(2) + "\n"
    num = int(ours[r][4:].split(".")[0])
    q = remaining(theirs)
    if q is None:
        q = len(theirs)
    theirs[0] = re.sub(r"^### \d+\.", "### %d." % num, theirs[0])
    out = ours[:r] + theirs[:q] + ["### %d. Remaining M6 work" % (num + 1)] + ours[r + 1 :] + theirs[q + 1 :]
    return "\n".join(out) + "\n"


path = sys.argv[1]
text = CONFLICT.sub(resolve, open(path).read())
assert "<<<<<<<" not in text, "unresolved conflict left"
open(path, "w").write(text)

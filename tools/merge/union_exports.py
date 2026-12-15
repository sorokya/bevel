#!/usr/bin/env python3
"""Resolve `git apply --3way` conflicts in a `pub use … { a, b, … }` export list.

Replaces each conflict with the sorted union of the names on both sides.
Run `cargo fmt --all` afterwards.

Usage: python3 tools/merge/union_exports.py crates/bevel/src/lib.rs
"""
import re
import sys

CONFLICT = re.compile(r"<<<<<<< ours\n(.*?)\n=======\n(.*?)\n>>>>>>> theirs\n", re.S)


def union(m):
    names = set()
    for side in (m.group(1), m.group(2)):
        names |= {x.strip() for x in side.replace("\n", " ").split(",") if x.strip()}
    return "    " + ", ".join(sorted(names)) + ",\n"


path = sys.argv[1]
open(path, "w").write(CONFLICT.sub(union, open(path).read()))

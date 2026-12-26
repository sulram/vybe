#!/usr/bin/env python3
"""Writes the licences of what a program is made with, one text for them all.

    scripts/licences.py <crate folder> <out.txt> [cargo's feature flags...]

It takes the crates cargo links into the program on this machine and the
licence files each one ships. What a crate, or the program, carries that is
not a crate, it declares in its Cargo.toml, and the text enters too:

    [package.metadata.application]
    licences = [{ of = "The figures", file = "figures/LICENSE.md" }]

Where a crate offers a choice with MIT in it, MIT is the one taken. A
crate that ships no text is named with its authors over the text of the MIT
licence, and the program stops at one that has neither.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

folder, out, flags = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), sys.argv[3:]
MIT = Path(__file__).resolve().parent.parent / "LICENSE-MIT"


def cargo(*words):
    return subprocess.run(
        ["cargo", *words, *flags], cwd=folder, check=True, capture_output=True, text=True
    ).stdout


# What is linked: no build script's crate, no test's, no other system's.
linked = set()
for line in cargo("tree", "-e", "normal,no-proc-macro", "--prefix", "none").splitlines():
    if found := re.match(r"(\S+) v(\S+)", line):
        linked.add(found.groups())

LICENCE = re.compile(r"(licen[cs]e|copying|notice|copyright|ofl)", re.I)


def texts(package):
    """The licence files of a crate, by the choice its expression offers."""
    here = Path(package["manifest_path"]).parent
    files = [f for f in [*here.iterdir(), *here.glob("fonts/*")] if f.is_file()]
    files = [f for f in files if LICENCE.search(f.name) and f.suffix in ("", ".md", ".txt")]
    files += [f for f in here.glob("LICEN*/*") if f.is_file()]
    if " AND " not in (package["license"] or ""):
        mit = [f for f in files if "mit" in f.name.lower()]
        if mit:
            files = mit + [f for f in files if "notice" in f.name.lower()]
        files = [f for f in files if "gpl" not in f.name.lower()]
    return sorted(set(files))


carried = defaultdict(set)  # a text, and who comes under it
bare = []
for package in json.loads(cargo("metadata", "--format-version", "1"))["packages"]:
    if (package["name"], package["version"]) not in linked:
        continue
    here = Path(package["manifest_path"]).parent
    declared = ((package["metadata"] or {}).get("application") or {}).get("licences", [])
    for one in declared:
        carried[(here / one["file"]).read_text(errors="replace").strip()].add(one["of"])
    if here == folder:
        continue  # the program itself: its licence is its own to show
    name = f"{package['name']} {package['version']} ({package['license']})"
    found = texts(package)
    for file in found:
        carried[file.read_text(errors="replace").strip()].add(name)
    if not found and package["source"]:
        if "MIT" not in (package["license"] or ""):
            sys.exit(f"{name} ships no licence text: add it here by hand")
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in package["authors"])
        bare.append(f"{name}: {authors or 'its authors'}, {package['repository'] or 'crates.io'}")

line = "=" * 78
parts = ["The licences of what this program is made with.\n"]
for text, whose in sorted(carried.items(), key=lambda kv: min(kv[1], key=str.lower).lower()):
    parts.append(f"{line}\n" + "\n".join(sorted(whose, key=str.lower)) + f"\n{line}\n\n{text}\n")
if bare:
    mit = MIT.read_text()
    mit = mit[mit.index("Permission is hereby granted") :].strip()
    head = "Under the MIT licence, each with the copyright of its authors"
    whose = "\n".join(sorted(bare, key=str.lower))
    parts.append(f"{line}\n{head}\n{line}\n\n{whose}\n\n{mit}\n")
out.write_text("\n".join(parts))
print(f"{out}: {len(linked)} crates, {len(carried)} texts, {len(bare)} by their authors", file=sys.stderr)

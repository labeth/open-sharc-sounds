#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Every test and file that a verification criterion of the model names has to exist.

A criterion that names a test which was renamed or taken away reads like proof. Looked up are the names of
files and those with an underscore. A criterion that also names another repository is left out: what is there
cannot be seen from here."""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILE = re.compile(r"(?<![\w/.-])[\w./-]+\.(?:rs|py|ts|mjs|sh|txt|c|h|toml|yml|qnt)\b")
NAME = re.compile(r"\b[a-z0-9]+(?:_[a-z0-9]+)+\b")


# TRLC-LINKS: REQ-SND-420
def criteria(text):
    """(requirement, its verification criteria) of a file of the model."""
    for block in re.split(r"(?m)^(?=- id: )", text):
        number = re.match(r"- id: (REQ-\S+)", block)
        found = re.search(r"(?ms)^  verificationCriteria:(.*?)(?=^  \w|^#|\Z)", block)
        if number and found:
            yield number[1], " ".join(found[1].split())


# TRLC-LINKS: REQ-SND-420
def missing(criterion, files, words):
    """What the criterion names and is neither among the files nor among the words in them."""
    if re.search(r"open-(helixlt|sharc|sound)-", criterion):
        return []
    lost = [n for n in FILE.findall(criterion) if not any(f"/{f}".endswith(f"/{n}") for f in files)]
    return lost + [n for n in NAME.findall(criterion) if n not in words and not any(n in f for f in files)]


# TRLC-LINKS: REQ-SND-420
def listed():
    """The files of the repository (and sibling open-sound-studio, if checked out) but those of the model."""
    run = subprocess.run(["git", "-C", ROOT, "ls-files"], capture_output=True, text=True, check=True)
    files = [f for f in run.stdout.splitlines() if not f.startswith("model/") and (ROOT / f).is_file()]
    return files


# TRLC-LINKS: REQ-SND-420
def studio_listed():
    """Files of sibling open-sound-studio, prefixed with studio/ so model criteria keep checking them."""
    studio = ROOT.parent / "open-sound-studio"
    if not (studio / ".git").exists():
        return [], set()
    run = subprocess.run(["git", "-C", studio, "ls-files"], capture_output=True, text=True, check=True)
    raw = [f for f in run.stdout.splitlines() if (studio / f).is_file()]
    files = [f"studio/{f}" for f in raw]
    words = {w for f in raw for w in NAME.findall((studio / f).read_text(errors="ignore"))}
    return files, words


# TRLC-LINKS: REQ-SND-420
def main():
    files = listed()
    words = {w for f in files for w in NAME.findall((ROOT / f).read_text(errors="ignore"))}
    sfiles, swords = studio_listed()
    files = files + sfiles
    words |= swords
    found = [c for f in sorted((ROOT / "model").glob("*.yml")) for c in criteria(f.read_text())]
    lost = {number: names for number, text in found if (names := missing(text, files, words))}
    for number, names in lost.items():
        print(f"{number}: its criteria name what is not here: {', '.join(names)}")
    if not found:
        print("no criterion was found: has the form of the model changed?")
    return 1 if lost or not found else 0


if __name__ == "__main__":
    sys.exit(main())

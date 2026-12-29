# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Whether a job of the workflows calls every script and every Rust test of this repository (docs/ci.md)."""

import re
import subprocess
import unittest
from pathlib import Path

try:
    import yaml
except ModuleNotFoundError:
    yaml = None

ROOT = Path(__file__).resolve().parent.parent
# what a person runs, and why no job does
BY_HAND = {
    "crates/sound-bench/gpu/nam_reference.py": "makes reference data with a graphics card",
    "crates/sound-bench/gpu/train_nam_gpu.py": "trains the example models with a graphics card",
    "crates/sound-ref/tools/log_exp_fit.py": "found the numbers in fx.rs; the tests check these",
    "crates/sound-ref/tools/sin_fit.py": "found the numbers in synth.rs; the tests check these",
    "crates/sound-ref/tools/tanh_fit.py": "found the numbers in act.rs; the tests check these",
    "library/midi/test/for_page.py": "called by open-sound-studio (test/guitarnotes.test.ts)",
    "library/test/fx_breakages.py": "breaks the sounds on purpose, for hours, to test the tests",
}


# TRLC-LINKS: REQ-SND-050
def setUpModule():
    if yaml is None:
        raise RuntimeError("the Python module yaml is missing, with which this test reads the workflows: package python3-yaml")


# TRLC-LINKS: REQ-SND-050
def tracked(*patterns):
    command = ["git", "ls-files", "--", *patterns]
    run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True)
    return [f for f in run.stdout.splitlines() if (ROOT / f).is_file()]


# TRLC-LINKS: REQ-SND-050
def is_named(path, text):
    word = path.name if path.suffix != ".py" else path.stem
    return re.search(rf"(?<![\w-]){re.escape(word)}(?![\w-])", text)


# TRLC-LINKS: REQ-SND-050
def reached(texts, start):
    """The files of {name: text} that the text `start` names, directly or through another file of them. A Python
    file is also named by an import, without its ending."""
    todo, found = [start], set()
    while todo:
        text = todo.pop()
        named = {name for name in set(texts) - found if is_named(Path(name), text)}
        found |= named
        todo += [texts[name] for name in named]
    return found


# TRLC-LINKS: REQ-SND-050
def steps_that_test(workflows):
    """The working directory and the commands of every step that runs `cargo test`."""
    jobs = [job for text in workflows for job in yaml.safe_load(text)["jobs"].values()]
    steps = [step for job in jobs for step in job.get("steps", [])]
    return [(step.get("working-directory", ""), step["run"]) for step in steps if "cargo test" in step.get("run", "")]


# TRLC-LINKS: REQ-SND-050
def is_tested(workspace, steps):
    """Whether a step runs the tests of the workspace in this directory; `for` lists count as naming it."""
    where = f"{ROOT.name}/{workspace}".removesuffix("/.")
    for directory, run in steps:
        words = set(re.split(r"[\s;&()\"']+", run))
        if directory == where or (directory == ROOT.name and workspace in words):
            return True
    return False


class Reachable(unittest.TestCase):
    # TRLC-LINKS: REQ-SND-050
    def test_every_script_is_called_by_a_job(self):
        jobs = "\n".join((ROOT / f).read_text() for f in tracked(".github"))
        kinds = ("*.sh", "*.py", "*.rs", "*.mjs", "*.json", "*.toml")
        texts = {f: (ROOT / f).read_text() for f in tracked(*kinds)}
        del texts[f"scripts/{Path(__file__).name}"]  # it names the files that no job calls
        # the tests that unittest finds by itself, in the directories that a job names, and those that vitest finds
        found = [Path(f).stem for f in texts if Path(f).name.startswith("test_") and f.endswith(".py")]
        found += [Path(f).name for f in texts if f.endswith(".test.ts")]
        start = "\n".join([jobs, *found])
        scripts = {f for f in texts if f.endswith((".sh", ".py"))}
        missing = scripts - reached(texts, start)
        self.assertEqual(sorted(missing), sorted(BY_HAND))

    # TRLC-LINKS: REQ-SND-050
    def test_the_tests_of_every_rust_workspace_run_in_a_job(self):
        steps = steps_that_test([(ROOT / f).read_text() for f in tracked(".github/workflows")])
        spaces = {Path(f).parent for f in tracked("*Cargo.lock")}
        for space in sorted(spaces):
            inner = [s for s in spaces if s != space and space in s.parents]
            own = [f for f in tracked(f"{space}/*.rs") if not any(s in Path(f).parents for s in inner)]
            if any("#[test]" in (ROOT / f).read_text() for f in own):
                with self.subTest(str(space)):
                    self.assertTrue(is_tested(str(space), steps), "no job runs these tests")

    # TRLC-LINKS: REQ-SND-050
    def test_a_file_that_nobody_names_is_found(self):
        texts = {"a.sh": "python3 b.py", "b.py": "import c", "c.py": "", "lost.sh": "", "ab.sh": ""}
        self.assertEqual(reached(texts, "run: scripts/a.sh"), {"a.sh", "b.py", "c.py"})
        self.assertFalse(is_tested("host", [(ROOT.name, "cd policy && cargo test")]))
        self.assertTrue(is_tested("host", [(ROOT.name, "for x in policy host; do (cd $x && cargo test); done")]))


if __name__ == "__main__":
    unittest.main()

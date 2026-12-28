# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-POLICY
"""Tests of clean-run.sh on small repositories: python3 -m unittest discover scripts"""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).with_name("clean-run.sh")
CARGO = '[package]\nname = "p"\nversion = "0.1.0"\nedition = "2021"\n'
TEST = '#[test]\nfn t() {{\n    println!("{{}} for {name}", p::NAME);\n}}\n'
HOUR = 3600


class CleanRun(unittest.TestCase):

    # TRLC-LINKS: REQ-SND-089
    def setUp(self):
        box = tempfile.TemporaryDirectory()
        self.addCleanup(box.cleanup)
        self.box = Path(box.name).resolve()
        self.log, self.build, self.script = self.box / "log", self.box / "build", SCRIPT

    # TRLC-LINKS: REQ-SND-089
    def git(self, repo, *args):
        who = ("-c", "user.name=t", "-c", "user.email=t@users.noreply.github.com", "-c", "init.defaultBranch=main")
        done = subprocess.run(["git", "-C", repo, *who, *args], check=True, capture_output=True, text=True)
        return done.stdout.strip()

    # TRLC-LINKS: REQ-SND-089
    def repo(self, name):
        """A repository with one crate, whose test tells whose code it runs."""
        repo = self.box / name
        files = {"Cargo.toml": CARGO, "src/lib.rs": f'pub const NAME: &str = "code of {name}";\n',
                 "tests/t.rs": TEST.format(name=name), ".gitignore": "Cargo.lock\n"}
        for file, text in files.items():
            (repo / file).parent.mkdir(parents=True, exist_ok=True)
            (repo / file).write_text(text)
        self.git(repo, "init", "-q")
        self.git(repo, "add", ".")
        self.git(repo, "commit", "-qm", name)
        return repo

    # TRLC-LINKS: REQ-SND-089
    def ran(self, repo, *command, allow=()):
        """The exit status and the output of a run."""
        done = subprocess.run([self.script, *allow, self.build, self.log, *command], check=False,
                              cwd=repo, capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr

    # TRLC-LINKS: REQ-SND-089
    def refused(self, repo, why, allow=()):
        status, told = self.ran(repo, "echo", "ran", allow=allow)
        self.assertEqual((status, "ran\n" in told), (2, False), told)
        self.assertIn(why, told)

    # TRLC-LINKS: REQ-SND-089
    def source(self, name, repo):
        return f"{name}: {repo} {self.git(repo, 'rev-parse', 'HEAD')}"

    # TRLC-LINKS: REQ-SND-089
    def test_a_run_tells_what_it_ran_on(self):
        repo, beside = self.repo("open-a"), self.repo("open-b")
        for _ in range(2):  # a second step may use the directory of the first
            self.assertEqual(self.ran(repo, "sh", "-c", "echo in $CARGO_TARGET_DIR")[0], 0)
        told = self.log.read_text()
        for line in (self.source("checkout", repo), self.source("open-b", beside), f"in {self.box}/build",
                     f"passed {self.git(repo, 'rev-parse', 'HEAD')}"):
            self.assertIn(line + "\n", told)

    # TRLC-LINKS: REQ-SND-089
    def test_a_run_ends_as_it_began_when_somebody_replaces_the_script(self):
        repo, script = self.repo("open-a"), self.box / "clean-run.sh"
        self.script = shutil.copy(SCRIPT, script)
        lines = "echo changed\n" * 1000
        status, told = self.ran(repo, "sh", "-c", 'printf "%s" "$1" > "$2"', "sh", lines, script)
        self.assertEqual((status, script.read_text()), (0, lines), told)
        self.assertNotIn("changed\n", told)
        self.assertTrue(self.log.read_text().endswith(f"passed {self.git(repo, 'rev-parse', 'HEAD')}\n"))

    # TRLC-LINKS: REQ-SND-128
    def on_history(self, repo, first=None):
        """Gives the repository its history check, with this first commit or its own."""
        (repo / "scripts").mkdir()
        shutil.copy(SCRIPT.with_name("history-check.sh"), repo / "scripts")
        (repo / "scripts/first-commit").write_text((first or self.git(repo, "rev-parse", "HEAD")) + "\n")
        self.git(repo, "add", ".")
        self.git(repo, "commit", "-qm", "history")

    # TRLC-LINKS: REQ-SND-128
    def test_a_source_stands_on_its_own_history(self):
        repo, beside = self.repo("open-a"), self.repo("open-b")
        self.on_history(repo)
        self.assertEqual(self.ran(repo, "true")[0], 0)
        first = self.git(repo, "rev-parse", "HEAD~1")
        self.assertIn(f"checkout: history: 2 commits, all from {first}\n", self.log.read_text())
        self.on_history(beside, first)
        self.refused(repo, "open-b does not stand on its history: history: HEAD goes back to")

    # TRLC-LINKS: REQ-SND-128
    def test_a_history_without_a_named_beginning_is_told_and_one_without_its_check_is_refused(self):
        repo = self.repo("open-a")
        self.on_history(repo)
        self.git(repo, "mv", "scripts/first-commit", "scripts/first")
        self.git(repo, "commit", "-qm", "no beginning")
        self.assertEqual(self.ran(repo, "true")[0], 0)
        self.assertIn("checkout: history: not checked, no scripts/first-commit yet\n", self.log.read_text())
        self.git(repo, "mv", "scripts/first", "scripts/first-commit")
        self.git(repo, "rm", "-q", "scripts/history-check.sh")
        self.git(repo, "commit", "-qm", "no check")
        self.refused(repo, "checkout does not stand on its history")

    # TRLC-LINKS: REQ-SND-128
    def test_an_old_commit_that_is_brought_in_is_refused(self):
        repo, other = self.repo("open-a"), self.repo("other")
        self.on_history(repo)
        self.git(repo, "fetch", "-q", other, "main")
        self.git(repo, "merge", "-q", "--allow-unrelated-histories", "-X", "ours", "-m", "merge", "FETCH_HEAD")
        self.refused(repo, "checkout does not stand on its history: history: HEAD goes back to")

    # TRLC-LINKS: REQ-SND-128
    def test_a_commit_with_another_address_is_refused(self):
        repo = self.repo("open-a")
        self.on_history(repo)
        for role in ("AUTHOR", "COMMITTER"):
            with mock.patch.dict(os.environ, {f"GIT_{role}_EMAIL": "t@example.org"}):
                self.git(repo, "commit", "-q", "--allow-empty", "-m", role)
            self.refused(repo, "commits without a noreply address")
            self.git(repo, "reset", "-q", "--soft", "HEAD~1")

    # TRLC-LINKS: REQ-SND-128
    def test_a_merge_made_by_github_passes_and_a_wrong_address_is_mended_as_told(self):
        repo = self.repo("open-a")
        self.on_history(repo)
        with mock.patch.dict(os.environ, {"GIT_COMMITTER_EMAIL": "noreply@github.com"}):
            self.git(repo, "commit", "-q", "--allow-empty", "-m", "merge")
        self.assertEqual(self.ran(repo, "true")[0], 0)
        self.git(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        self.git(repo, "rm", "-q", "tests/t.rs")
        with mock.patch.dict(os.environ, {"GIT_AUTHOR_EMAIL": "t@example.org", "GIT_COMMITTER_EMAIL": "t@example.org"}):
            self.git(repo, "commit", "-q", "-m", "mine")
        _, told = self.ran(repo, "true")
        mend = next(line for line in told.splitlines() if "git rebase --exec" in line)
        mend = mend.replace("YOUR-NUMBER+YOUR-NAME", "1+t").replace("git config", "git config user.name t && git config")
        subprocess.run(["bash", "-c", mend], check=True, cwd=repo, capture_output=True)
        self.build = self.box / "build of the mended commit"
        self.assertEqual(self.ran(repo, "true")[0], 0)

    # TRLC-LINKS: REQ-SND-129
    def area(self):
        """A checkout whose neighbour is a link to one in another area, which has a link to a third."""
        for area in ("here", "there", "far"):
            (self.box / area).mkdir()
        repo, second, third = self.repo("here/open-a"), self.repo("there/open-b"), self.repo("far/open-c")
        (self.box / "here/open-b").symlink_to(second)
        (self.box / "there/open-c").symlink_to(third)
        return repo, second, third

    # TRLC-LINKS: REQ-SND-129
    def test_links_and_the_links_behind_them_are_named_at_both_ends(self):
        repo, second, third = self.area()
        self.git(second, "checkout", "-q", "--detach")
        self.assertEqual(self.ran(repo, "true")[0], 0)
        first, last = self.log.read_text().split("sources at the end:\n")
        for line in (self.source("checkout", repo), self.source("open-b", second), self.source("open-b>open-c", third)):
            self.assertIn(line + "\n", first)
            self.assertIn(line + "\n", last)

    # TRLC-LINKS: REQ-SND-129
    def test_a_link_to_a_checkout_in_work_is_refused(self):
        repo, second, third = self.area()
        for moving, name in ((second, "open-b"), (third, "open-b>open-c")):
            self.git(moving, "checkout", "-q", "-b", "other/x")
            self.refused(repo, f"{name} leads to {moving}, which is on the branch other/x")
            self.git(moving, "checkout", "-q", "main")
        self.assertEqual(self.ran(repo, "true")[0], 0)

    # TRLC-LINKS: REQ-SND-129
    def test_a_neighbour_that_is_no_link_may_have_a_branch(self):
        repo, beside = self.repo("open-a"), self.repo("open-b")
        self.git(beside, "checkout", "-q", "-b", "other/x")
        self.assertEqual(self.ran(repo, "true")[0], 0)

    # TRLC-LINKS: REQ-SND-129
    def test_a_commit_behind_a_link_that_moves_during_the_run_fails_it(self):
        repo, _, third = self.area()
        who = "-c user.name=t -c user.email=t@users.noreply.github.com"
        status, told = self.ran(repo, "sh", "-c", f"git -C {third} {who} commit -q --allow-empty -m next")
        self.assertEqual(status, 1)
        self.assertIn("changed during the run", told)

    # TRLC-LINKS: REQ-SND-089
    def test_a_failure_stays_a_failure(self):
        repo = self.repo("open-a")
        self.assertEqual(self.ran(repo, "false")[0], 1)
        self.assertIn("\nfailed ", self.log.read_text())

    # TRLC-LINKS: REQ-SND-089
    def test_a_checkout_with_changes_is_refused(self):
        repo = self.repo("open-a")
        (repo / "new").write_text("")
        self.refused(repo, "checkout holds changes")
        self.refused(repo, "the checkout itself", allow=("--allow", "checkout", "in work"))

    # TRLC-LINKS: REQ-SND-089
    def test_a_change_during_the_run_fails_it(self):
        repo = self.repo("open-a")
        status, told = self.ran(repo, "touch", "new")
        self.assertEqual(status, 1)
        self.assertIn("changed during the run", told)

    # TRLC-LINKS: REQ-SND-089
    def test_a_build_directory_of_something_else_is_refused(self):
        repo = self.repo("open-a")
        (self.box / "build").mkdir()
        self.refused(repo, "was not left by a run of")
        (self.box / "build").rmdir()
        self.assertEqual(self.ran(repo, "true")[0], 0)
        self.git(repo, "commit", "-q", "--allow-empty", "-m", "next")
        self.refused(repo, "was not left by a run of")

    # TRLC-LINKS: REQ-SND-089
    def test_another_neighbour_needs_another_directory(self):
        """Another commit of it, and the same commit at another place."""
        repo, beside = self.repo("open-a"), self.repo("open-b")
        self.git(self.box, "clone", "-q", beside, self.box / "copy")
        self.assertEqual(self.ran(repo, "true")[0], 0)
        self.git(beside, "commit", "-q", "--allow-empty", "-m", "next")
        self.refused(repo, "was not left by a run of")
        self.git(beside, "reset", "-q", "--hard", "HEAD~")
        self.assertEqual(self.ran(repo, "true")[0], 0)
        beside.rename(self.box / "away")
        beside.symlink_to(self.box / "copy")
        self.refused(repo, "was not left by a run of")

    # TRLC-LINKS: REQ-SND-089
    def test_a_neighbour_with_changes_needs_a_reason(self):
        repo, beside = self.repo("open-a"), self.repo("open-b")
        allow = ("--allow", "open-b", "its docs only")
        (beside / "new").write_text("1")
        self.refused(repo, "open-b holds changes")
        self.refused(repo, "open-b holds changes", allow=("--allow", "open-c", "its docs only"))
        self.assertEqual(self.ran(repo, "true", allow=allow)[0], 0)
        self.assertIn("allowed: changes in open-b: its docs only\n", self.log.read_text())
        (beside / "new").write_text("2")
        self.refused(repo, "was not left by a run of", allow=allow)

    # TRLC-LINKS: REQ-SND-089
    def test_a_neighbour_without_a_commit_stops_the_run(self):
        repo = self.repo("open-a")
        (self.box / "open-b").mkdir()
        status, told = self.ran(repo, "echo", "ran")
        self.assertNotEqual(status, 0)
        self.assertNotIn("ran\n", told)

    # TRLC-LINKS: REQ-SND-089
    def test_a_neighbour_that_moves_during_the_run_fails_it(self):
        repo, beside = self.repo("open-a"), self.repo("open-b")
        self.git(self.box, "clone", "-q", beside, self.box / "copy")
        link = f"mv {beside} {self.box}/away && ln -s {self.box}/copy {beside}"
        for move in (f"touch {beside}/new", f"git -C {beside} checkout -q --orphan next && git -C {beside} "
                     "-c user.name=t -c user.email=t@users.noreply.github.com commit -qm next", link):
            with self.subTest(move):
                self.build = self.box / str(abs(hash(move)))
                status, told = self.ran(repo, "sh", "-c", move)
                self.assertEqual(status, 1)
                self.assertIn("changed during the run", told)
            (beside / "new").unlink(missing_ok=True)

    # TRLC-LINKS: REQ-SND-089
    def test_the_code_of_another_checkout_does_not_run(self):
        """The second has older files, as an export has: with one directory for both, cargo ran the code of the first."""
        first, second = self.repo("open-a"), self.repo("open-b")
        old = (first / "src/lib.rs").stat().st_mtime - HOUR
        for file in second.rglob("*"):
            os.utime(file, (old, old))
        test = ("cargo", "test", "-q", "--offline", "--test", "t", "--", "--nocapture")
        self.assertIn("code of open-a for open-a", self.ran(first, *test)[1])
        self.refused(second, "was not left by a run of")
        self.build = self.box / "own"
        self.assertIn("code of open-b for open-b", self.ran(second, *test)[1])


if __name__ == "__main__":
    unittest.main()

"""The release job of .github/workflows/ci.yml: what starts it, and what its script does.

The script is taken out of the workflow and run by bash the way GitHub runs it, with stand-ins for
`gh` and `git`, so nothing here reaches GitHub or proves that GitHub does its part. It sits with the
site's tests because the site's download button is what a release changes.
Run with: python -m unittest discover -s tests/site -p "test_*.py"
"""

from __future__ import annotations

import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

WORKFLOW = Path(__file__).resolve().parents[2] / ".github" / "workflows" / "ci.yml"
VERSION = "9.8.7"
INSTALLER = f"lumap-Setup-{VERSION}.exe"
PORTABLE = f"lumap-{VERSION}-windows-x64.zip"

GH = """#!/bin/bash
echo "$*" >> "$CALLS"
if [ "$2" = view ]; then
  [ -n "$RELEASE_IS_DRAFT" ] || exit 1
  echo "$RELEASE_IS_DRAFT"
fi
"""
GIT = """#!/bin/bash
[ -z "$GIT_FAILS" ] || exit 128
printf '%s' "$TAG_TAKEN"
"""


def publish_job() -> str:
    """The text of the `publish` job, the last one or up to the next."""
    text = WORKFLOW.read_text(encoding="utf-8")
    return re.search(r"^  publish:\n((?:    .*\n|\s*\n)+)", text, re.MULTILINE).group(1)


def publish_script() -> str:
    """The shell of its only `run:`."""
    (script,) = re.findall(r"^        run: \|\n((?:          .*\n|\s*\n)+)", publish_job(), re.MULTILINE)
    return textwrap.dedent(script)


class WhatStartsIt(unittest.TestCase):
    def test_only_a_run_started_by_hand_on_main_with_a_version(self) -> None:
        (condition,) = re.findall(r"^    if: (.*)$", publish_job(), re.MULTILINE)
        self.assertEqual(
            condition.split(" && "),
            [
                "github.event_name == 'workflow_dispatch'",
                "github.ref == 'refs/heads/main'",
                "inputs.release_version != ''",
                "!github.event.repository.fork",
            ],
        )
        self.assertRegex(publish_job(), r"(?m)^    environment: release$")

    def test_every_check_still_comes_first(self) -> None:
        (needs,) = re.findall(r"^    needs: \[(.*)\]$", publish_job(), re.MULTILINE)
        self.assertEqual(
            set(needs.split(", ")),
            {"lint", "default-features", "deny", "test", "coverage", "msrv", "site", "build-windows"},
        )

    def test_the_typed_version_is_never_pasted_into_the_script(self) -> None:
        self.assertNotIn("${{", publish_script())
        self.assertIn("ASKED: ${{ inputs.release_version }}", publish_job())


@unittest.skipIf(os.name == "nt" or not shutil.which("sha256sum"), "needs bash and sha256sum, as on the runner")
class WhatItDoes(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "Cargo.toml").write_text(f'[workspace.package]\nversion = "{VERSION}"\n')
        self.dist = self.root / "dist"
        self.dist.mkdir()
        for name in (INSTALLER, PORTABLE):
            (self.dist / name).write_bytes(name.encode())
            digest = hashlib.sha256(name.encode()).hexdigest()
            (self.dist / f"{name}.sha256").write_text(f"{digest}  {name}\n")
        tools = self.root / "bin"
        tools.mkdir()
        for name, body in (("gh", GH), ("git", GIT)):
            (tools / name).write_text(body)
            (tools / name).chmod(0o755)
        self.calls = self.root / "calls"

    def publish(self, asked: str = VERSION, **stand_ins: str) -> tuple[int, str, list[str]]:
        """Runs the script: its exit code, what it printed, and the `gh release create` calls."""
        env = {
            "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}",
            "CALLS": str(self.calls),
            "ASKED": asked,
            "GITHUB_REPOSITORY": "somebody/lumap",
            "GITHUB_SHA": "abc123",
            "GITHUB_STEP_SUMMARY": str(self.root / "summary"),
            **stand_ins,
        }
        done = subprocess.run(
            ["bash", "-e", "-c", publish_script()], cwd=self.root, env=env, capture_output=True, text=True, check=False
        )
        calls = self.calls.read_text().splitlines() if self.calls.exists() else []
        return done.returncode, done.stdout + done.stderr, [c for c in calls if c.startswith("release create")]

    def assert_refused(self, why: str, asked: str = VERSION, **stand_ins: str) -> None:
        code, said, created = self.publish(asked, **stand_ins)
        self.assertNotEqual(code, 0, said)
        self.assertIn(why, said)
        self.assertEqual(created, [])

    def test_the_right_version_goes_out_once_with_its_five_files(self) -> None:
        code, said, created = self.publish()
        self.assertEqual(code, 0, said)
        (call,) = created
        files = call.split(" --repo ")[0].split()[3:]
        self.assertEqual(
            sorted(files),
            sorted([INSTALLER, f"{INSTALLER}.sha256", "lumap-Setup.exe", PORTABLE, f"{PORTABLE}.sha256"]),
        )
        self.assertIn(f"release create v{VERSION} ", call)
        self.assertIn("--target abc123 ", call)

    def test_any_other_version_is_refused_and_never_run(self) -> None:
        for asked in ("9.8.8", f"v{VERSION}", f"{VERSION} ", '"; touch pwned; "', "$(touch pwned)", "`touch pwned`"):
            with self.subTest(asked=asked):
                self.assert_refused("not the one in Cargo.toml", asked)
        self.assertEqual(list(self.root.rglob("pwned")), [])

    def test_a_version_already_released_is_refused(self) -> None:
        self.assert_refused("already released", RELEASE_IS_DRAFT="false")

    def test_a_draft_left_by_a_run_that_died_is_named_as_one(self) -> None:
        self.assert_refused("delete the draft", RELEASE_IS_DRAFT="true")

    def test_a_tag_that_is_taken_or_cannot_be_looked_up_is_refused(self) -> None:
        self.assert_refused("already exists", TAG_TAKEN=f"def456\trefs/tags/v{VERSION}")
        self.assert_refused("", GIT_FAILS="1")

    def test_a_file_that_does_not_match_its_checksum_is_refused(self) -> None:
        for name in (INSTALLER, PORTABLE):
            with self.subTest(name=name):
                good = (self.dist / name).read_bytes()
                (self.dist / name).write_bytes(b"changed")
                self.assert_refused("FAILED")
                (self.dist / name).write_bytes(good)


if __name__ == "__main__":
    unittest.main()

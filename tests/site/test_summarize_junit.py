"""Unit tests for scripts/summarize_junit.py."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "summarize_junit.py"


def load_module():
    spec = importlib.util.spec_from_file_location("summarize_junit", SCRIPT)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


SAMPLE_XML = """<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run">
  <testsuite name="lumap-core">
    <testcase name="fast_pass" time="0.12" />
    <testcase name="slow_pass" time="12.345" />
    <testcase name="bad_time" time="nope" />
    <testcase name="zero_time" time="0" />
    <testcase name="timeout_case" time="60.0">
      <failure type="test timeout" message="timed out" />
    </testcase>
    <testcase name="fail_with_type" time="2.5">
      <failure type="assertion">boom</failure>
    </testcase>
  </testsuite>
  <testsuite name="">
    <testcase name="err_no_type" time="4.2">
      <error />
    </testcase>
    <testcase name="sixth_slowest" time="0.5" />
    <testcase name="med_slow" time="3.1" />
  </testsuite>
</testsuites>
"""


class SummarizeJUnitTests(unittest.TestCase):
    def test_summarizes_timeouts_failures_and_top_5_slowest(self) -> None:
        mod = load_module()
        with tempfile.TemporaryDirectory() as tmp:
            junit = Path(tmp) / "junit.xml"
            junit.write_text(SAMPLE_XML, encoding="utf-8")
            out = mod.summarize(junit, "ubuntu-latest")

        self.assertIn("### Timed-out tests (ubuntu-latest: 1)", out)
        self.assertIn("- `lumap-core :: timeout_case` (`test timeout`)", out)
        self.assertIn("### Failing tests (ubuntu-latest: 2)", out)
        self.assertIn("- `err_no_type`\n", out)
        self.assertIn("- `lumap-core :: fail_with_type` (`assertion`)", out)
        self.assertIn("### Top 5 slowest tests (ubuntu-latest)", out)
        slowest_lines = [line for line in out.splitlines() if line.startswith("- ") and "s - `" in line]
        self.assertEqual(len(slowest_lines), 5)
        self.assertTrue(slowest_lines[0].startswith("- 60.00s - `lumap-core :: timeout_case`"))
        self.assertTrue(slowest_lines[1].startswith("- 12.35s - `lumap-core :: slow_pass`"))
        self.assertTrue(slowest_lines[2].startswith("- 4.20s - `err_no_type`"))
        self.assertTrue(slowest_lines[3].startswith("- 3.10s - `med_slow`"))
        self.assertTrue(slowest_lines[4].startswith("- 2.50s - `lumap-core :: fail_with_type`"))
        self.assertNotIn("bad_time", out)
        self.assertNotIn("zero_time", out)
        self.assertNotIn("sixth_slowest", out)

    def test_single_testsuite_root_and_empty_suite(self) -> None:
        mod = load_module()
        with tempfile.TemporaryDirectory() as tmp:
            single = Path(tmp) / "single.xml"
            single.write_text(
                '<testsuite name="s"><testcase name="t" time="1.5"/></testsuite>',
                encoding="utf-8",
            )
            self.assertIn("- 1.50s - `s :: t`", mod.summarize(single, "demo"))

            empty = Path(tmp) / "empty.xml"
            empty.write_text('<testsuites></testsuites>', encoding="utf-8")
            self.assertEqual(mod.summarize(empty, "demo"), "")

    def test_cli_exit_codes(self) -> None:
        mod = load_module()
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertEqual(mod.main(["only-one-arg"]), 2)

        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / "missing.xml"
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(mod.main([str(missing), "ci"]), 1)

            bad = Path(tmp) / "bad.xml"
            bad.write_text("<not-xml", encoding="utf-8")
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(mod.main([str(bad), "ci"]), 1)

            good = Path(tmp) / "good.xml"
            good.write_text(SAMPLE_XML, encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(mod.main([str(good), "coverage"]), 0)
            self.assertIn("### Timed-out tests (coverage: 1)", out.getvalue())


if __name__ == "__main__":
    unittest.main()

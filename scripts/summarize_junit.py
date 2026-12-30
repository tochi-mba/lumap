#!/usr/bin/env python3
"""Summarize timed-out, failing, and slowest tests from a nextest JUnit XML report."""

from __future__ import annotations

import sys
import xml.etree.ElementTree as ET
from pathlib import Path


def summarize(junit_path: Path, label: str, top_n: int = 5) -> str:
    """Parse ``junit_path`` and return a Markdown summary for step summaries."""
    root = ET.parse(junit_path).getroot()
    suites = [root] if root.tag == "testsuite" else list(root.iter("testsuite"))

    fails: list[tuple[str, str]] = []
    timed_out: list[tuple[str, str]] = []
    durations: list[tuple[float, str]] = []

    for suite in suites:
        sname = suite.attrib.get("name", "")
        for case in suite.findall("testcase"):
            cname = case.attrib.get("name", "")
            case_label = f"{sname} :: {cname}" if sname else cname
            try:
                elapsed = float(case.attrib.get("time", "0") or "0")
            except ValueError:
                elapsed = 0.0
            if elapsed > 0:
                durations.append((elapsed, case_label))
            bad = case.find("failure")
            if bad is None:
                bad = case.find("error")
            if bad is not None:
                btype = (bad.attrib.get("type") or "").strip()
                if "timeout" in btype.lower():
                    timed_out.append((case_label, btype))
                else:
                    fails.append((case_label, btype))

    sections: list[str] = []
    if timed_out:
        lines = [f"### Timed-out tests ({label}: {len(timed_out)})", ""]
        for case_label, btype in sorted(timed_out):
            lines.append(f"- `{case_label}` (`{btype}`)")
        sections.append("\n".join(lines))
    if fails:
        lines = [f"### Failing tests ({label}: {len(fails)})", ""]
        for case_label, btype in sorted(fails):
            tag = f" (`{btype}`)" if btype else ""
            lines.append(f"- `{case_label}`{tag}")
        sections.append("\n".join(lines))
    top = sorted(durations, key=lambda item: item[0], reverse=True)[:top_n]
    if top:
        lines = [f"### Top {top_n} slowest tests ({label})", ""]
        for elapsed, case_label in top:
            lines.append(f"- {elapsed:.2f}s - `{case_label}`")
        sections.append("\n".join(lines))
    return ("\n\n".join(sections) + "\n") if sections else ""


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if len(args) != 2:
        print("usage: summarize_junit.py <junit_path> <label>", file=sys.stderr)
        return 2
    junit_path = Path(args[0])
    label = args[1]
    if not junit_path.is_file():
        print(f"error: JUnit report not found: {junit_path}", file=sys.stderr)
        return 1
    try:
        output = summarize(junit_path, label)
    except (ET.ParseError, OSError) as exc:
        print(f"error: failed to parse JUnit report '{junit_path}': {exc}", file=sys.stderr)
        return 1
    if output:
        sys.stdout.write(output)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Join sharded cargo-nextest JUnit XML reports and verify exact shard coverage."""

from __future__ import annotations

import argparse
import sys
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path


def parse_expected_list(path: Path) -> set[str]:
    """Parse `cargo nextest list` plain text output (`suite:` headers + test names)."""
    expected: set[str] = set()
    suite = ""
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.endswith(":"):
            suite = line[:-1].strip()
            continue
        expected.add(f"{suite} {line}" if suite else line)
    return expected


def test_key(suite_name: str, case_name: str) -> str:
    """Canonical test identifier matching across shards."""
    return f"{suite_name} :: {case_name}" if suite_name else case_name


def normalize_for_list(suite_name: str, case_name: str) -> str:
    """Normalize a JUnit testcase name for comparison with `cargo nextest list`."""
    return f"{suite_name} {case_name}".strip()


def load_shards(
    paths: list[Path],
) -> tuple[ET.Element, list[str], list[str], list[str], list[tuple[str, str]]]:
    """Load and merge testsuite elements from all shard JUnit XML files."""
    merged = ET.Element("testsuites")
    seen_keys: list[str] = []
    seen_pairs: list[tuple[str, str]] = []
    failures: list[str] = []
    skipped: list[str] = []

    for path in paths:
        try:
            root = ET.parse(path).getroot()
        except (ET.ParseError, OSError) as exc:
            raise ValueError(f"failed to read shard JUnit XML '{path}': {exc}") from exc
        suites = [root] if root.tag == "testsuite" else list(root.findall("testsuite"))
        for suite in suites:
            sname = suite.attrib.get("name", "")
            for case in suite.findall("testcase"):
                cname = case.attrib.get("name", "")
                key = test_key(sname, cname)
                seen_keys.append(key)
                seen_pairs.append((sname, cname))
                if case.find("failure") is not None or case.find("error") is not None:
                    failures.append(key)
                elif case.find("skipped") is not None:
                    skipped.append(key)
            merged.append(suite)

    merged.attrib["tests"] = str(len(seen_keys))
    merged.attrib["failures"] = str(len(failures))
    merged.attrib["skipped"] = str(len(skipped))
    return merged, seen_keys, failures, skipped, seen_pairs


def check_completeness(
    seen_keys: list[str],
    seen_pairs: list[tuple[str, str]],
    expected_path: Path | None,
) -> tuple[list[str], list[str]]:
    """Return `(duplicates, missing)` relative to optional expected list."""
    counts = Counter(seen_keys)
    duplicates = sorted(k for k, n in counts.items() if n > 1)
    if expected_path is None:
        return duplicates, []

    expected = parse_expected_list(expected_path)
    seen_norm = {normalize_for_list(s, c) for s, c in seen_pairs}
    missing = sorted(
        item
        for item in expected
        if item not in seen_norm and item not in seen_keys
    )
    return duplicates, missing


def format_summary(
    label: str,
    total: int,
    failures: list[str],
    skipped: list[str],
    duplicates: list[str],
    missing: list[str],
) -> str:
    """Format a concise Markdown summary suitable for `$GITHUB_STEP_SUMMARY`."""
    lines = [f"### Sharded test summary ({label}): {total} tests"]
    if skipped:
        lines.append(f"\nSkipped tests: {len(skipped)}")
    if failures:
        lines.append(f"\nFailing tests ({len(failures)}):")
        lines.extend(f"- `{item}`" for item in sorted(failures))
    if duplicates:
        lines.append(f"\nDuplicate tests ({len(duplicates)}):")
        lines.extend(f"- `{item}`" for item in duplicates)
    if missing:
        lines.append(f"\nMissing tests ({len(missing)}):")
        lines.extend(f"- `{item}`" for item in missing)
    if not failures and not duplicates and not missing:
        lines.append("\nAll shards passed with zero duplicates and zero missing tests.")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inputs", nargs="+", type=Path, required=True, help="Shard JUnit XML paths.")
    parser.add_argument("--output", type=Path, required=True, help="Path for merged JUnit XML.")
    parser.add_argument("--label", default="ci", help="Label for summary output.")
    parser.add_argument(
        "--expected-list",
        type=Path,
        default=None,
        help="Optional `cargo nextest list` output file to verify completeness.",
    )
    parser.add_argument(
        "--summary",
        type=Path,
        default=None,
        help="Optional path to append Markdown summary (e.g. $GITHUB_STEP_SUMMARY).",
    )
    args = parser.parse_args(argv)

    missing_files = [str(p) for p in args.inputs if not p.is_file()]
    if missing_files:
        print(f"error: missing shard JUnit file(s): {', '.join(missing_files)}", file=sys.stderr)
        return 1

    try:
        merged, seen_keys, failures, skipped, seen_pairs = load_shards(args.inputs)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    duplicates, missing = check_completeness(seen_keys, seen_pairs, args.expected_list)

    args.output.parent.mkdir(parents=True, exist_ok=True)
    ET.ElementTree(merged).write(args.output, encoding="utf-8", xml_declaration=True)

    summary = format_summary(args.label, len(seen_keys), failures, skipped, duplicates, missing)
    print(summary, end="")
    if args.summary is not None:
        args.summary.parent.mkdir(parents=True, exist_ok=True)
        with args.summary.open("a", encoding="utf-8") as fh:
            fh.write(summary)

    return 1 if (failures or duplicates or missing) else 0


if __name__ == "__main__":
    raise SystemExit(main())

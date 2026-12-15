"""The site's text colours against the backgrounds they sit on, measured as WCAG contrast.

The palette lives in the `:root` of site/styles.css; every pair the stylesheet uses for text must
reach 4.5 to 1 (AA for body text, which also covers the 11 px captions and eyebrows). Run with:
python -m unittest discover -s tests/site -p "test_*.py"
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

STYLES = Path(__file__).resolve().parents[2] / "site" / "styles.css"

BACKGROUNDS = ("ink", "panel", "raised")
"""The surfaces text is set on: the page, cards and panels, and raised controls, code and the box over a term."""

PAIRS = [(text, ground) for text in ("text", "muted", "signal", "live") for ground in BACKGROUNDS] + [
    ("ink", "signal"),  # the label on the signal-coloured button, the skip link and GitHub
]
"""Every text colour on every surface, and the dark label on the signal button."""


def palette(css: str) -> dict[str, str]:
    root = re.search(r":root\s*\{(.*?)\}", css, re.DOTALL)
    assert root, "styles.css has no :root block"
    return dict(re.findall(r"--([a-z-]+):\s*(#[0-9A-Fa-f]{6})\s*;", root.group(1)))


def luminance(colour: str) -> float:
    channels = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def contrast(a: str, b: str) -> float:
    light, dark = sorted((luminance(a), luminance(b)), reverse=True)
    return (light + 0.05) / (dark + 0.05)


class ContrastTests(unittest.TestCase):
    def test_the_measure_matches_known_values(self) -> None:
        self.assertAlmostEqual(21.0, contrast("#FFFFFF", "#000000"), places=3)
        self.assertAlmostEqual(1.0, contrast("#777777", "#777777"), places=3)

    def test_every_text_colour_reads_on_every_surface(self) -> None:
        colours = palette(STYLES.read_text(encoding="utf-8"))
        for text, ground in PAIRS:
            with self.subTest(text=text, ground=ground):
                ratio = contrast(colours[text], colours[ground])
                self.assertGreaterEqual(ratio, 4.5, f"--{text} on --{ground} is {ratio:.2f} to 1")


if __name__ == "__main__":
    unittest.main()

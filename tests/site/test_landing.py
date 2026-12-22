"""The words and the order of the landing page, site/index.html: a newcomer reads it first.

Everything above the developers' band is for somebody who has never heard of projection mapping, so
the words of the code stay below it. Run with: python -m unittest discover -s tests/site -p "test_*.py"
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

SITE = Path(__file__).resolve().parents[2] / "site"
GUIDE = SITE.parent / "docs" / "get-started" / "first-light.md"

CODE_WORDS = (
    "homography", "bicubic", "bezier", "linear-light", "SafeMap", "source_quad", "room_view", "HID", "wgpu",
    "oracle", "REST", "SDK", "GPU", "CPU", "OSC", "MIDI", "Spout", "Unity", "API", "cargo", "toml",
)
"""Words of the code and of developers. Whole words, in capitals as written here where they are short."""

LINKED = ("how", "features", "looks", "build", "control", "install", "faq", "docs")
"""Places other pages, the README and old links point at."""


def words(html: str) -> str:
    """What a reader sees or hears of `html`: its text, alt texts and labels."""
    spoken = " ".join(re.findall(r'\b(?:alt|aria-label)="([^"]*)"', html))
    return re.sub(r"<[^>]+>", " ", html) + " " + spoken


class LandingTests(unittest.TestCase):
    def setUp(self) -> None:
        self.html = (SITE / "index.html").read_text(encoding="utf-8")
        body = self.html[self.html.index("<body>") :]
        self.newcomers, developers = body.split('id="build"')
        self.assertIn("For developers", developers)

    def test_no_word_of_the_code_stands_above_the_developers_band(self) -> None:
        text = words(self.newcomers)
        for word in CODE_WORDS:
            with self.subTest(word=word):
                flags = 0 if word.isupper() else re.IGNORECASE
                self.assertIsNone(re.search(rf"\b{re.escape(word)}\b", text, flags))

    def test_a_search_result_says_what_lumap_does_in_plain_words(self) -> None:
        found = re.search(r'<meta name="description" content="([^"]*)">', self.html)
        assert found
        self.assertLessEqual(len(found.group(1)), 180)
        self.assertIn("projector", found.group(1))
        for word in CODE_WORDS:
            self.assertNotIn(word.lower(), found.group(1).lower().split())

    def test_the_menu_is_five_places_and_ends_with_the_download(self) -> None:
        menu = self.html[self.html.index("<nav ") : self.html.index("</nav>")]
        self.assertEqual(["Features", "Looks", "Docs", "Developers", "Download"], re.findall(r">([^<]+)</a>", menu))

    def test_the_places_others_link_to_are_still_there(self) -> None:
        for place in LINKED:
            with self.subTest(place=place):
                self.assertIn(f'id="{place}"', self.html)

    def test_the_download_hooks_of_the_script_are_there(self) -> None:
        for hook in ('id="download"', 'id="download-meta"', 'id="unsupported"', "data-latest-installer"):
            with self.subTest(hook=hook):
                self.assertIn(hook, self.newcomers)

    def test_a_new_person_is_sent_to_light_up_my_wall_before_anything_else(self) -> None:
        hero = self.newcomers[: self.newcomers.index("</section>")]
        start = hero[hero.index("New here?") : hero.index('class="hero-actions"')]
        self.assertIn("Light up my wall", start)
        self.assertIn('href="docs/get-started/first-light.html"', start)
        self.assertTrue((SITE / "docs" / "get-started" / "first-light.html").is_file())
        readme = (SITE.parent / "README.md").read_text(encoding="utf-8")
        top = readme[: readme.index("\n## ")]
        self.assertIn("press **Light up my wall**", top)
        self.assertIn("](docs/get-started/first-light.md)", top)

    def test_the_way_past_the_windows_warning_is_the_same_here_and_in_the_guide(self) -> None:
        note = self.newcomers[self.newcomers.index('<p class="install-note">') :]
        guide = GUIDE.read_text(encoding="utf-8")
        steps = ['"Windows protected your PC"', '"Don\'t run"', '"More info"', '"Run anyway"']
        for page, text in (("site", note), ("guide", guide[guide.index("### When Windows stops it") :])):
            with self.subTest(page=page):
                self.assertEqual(steps, re.findall("|".join(steps), text)[: len(steps)])
        self.assertIn('href="docs/get-started/first-light.html#install-lumap"', note)
        self.assertIn("Get-FileHash", guide)
        self.assertIn(".exe.sha256", guide)

    def test_the_pictures_are_lighter_than_the_old_page(self) -> None:
        names = set(re.findall(r'<img src="([^"]+)"', self.html))
        weight = sum((SITE / name).stat().st_size for name in names)
        self.assertLess(weight, 700_000, "the page of 2026-12-14 had 1.8 MB of pictures")


if __name__ == "__main__":
    unittest.main()

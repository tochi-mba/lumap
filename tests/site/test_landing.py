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


GUIDE = SITE.parent / "docs" / "get-started" / "first-light.md"
COMMAND = r'Get-FileHash "$HOME\Downloads\lumap-Setup*.exe" | Format-List'


class WindowsWarningTests(unittest.TestCase):
    """The box Windows shows before an unsigned installer: the words on it, in the order they come."""

    def setUp(self) -> None:
        self.html = (SITE / "index.html").read_text(encoding="utf-8")
        self.hero = self.html[self.html.index('id="top"') : self.html.index("</section>")]
        self.block = self.html[self.html.index('id="windows-warning"') : self.html.index('class="install-note"')]
        self.guide = " ".join(GUIDE.read_text(encoding="utf-8").split())

    def test_the_way_past_the_box_stands_under_the_first_download_button(self) -> None:
        after = self.hero[self.hero.index('id="download"') :]
        self.assertLess(after.index('"More info"'), after.index('"Run anyway"'))
        self.assertIn('href="#windows-warning"', after)

    def test_the_words_on_the_box_are_told_in_the_order_they_come(self) -> None:
        for text in (re.sub(r"<[^>]+>", " ", self.block), self.guide[self.guide.index("## Install lumap") :]):
            at = [text.index(f'"{said}"') for said in ("Windows protected your PC", "Don't run", "More info", "Unknown publisher", "Run anyway")]
            self.assertEqual(sorted(at), at)

    def test_the_reason_is_told_plainly_and_the_same_in_the_guide(self) -> None:
        reason = re.search(r"The box means that Windows .*? lumap does not pay for one\.", self.block)
        assert reason
        self.assertIn("the installer is not signed", reason.group(0))
        self.assertIn(reason.group(0), self.guide)

    def test_each_picture_says_what_to_click_and_is_the_one_in_the_guide(self) -> None:
        pictures = re.findall(r'<img src="images/([^"]+)"[^>]* alt="([^"]*)"', self.block)
        self.assertEqual(2, len(pictures))
        for (name, alt), button in zip(pictures, ("More info", "Run anyway")):
            with self.subTest(picture=name):
                self.assertRegex(alt, rf"{button}[^.]* marked: click there")
                self.assertIn(f"![{alt}](../images/{name})", self.guide)
                self.assertEqual((SITE / "images" / name).read_bytes(), (GUIDE.parents[1] / "images" / name).read_bytes())

    def test_the_command_shown_is_the_one_copied_and_the_one_in_the_guide(self) -> None:
        self.assertIn(f"<code>{COMMAND}</code>", self.block)
        self.assertIn('data-copy="' + COMMAND.replace('"', "&quot;") + '"', self.block)
        self.assertIn(COMMAND, self.guide)

    def test_the_page_claims_no_more_than_it_can_and_turns_nothing_off(self) -> None:
        page = " ".join(re.sub(r"<[^>]+>", " ", self.block).split())
        for text in (page, self.guide[self.guide.index("## Install lumap") : self.guide.index("## Before you start")]):
            self.assertIn("This does not prove who made it", text)
            self.assertIn("Leave Smart App Control on", text)
            self.assertIn("Ask them, and do not try to get round it.", text)
            self.assertIn('"Keep", "Show more" and "Keep anyway"', text)
            self.assertNotRegex(text, r"(?i)\b(safe|real one|turn (it |smart app control |smartscreen )?off|disable)\b")

    def test_the_fingerprint_file_is_named_as_the_installer_script_names_it(self) -> None:
        script = (SITE.parent / "installer" / "build.ps1").read_text(encoding="utf-8")
        self.assertIn('"$file.sha256"', script)
        self.assertIn('"lumap-Setup-$Version.exe"', script)
        self.assertIn("<code>.exe.sha256</code>", self.block)


if __name__ == "__main__":
    unittest.main()

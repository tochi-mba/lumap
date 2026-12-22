"""Tests for scripts/check_site.py. Run with: python -m unittest discover -s tests/site -p "test_*.py"."""

from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))

import check_site  # noqa: E402

GOOD = """<!doctype html><html lang="en"><head><title>Thing - REX Technologies</title>
<meta name="description" content="A thing."><link rel="stylesheet" href="styles.css">
<link rel="canonical" href="https://tochi-mba.github.io/lumap/"></head>
<body><a href="#top">top</a><main id="top"><h1>Thing</h1><img src="mark.svg" alt="" width="1" height="1">
<a href="https://github.com/tochi-mba/lumap">source</a><a href="other.html#part">other</a>
<a href="./">home</a></main><script src="app.js"></script></body></html>"""

OTHER = """<!doctype html><html lang="en"><head><title>Thing other</title>
<meta name="description" content="Other."></head><body><h1 id="part">REX Technologies</h1></body></html>"""

NOT_FOUND = """<!doctype html><html lang="en"><head><base href="/lumap/"><title>Thing</title>
<link rel="stylesheet" href="/lumap/styles.css"></head><body><h1>REX Technologies</h1></body></html>"""

SITEMAP = """<urlset><url><loc>https://tochi-mba.github.io/lumap/</loc></url>
<url><loc>https://tochi-mba.github.io/lumap/other.html</loc></url></urlset>"""


NESTED = """<!doctype html><html lang="en"><head><title>Thing scan</title>
<meta name="description" content="Scan."><link rel="stylesheet" href="../../styles.css"></head>
<body><h1 id="scan">Scan - REX Technologies</h1><a href="../../other.html#part">other</a>
<a href="../../">home</a><a href="../design/looks.html#looks">looks</a></body></html>"""

LOOKS = """<!doctype html><html lang="en"><head><title>Thing looks</title>
<meta name="description" content="Looks."></head><body><h1 id="looks">REX Technologies</h1>
<a href="../rig/scan.html#scan">scan</a></body></html>"""

NESTED_SITEMAP = SITEMAP.replace(
    "</urlset>",
    "<url><loc>https://tochi-mba.github.io/lumap/docs/rig/scan.html</loc></url>"
    "<url><loc>https://tochi-mba.github.io/lumap/docs/design/looks.html</loc></url></urlset>",
)


class CheckSiteTests(unittest.TestCase):
    def site(self, html: str = GOOD, nojekyll: bool = True, sitemap: str | None = SITEMAP) -> Path:
        root = Path(tempfile.mkdtemp())
        (root / "index.html").write_text(html, encoding="utf-8")
        (root / "other.html").write_text(OTHER, encoding="utf-8")
        (root / "404.html").write_text(NOT_FOUND, encoding="utf-8")
        for asset in ("styles.css", "app.js", "mark.svg"):
            (root / asset).write_text("", encoding="utf-8")
        if nojekyll:
            (root / ".nojekyll").write_text("", encoding="utf-8")
        if sitemap is not None:
            (root / "sitemap.xml").write_text(sitemap, encoding="utf-8")
        return root

    def index_problems(self, html: str) -> list[str]:
        return [p for p in check_site.check(self.site(html), "Thing") if p.startswith("index.html")]

    def nested_problems(self, html: str = NESTED, sitemap: str = NESTED_SITEMAP) -> list[str]:
        root = self.site(sitemap=sitemap)
        for name, text in (("docs/rig/scan.html", html), ("docs/design/looks.html", LOOKS)):
            (root / name).parent.mkdir(parents=True)
            (root / name).write_text(text, encoding="utf-8")
        return check_site.check(root, "Thing")

    def test_pages_in_folders_are_checked_from_where_they_are(self) -> None:
        self.assertEqual([], self.nested_problems())
        cases = {
            "link '../design/gone.html' points at a page that does not exist.": NESTED.replace("looks.html#looks", "gone.html"),
            "link '../design/looks.html#gone' points at an id that does not exist on docs/design/looks.html.": NESTED.replace("#looks", "#gone"),
            "asset 'styles.css' is referenced but missing.": NESTED.replace("../../styles.css", "styles.css"),
            "asset '../../../styles.css' is referenced but missing.": NESTED.replace("../../styles.css", "../../../styles.css"),
            "link '../../../other.html' points at a page that does not exist.": NESTED.replace("../../other.html#part", "../../../other.html"),
            "the title does not name Thing.": NESTED.replace("<title>Thing", "<title>Other"),
        }
        for message, html in cases.items():
            with self.subTest(message=message):
                self.assertEqual([f"docs/rig/scan.html: {message}"], self.nested_problems(html))

    def test_a_nested_page_missing_from_the_sitemap_is_named(self) -> None:
        self.assertEqual(
            ["sitemap.xml does not list docs/design/looks.html.", "sitemap.xml does not list docs/rig/scan.html."],
            self.nested_problems(sitemap=SITEMAP),
        )

    def test_the_shipped_site_passes(self) -> None:
        self.assertEqual([], check_site.check())

    def test_a_sound_site_has_no_problems(self) -> None:
        self.assertEqual([], check_site.check(self.site(), "Thing"))

    def test_a_missing_index_is_the_only_problem_worth_naming(self) -> None:
        empty = Path(tempfile.mkdtemp())
        self.assertEqual([f"{empty / 'index.html'} is missing; there is no site to publish."], check_site.check(empty, "Thing"))

    def test_each_kind_of_problem_is_named(self) -> None:
        cases = {
            "the title does not name Thing.": GOOD.replace("<title>Thing", "<title>Other"),
            "the page does not name REX Technologies.": GOOD.replace("REX Technologies", "REX"),
            "asset 'missing.css' is referenced but missing.": GOOD.replace("styles.css", "missing.css"),
            "anchor '#nowhere' points at an id that does not exist.": GOOD.replace('href="#top"', 'href="#nowhere"'),
            "image 'mark.svg' has no alt text.": GOOD.replace(' alt=""', ""),
            "image 'mark.svg' has no width and height, so the page jumps as it loads.": GOOD.replace(' height="1"', ""),
            "1 table(s) not in a .table-wrap: on a phone the whole page would scroll sideways.": GOOD.replace(
                "</h1>", '</h1><div class="table-wrap"><table><tr><td></table></div><div><table></table></div>'
            ),
            "a nav has no aria-label, so a screen reader cannot tell it from the others.": GOOD.replace(
                "</h1>", '</h1><nav aria-label="Site"></nav><nav></nav>'
            ),
            "navs share a label: ['Site'].": GOOD.replace(
                "</h1>", '</h1><nav aria-label="Site"></nav><div role="navigation" aria-label="Site"></div>'
            ),
            "heading levels skip: h1 to h3, h2 to h4.": GOOD.replace("</h1>", "</h1><h3>B</h3><h2>C</h2><h4>D</h4>"),
            "draft text left in the page: 'coming soon'.": GOOD.replace("Thing</h1>", "Thing coming soon</h1>"),
            "the html element has no lang attribute.": GOOD.replace(' lang="en"', ""),
            "the page has 2 h1 headings; it needs exactly one.": GOOD.replace("<h1>Thing</h1>", "<h1>Thing</h1><h1>Again</h1>"),
            "the page has no meta description.": GOOD.replace('<meta name="description" content="A thing.">', ""),
            "ids are used more than once: ['top'].": GOOD.replace("<h1>", '<h1 id="top">'),
            "link 'gone.html' points at a page that does not exist.": GOOD.replace("other.html#part", "gone.html"),
            "link 'other.html#gone' points at an id that does not exist on other.html.": GOOD.replace("#part", "#gone"),
            "inline event handler 'main onclick' found; use app.js.": GOOD.replace('<main id="top">', '<main id="top" onclick="x()">'),
        }
        for message, html in cases.items():
            with self.subTest(message=message):
                self.assertEqual([f"index.html: {message}"], self.index_problems(html))

    def test_a_film_and_its_still_have_to_be_there_and_wait_for_a_press(self) -> None:
        film = '<video src="mark.svg" poster="mark.svg" controls muted loop></video>'
        page = GOOD.replace("</h1>", "</h1>" + film)
        self.assertEqual([], self.index_problems(page))
        starts = "film(s) start by themselves; the visitor has to press play."
        cases = {
            "asset 'gone.mp4' is referenced but missing.": page.replace('video src="mark.svg"', 'video src="gone.mp4"'),
            "asset 'gone.jpg' is referenced but missing.": page.replace('poster="mark.svg"', 'poster="gone.jpg"'),
            "asset 'gone.webm' is referenced but missing.": page.replace("</video>", '<source src="gone.webm"></video>'),
            f"1 {starts}": page.replace("controls", "controls autoplay"),
        }
        for message, html in cases.items():
            with self.subTest(message=message):
                self.assertEqual([f"index.html: {message}"], self.index_problems(html))

    def test_unsafe_new_tabs_insecure_links_and_foreign_owners_are_named(self) -> None:
        blank = GOOD.replace('<a href="./">', '<a href="https://github.com/tochi-mba/lumap" target="_blank">')
        self.assertIn("index.html: the new-tab link to 'https://github.com/tochi-mba/lumap' lacks rel=\"noopener\".", self.index_problems(blank))
        insecure = GOOD.replace('<a href="./">', '<a href="http://example.com/">')
        self.assertIn("index.html: links that are not https: ['http://example.com/'].", self.index_problems(insecure))
        foreign = GOOD.replace("github.com/tochi-mba/lumap", "github.com/someone/lumap")
        self.assertIn("index.html: the page links to GitHub owners other than tochi-mba: ['someone'].", self.index_problems(foreign))

    def test_a_not_found_page_needs_a_root_base(self) -> None:
        root = self.site()
        (root / "404.html").write_text(NOT_FOUND.replace('<base href="/lumap/">', ""), encoding="utf-8")
        problems = check_site.check(root, "Thing")
        self.assertEqual(1, len(problems))
        self.assertTrue(problems[0].startswith("404.html: the not-found page has no <base>"))

    def test_a_site_without_nojekyll_is_named(self) -> None:
        self.assertIn("site/.nojekyll", check_site.check(self.site(nojekyll=False), "Thing")[0])

    def test_the_sitemap_must_list_every_page_and_only_real_ones(self) -> None:
        self.assertEqual(["sitemap.xml is missing."], check_site.check(self.site(sitemap=None), "Thing"))
        partial = "<urlset><url><loc>https://tochi-mba.github.io/lumap/</loc></url><url><loc>https://tochi-mba.github.io/lumap/old.html</loc></url></urlset>"
        self.assertEqual(
            ["sitemap.xml does not list other.html.", "sitemap.xml lists old.html, which does not exist."],
            check_site.check(self.site(sitemap=partial), "Thing"),
        )

    def test_a_folder_may_keep_its_own_sitemap_when_robots_names_it(self) -> None:
        root = self.site()
        address = "https://tochi-mba.github.io/lumap/shelf/"
        (root / "shelf").mkdir()
        (root / "shelf" / "index.html").write_text(OTHER, encoding="utf-8")
        self.assertEqual(["sitemap.xml does not list shelf/."], check_site.check(root, "Thing"))
        (root / "shelf" / "sitemap.xml").write_text(f"<urlset><url><loc>{address}</loc></url></urlset>", encoding="utf-8")
        self.assertEqual(["robots.txt does not name shelf/sitemap.xml."], check_site.check(root, "Thing"))
        (root / "robots.txt").write_text(f"User-agent: *\nSitemap: {address}sitemap.xml\n", encoding="utf-8")
        self.assertEqual([], check_site.check(root, "Thing"))

    def test_a_folders_sitemap_cannot_stand_in_for_the_sites_own(self) -> None:
        address = "https://tochi-mba.github.io/lumap/"
        root = self.site(sitemap=f"<urlset><url><loc>{address}</loc></url></urlset>")
        (root / "shelf").mkdir()
        (root / "shelf" / "sitemap.xml").write_text(f"<urlset><url><loc>{address}other.html</loc></url></urlset>", encoding="utf-8")
        (root / "robots.txt").write_text(f"Sitemap: {address}shelf/sitemap.xml\n", encoding="utf-8")
        self.assertEqual(
            ["shelf/sitemap.xml lists other.html, which is not in its folder.", "sitemap.xml does not list other.html."],
            check_site.check(root, "Thing"),
        )

    def test_pages_starting_with_an_underscore_are_skipped(self) -> None:
        root = self.site()
        (root / "_draft.html").write_text("<html></html>", encoding="utf-8")
        self.assertEqual([], check_site.check(root, "Thing"))

    def test_code_a_page_shows_is_not_a_link_or_a_draft(self) -> None:
        shown = '<pre><code>curl http://127.0.0.1:7414 # TODO</code></pre><button data-copy="http://127.0.0.1"></button>'
        self.assertEqual([], self.index_problems(GOOD.replace("</h1>", "</h1>" + shown)))

    def test_remote_assets_and_empty_sources_are_not_checked_for_existence(self) -> None:
        html = GOOD.replace('<img src="mark.svg" alt="" width="1" height="1">', '<img src="" alt="" width="1" height="1"><img src="https://example.com/x.png" alt="" width="1" height="1">')
        self.assertEqual([], self.index_problems(html))

    def test_main_reports_and_exits_as_a_gate(self) -> None:
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(0, check_site.main([str(self.site()), "Thing"]))
        self.assertIn("site checks passed", output.getvalue())
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(1, check_site.main([str(self.site(nojekyll=False)), "Thing"]))
        self.assertIn("1 problem(s) with the site:", output.getvalue())

    def test_main_defaults_to_the_shipped_site(self) -> None:
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(0, check_site.main([]))


if __name__ == "__main__":
    unittest.main()

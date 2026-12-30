#!/usr/bin/env python3
"""Check the GitHub Pages site before it is published.

A static site has no compiler, so nothing otherwise catches a broken anchor, a missing asset, an
image a screen reader would read out by file name, or draft text that escaped. This is that gate;
the Pages workflow runs it on every push, and so does `cargo xtask ci`.

It is the REX family checker (title, company name, assets, anchors, alt text, draft words, GitHub
owner) with the stricter rules other REX sites added: a language, one h1, a description, https
only, unique ids, safe new-tab links, no inline handlers, pictures with a size, films that wait for
a press, tables that scroll in their own box, named navigations, heading levels that do not skip, a
404 page that works below the site root, links between pages that resolve, and a sitemap that lists every page. Pages in folders
(`site/docs/`, made by `cargo xtask docs`, and `site/shelf/`, by `cargo xtask shelf`) are held to the
same rules as those at the top.

Standard library only, on purpose: the workflow should not install anything to verify a page
that has no build step.

Usage::

    python scripts/check_site.py                       # the site in this repository
    python scripts/check_site.py path/to/site lumap # any site, naming its product
"""

from __future__ import annotations

import re
import sys
from collections.abc import Iterable
from html.parser import HTMLParser
from pathlib import Path

SITE = Path(__file__).resolve().parents[1] / "site"
PRODUCT = "lumap"
OWNER = "tochi-mba"
"""Every GitHub link on a family site points at this owner; anything else is a stale copy."""

FORBIDDEN_PATTERNS = (
    r"\bTODO\b",
    r"\bFIXME\b",
    r"\bTBD\b",
    r"\bLorem ipsum\b",
    r"\bXXX\b",
    r"\bcoming soon\b",
)
"""Text that means a draft escaped."""

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}
"""Elements with no end tag."""

REMOTE = ("http://", "https://", "data:", "//", "mailto:")


class PageParser(HTMLParser):
    """Collects the ids, links and asset references a page depends on."""

    def __init__(self) -> None:
        super().__init__()
        self.ids: list[str] = []
        self.hrefs: list[str] = []
        self.assets: list[str] = []
        self.title = ""
        self.lang = ""
        self.description = ""
        self.base = ""
        self.h1_count = 0
        self.images_without_alt: list[str] = []
        self.unsafe_blank: list[str] = []
        self.inline_handlers: list[str] = []
        self.images_without_size: list[str] = []
        self.films_that_start = 0
        self.loose_tables = 0
        self.navs: list[str] = []
        self.headings: list[int] = []
        self._open: list[tuple[str, list[str]]] = []
        self._in_title = False

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = {key: (value or "") for key, value in attrs}
        if "id" in values:
            self.ids.append(values["id"])
        self.inline_handlers.extend(f"{tag} {key}" for key in values if key.startswith("on"))
        if tag == "html":
            self.lang = values.get("lang", "")
        if tag == "title":
            self._in_title = True
        if tag == "h1":
            self.h1_count += 1
        if tag == "base":
            self.base = values.get("href", "")
        if tag == "meta" and values.get("name") == "description":
            self.description = values.get("content", "")
        if tag == "a" and "href" in values:
            self.hrefs.append(values["href"])
            if values.get("target") == "_blank" and "noopener" not in values.get("rel", "").split():
                self.unsafe_blank.append(values["href"])
        if tag == "table" and not (self._open and "table-wrap" in self._open[-1][1]):
            self.loose_tables += 1
        if tag == "nav" or values.get("role") == "navigation":
            self.navs.append(values.get("aria-label", ""))
        if re.fullmatch("h[1-6]", tag):
            self.headings.append(int(tag[1]))
        if tag not in VOID:
            self._open.append((tag, values.get("class", "").split()))
        if tag == "img":
            if not (values.get("width") and values.get("height")):
                self.images_without_size.append(values.get("src") or "(no src)")
            self.assets.append(values.get("src", ""))
            # An explicitly empty alt marks an image decorative; a missing one does not.
            if "alt" not in values:
                self.images_without_alt.append(values.get("src") or "(no src)")
        if tag in ("video", "audio", "source"):
            self.assets.extend(values[key] for key in ("src", "poster") if key in values)
            self.films_that_start += "autoplay" in values
        if tag == "link" and "href" in values and values.get("rel") not in ("canonical", "preconnect"):
            self.assets.append(values["href"])
        if tag == "script" and values.get("src"):
            self.assets.append(values["src"])

    def handle_endtag(self, tag: str) -> None:
        if tag == "title":
            self._in_title = False
        for depth in range(len(self._open) - 1, -1, -1):
            if self._open[depth][0] == tag:
                del self._open[depth:]
                break

    def handle_data(self, data: str) -> None:
        if self._in_title:
            self.title += data


def check(site: Path = SITE, product: str = PRODUCT) -> list[str]:
    """Every problem with the site. Empty means it is publishable."""
    problems: list[str] = []
    if not (site / "index.html").exists():
        return [f"{site / 'index.html'} is missing; there is no site to publish."]
    if not (site / ".nojekyll").exists():
        problems.append(
            "site/.nojekyll is missing: without it Pages runs the site through Jekyll, "
            "which drops files beginning with an underscore."
        )
    pages = {
        page.relative_to(site).as_posix(): page
        for page in sorted(site.rglob("*.html"))
        if not page.name.startswith("_")
    }
    parsed = {name: _parse(page) for name, page in pages.items()}
    for name in pages:
        problems.extend(f"{name}: {problem}" for problem in _check_page(site, name, parsed, product))
    problems.extend(_check_sitemap(site, pages))
    return problems


def _parse(page: Path) -> PageParser:
    parser = PageParser()
    parser.feed(page.read_text(encoding="utf-8"))
    return parser


def _check_page(site: Path, name: str, parsed: dict[str, PageParser], product: str) -> list[str]:
    problems: list[str] = []
    html = (site / name).read_text(encoding="utf-8")
    parser = parsed[name]
    if product not in parser.title:
        problems.append(f"the title does not name {product}.")
    if "REX Technologies" not in html:
        problems.append("the page does not name REX Technologies.")
    if not parser.lang:
        problems.append("the html element has no lang attribute.")
    if parser.h1_count != 1:
        problems.append(f"the page has {parser.h1_count} h1 headings; it needs exactly one.")
    if name != "404.html" and not parser.description:
        problems.append("the page has no meta description.")
    if name == "404.html" and not parser.base.startswith("/"):
        problems.append(
            "the not-found page has no <base> at the site root: Pages serves it at the missing "
            "address, so its relative links and styles break below the top level."
        )
    duplicates = sorted({identifier for identifier in parser.ids if parser.ids.count(identifier) > 1})
    if duplicates:
        problems.append(f"ids are used more than once: {duplicates}.")
    for asset in parser.assets:
        if not asset or asset.startswith(REMOTE):
            continue
        target = _local(name, asset)
        if target is None or not (site / target).is_file():
            problems.append(f"asset '{asset}' is referenced but missing.")
    for href in parser.hrefs:
        problems.extend(_check_link(site, name, parsed, href))
    problems.extend(f"image '{image}' has no alt text." for image in parser.images_without_alt)
    problems.extend(
        f"image '{image}' has no width and height, so the page jumps as it loads." for image in parser.images_without_size
    )
    if parser.films_that_start:
        problems.append(f"{parser.films_that_start} film(s) start by themselves; the visitor has to press play.")
    if parser.loose_tables:
        problems.append(f"{parser.loose_tables} table(s) not in a .table-wrap: on a phone the whole page would scroll sideways.")
    if "" in parser.navs:
        problems.append("a nav has no aria-label, so a screen reader cannot tell it from the others.")
    shared = sorted({label for label in parser.navs if label and parser.navs.count(label) > 1})
    if shared:
        problems.append(f"navs share a label: {shared}.")
    skips = [f"h{a} to h{b}" for a, b in zip(parser.headings, parser.headings[1:]) if b > a + 1]
    if skips:
        problems.append(f"heading levels skip: {', '.join(skips)}.")
    problems.extend(f"the new-tab link to '{href}' lacks rel=\"noopener\"." for href in parser.unsafe_blank)
    problems.extend(f"inline event handler '{handler}' found; use app.js." for handler in parser.inline_handlers)
    # Code a page shows is not a link it makes, nor a draft: a guide names http://127.0.0.1 and a
    # programme's own words.
    prose = re.sub(r"<code\b.*?</code>|\bdata-copy=\"[^\"]*\"", "", html, flags=re.DOTALL)
    insecure = sorted(set(re.findall(r"http://[^\"'\s<>]+", prose)))
    if insecure:
        problems.append(f"links that are not https: {insecure}.")
    for pattern in FORBIDDEN_PATTERNS:
        match = re.search(pattern, prose, re.IGNORECASE)
        if match:
            problems.append(f"draft text left in the page: '{match.group(0)}'.")
    owners = {owner for owner in re.findall(r"https://github\.com/([^/\"'\s#?]+)", html) if owner}
    if owners - {OWNER}:
        problems.append(f"the page links to GitHub owners other than {OWNER}: {sorted(owners)}.")
    return problems


def _local(name: str, reference: str) -> str | None:
    """The file of the site a page's reference names, as a path from the site folder. `name` is the
    page, named the same way. A root-absolute reference ("/lumap/styles.css") starts at the site
    folder. None when the reference climbs out of the site: that works on a disk, not on Pages."""
    path = reference.split("?")[0].split("#")[0]
    if path.startswith("/"):
        parts: list[str] = []
        path = path.split("/", 2)[-1]
    else:
        parts = name.split("/")[:-1]
    for part in path.split("/"):
        if part == "..":
            if not parts:
                return None
            parts.pop()
        elif part not in ("", "."):
            parts.append(part)
    return "/".join(parts)


def _check_link(site: Path, name: str, parsed: dict[str, PageParser], href: str) -> list[str]:
    if href.startswith(REMOTE) or not href or href == "#":
        return []
    if href.startswith("#"):
        return [] if href[1:] in parsed[name].ids else [f"anchor '{href}' points at an id that does not exist."]
    target_name, _, fragment = href.partition("#")
    target = _local(name, target_name)
    if target is not None and (site / target).is_dir():
        target = f"{target}/index.html".lstrip("/")
    if target is None or not (site / target).exists():
        return [f"link '{href}' points at a page that does not exist."]
    if fragment and target in parsed and fragment not in parsed[target].ids:
        return [f"link '{href}' points at an id that does not exist on {target}."]
    return []


def _check_sitemap(site: Path, pages: Iterable[str]) -> list[str]:
    """Every page is in a sitemap. A part of the site that makes its own pages keeps its own list
    (`site/shelf/sitemap.xml`) of what is in its folder, which is all a search engine takes from it, and
    robots.txt names each, or nobody would find it."""
    if not (site / "sitemap.xml").exists():
        return ["sitemap.xml is missing."]
    address = "https://tochi-mba.github.io/lumap/"
    robots = (site / "robots.txt").read_text(encoding="utf-8") if (site / "robots.txt").exists() else ""
    listed: set[str] = set()
    problems: list[str] = []
    for sitemap in sorted(site.rglob("sitemap.xml")):
        name = sitemap.relative_to(site).as_posix()
        folder = name.removesuffix("sitemap.xml")
        for page in re.findall(rf"<loc>{re.escape(address)}([^<]*)</loc>", sitemap.read_text(encoding="utf-8")):
            if page.startswith(folder):
                listed.add(page)
            else:
                problems.append(f"{name} lists {page or 'index.html'}, which is not in its folder.")
        if name != "sitemap.xml" and f"Sitemap: {address}{name}" not in robots.splitlines():
            problems.append(f"robots.txt does not name {name}.")
    # Pages serves a folder's index.html at the folder's own address.
    expected = {re.sub(r"(^|/)index\.html$", r"\1", name) for name in pages if name != "404.html"}
    problems.extend(f"sitemap.xml does not list {name or 'index.html'}." for name in sorted(expected - listed))
    problems.extend(f"sitemap.xml lists {name}, which does not exist." for name in sorted(listed - expected))
    return problems


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    site = Path(args[0]) if args else SITE
    product = args[1] if len(args) > 1 else PRODUCT
    problems = check(site, product)
    if problems:
        print(f"{len(problems)} problem(s) with the site:")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("site checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())

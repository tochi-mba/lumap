"""The skill's geometry against the numbers `references/showtools.md` quotes for it: straight
edges within 0.5 px, ellipses within 0.1 px, outline offsets within 0.15 px, a curved outline
4 px off nudged to well under a pixel, and a face homography's rms under 1 projector px."""

from __future__ import annotations

import math

import pytest
from PIL import Image, ImageDraw

from lumap_assistant import fit

BOX = (50, 40, 150, 110)  # pixel-edge coordinates: the box fills pixels 50..149 x 40..109


def _box_photo(path, shift=(0, 0), size=(200, 150), lit_line=None):
    im = Image.new("L", size, 40)
    d = ImageDraw.Draw(im)
    x0, y0, x1, y1 = BOX
    d.rectangle([x0 + shift[0], y0 + shift[1], x1 - 1 + shift[0], y1 - 1 + shift[1]], fill=200)
    if lit_line is not None:
        d.rectangle(lit_line, fill=255)
    im.save(path)
    return str(path)


def test_snap_polygon_puts_rough_corners_on_the_real_edges(tmp_path):
    at = fit.gray(_box_photo(tmp_path / "box.png"))
    rough = [(52, 38), (147, 42), (152, 108), (48, 112)]
    corners, report = fit.snap_polygon(at, rough)
    truth = [(50, 40), (150, 40), (150, 110), (50, 110)]
    for got, want in zip(corners, truth, strict=True):
        assert math.dist(got, want) < 0.5, (got, want)
    assert all("rms" in line for _, line in report)


def test_fit_ellipse_recovers_centre_axes_and_angle():
    centre, a, b, angle = (100.0, 80.0), 40.0, 25.0, 0.3
    pts = fit.ellipse_points((centre, a, b, angle), n=72)
    (cx, cy), fa, fb, fangle, rms = fit.fit_ellipse(pts)
    assert math.dist((cx, cy), centre) < 0.1
    assert abs(fa - a) < 0.1 and abs(fb - b) < 0.1
    assert abs(math.remainder(fangle - angle, math.pi)) < 0.01
    assert rms < 0.1


def test_fit_ellipse_drops_wild_points():
    e = ((60.0, 50.0), 30.0, 18.0, -0.4)
    pts = fit.ellipse_points(e, n=96)
    pts[5] = (pts[5][0] + 9, pts[5][1] - 7)
    pts[40] = (pts[40][0] - 8, pts[40][1] + 6)
    (cx, cy), fa, fb, _, rms = fit.fit_ellipse(pts)
    assert math.dist((cx, cy), e[0]) < 0.1 and abs(fa - 30) < 0.1 and abs(fb - 18) < 0.1
    assert rms < 0.1


def test_snap_rim_and_fit_find_a_drawn_disc(tmp_path):
    im = Image.new("L", (200, 160), 30)
    ImageDraw.Draw(im).ellipse([60, 50, 140, 110], fill=210)  # centre (100.5, 80.5), radii 40.5 x 30.5
    im.save(tmp_path / "disc.png")
    at = fit.gray(str(tmp_path / "disc.png"))
    e = ((98.0, 82.0), 37.0, 28.0, 0.0)
    for _ in range(2):
        pts = fit.snap_rim(at, e[0], e[1], e[2], e[3])
        e = fit.fit_ellipse(pts)
    (cx, cy), a, b, _, rms = e
    assert math.dist((cx, cy), (100.5, 80.5)) < 0.5
    assert abs(a - 40.5) < 0.6 and abs(b - 30.5) < 0.6
    assert rms < 0.5


def _homography():
    return [[9.5, 0.6, 210.0], [-0.3, 9.8, 95.0], [0.0004, -0.0002, 1.0]]


def test_face_h_fits_a_flat_face_from_scan_readings():
    h = _homography()
    m = fit.ScanMap.from_readings((80, 60), (1920, 1080), lambda x, y: fit.apply_h(h, x, y))
    poly = [(10, 8), (70, 8), (70, 52), (10, 52)]
    got, used, rms = fit.face_h(m, poly)
    assert used > 200
    assert rms is not None and rms < 1.0
    for p in [(20, 20), (40, 30), (65, 50)]:
        assert math.dist(fit.apply_h(got, *p), fit.apply_h(h, *p)) < 0.1


def test_scan_map_holes_and_local_fits():
    h = _homography()
    hole = lambda x, y: None if 30 <= x < 40 else fit.apply_h(h, x, y)  # noqa: E731
    m = fit.ScanMap.from_readings((80, 60), (1920, 1080), hole)
    assert m.reading(35, 20) is None
    assert m.reading(10, 20) == pytest.approx(fit.apply_h(h, 10.5, 20.5), abs=0.01)
    near = m.local(45.5, 30.5, r=8)
    assert math.dist(near, fit.apply_h(h, 45.5, 30.5)) < 0.5


def test_line_offsets_reads_how_far_out_the_outline_landed(tmp_path):
    grey = _box_photo(tmp_path / "grey.png")
    # The right side's line landed 2 px outside the edge (x = 150): pixels 151 and 152, centre 152.
    lit = _box_photo(tmp_path / "lit.png", lit_line=[151, 45, 152, 105])
    poly = [(50, 40), (150, 40), (150, 110), (50, 110)]
    sides = {i: off for i, off, _ in fit.line_offsets(lit, grey, poly)}
    assert sides[1] == pytest.approx(2.0, abs=0.15)
    assert sides[0] is None and sides[2] is None and sides[3] is None


def test_camera_shift_finds_how_far_the_camera_moved(tmp_path):
    then = fit.gray(_box_photo(tmp_path / "then.png"))
    now = fit.gray(_box_photo(tmp_path / "now.png", shift=(2, -1)))
    sides = [((50, 45), (50, 105)), ((150, 45), (150, 105)), ((55, 40), (145, 40)), ((55, 110), (145, 110))]
    dx, dy, used = fit.camera_shift(then, now, sides)
    assert used == 4
    assert dx == pytest.approx(2.0, abs=0.3) and dy == pytest.approx(-1.0, abs=0.3)


def test_nudge_curve_takes_a_4px_miss_to_well_under_a_pixel():
    e = ((500.0, 400.0), 80.0, 60.0, 0.2)
    true = fit.ellipse_points(e, n=64)
    drawn = fit.grow(true, 4.0)  # the outline landed 4 px outside the rim all the way round
    offsets = [math.dist(p, q) for p, q in zip(drawn, true, strict=True)]
    nudged = fit.nudge_curve(drawn, offsets, 1.0)
    worst = max(math.dist(p, q) for p, q in zip(nudged, true, strict=True))
    assert worst < 0.5


def test_end_offsets_straightens_a_slanted_line():
    samples = [(t, 1.0 + 2.0 * t) for t in [0.1, 0.2, 0.3, 0.4, 0.6, 0.7, 0.8, 0.9]]
    ka, kb = fit.end_offsets(samples)
    assert ka == pytest.approx(1.0, abs=0.2) and kb == pytest.approx(3.0, abs=0.2)
    assert fit.end_offsets(samples[:4]) is None


def test_order_quad_and_outline_surface():
    assert fit.order_quad([(10, 10), (0, 10), (10, 0), (0, 0)]) == [(0, 0), (10, 0), (10, 10), (0, 10)]
    table = fit.outline_surface("bowl", "film", [(960, 540), (1060, 560), (1000, 640)], margin=0)
    assert 'id = "bowl"' in table and "[[surfaces.masks.points]]" in table and "x = 0.5\n" in table
    assert fit.to_norm([(960, 540)]) == [(0.5, 0.5)]


def test_fit_poly_map_on_a_curved_object():
    f = lambda x, y: (300 + 4 * x + 0.01 * x * x, 200 + 3 * y + 0.02 * x * y)  # noqa: E731
    pairs = [((x, y), f(x, y)) for x in range(0, 60, 3) for y in range(0, 40, 3)]
    for i in range(0, len(pairs), 17):  # 6 % wild readings
        (a, (u, v)) = pairs[i]
        pairs[i] = (a, (u + 40, v - 30))
    got, rms, used = fit.fit_poly_map(pairs)
    assert rms < 0.3
    assert math.dist(got(30, 20), f(30, 20)) < 0.3

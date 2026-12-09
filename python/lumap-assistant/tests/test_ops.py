"""Every operation against the fake lab: what it asks the lab, and what the model reads."""

from __future__ import annotations

import asyncio

import pytest
from conftest import FakeLab, run_steps
from weftai.testing import decide, step_by_id, to_be_waiting, to_have_failed, to_have_matched

from lumap_assistant.lab import Lab
from lumap_assistant.ops import describe, operations

NAMES = {
    "show.state", "projectors.find", "surfaces.find", "scan.report", "scan.found", "scan.picture",
    "camera.drift", "camera.photo", "camera.crop", "projector.frame",
    "scan.run", "scan.realign", "scan.closeup", "check.outline", "check.projector", "wall.pattern",
    "surfaces.fromOutline", "surfaces.setCorners", "surfaces.applyCorrection", "surfaces.square",
    "surfaces.pin", "surfaces.straightScreen", "levels.balance", "camera.follow", "looks.apply",
    "show.make", "cues.store", "songs.add", "vision.toProjector", "vision.snap",
}


def test_every_operation_the_plan_names_is_there_with_effects_and_a_description():
    ops = {o.name: o for o in operations()}
    assert NAMES <= set(ops)
    for name in ("surfaces.filter", "surfaces.count", "projectors.filter", "projectors.details"):
        assert name in ops
    for o in ops.values():
        assert o.description and "\n" not in o.description
        assert o.effects in ("read", "write")
        if o.effects == "write":
            assert o.approval is not None, o.name
        assert o.annotations["openWorld"] is False or o.name.split(".")[1] in (
            "filter", "count", "countBy", "distinct", "mostCommon", "first", "pick", "details")


def test_every_lab_operation_names_its_routes():
    described = {o["name"]: o for o in describe()["operations"]}
    for name in NAMES:
        routes = described[name]["routes"]
        assert routes, name
        for r in routes:
            assert r["path"].startswith("/lab/"), (name, r)
            assert r["method"] in ("GET", "POST")
            if r["path"] == "/lab/act":
                assert r["do"]


# ---------- reads ----------


def test_show_state_has_no_camera_names(lab: Lab):
    result, _ = run_steps(lab, [{"id": "s", "op": "show.state"}])
    data = step_by_id(result, "s")["data"]
    text = repr(data) + result["text"]
    assert "Tochi" not in text and "Integrated Webcam" not in text
    assert data["camera"]["devices"] == [{"id": "camera 1"}, {"id": "camera 2"}]
    assert "pace" not in data
    assert data["camera"]["status"]["size"] == [1280, 720]


def test_projectors_find_and_filter(lab: Lab):
    result, _ = run_steps(lab, [
        {"id": "all", "op": "projectors.find"},
        {"id": "scanned", "op": "projectors.filter",
         "input": {"from": "$all", "filters": [{"field": "scanned", "value": True}]}},
    ])
    assert result["ok"], result["text"]
    to_have_matched(result, "all", 2)
    to_have_matched(result, "scanned", 1)
    left = step_by_id(result, "scanned")["items"][0]
    assert left.id == "left" and left.coverage == 0.94 and len(left.troubles) == 1
    assert "left (1920x1080, scanned, 94% covered)" in result["text"]


def test_surfaces_find_carries_what_the_scan_saw(lab: Lab):
    result, _ = run_steps(lab, [
        {"id": "all", "op": "surfaces.find"},
        {"id": "soft", "op": "surfaces.filter",
         "input": {"from": "$all", "filters": [{"field": "sharp", "value": False}]}},
        {"id": "right", "op": "surfaces.find", "input": {"projector": "right"}},
    ])
    assert result["ok"], result["text"]
    to_have_matched(result, "all", 3)
    to_have_matched(result, "soft", 1)
    to_have_matched(result, "right", 1)
    box = step_by_id(result, "soft")["items"][0]
    assert (box.id, box.sharpest_px, box.dark, box.readings) == ("box", 32, False, 3)
    assert "out of the projector's focus" in box.say
    wall = next(s for s in step_by_id(result, "all")["items"] if s.id == "wall-left")
    assert wall.sharp and wall.dark and wall.readings == 5
    logo = step_by_id(result, "right")["items"][0]
    assert not logo.seen and logo.sharp is None
    assert "logo on right (not seen by a scan)" in result["text"]


def test_scan_report_found_drift(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "report", "op": "scan.report", "input": {"projector": "left"}},
        {"id": "found", "op": "scan.found", "input": {"projector": "left"}},
        {"id": "drift", "op": "camera.drift"},
    ])
    assert result["ok"], result["text"]
    report = step_by_id(result, "report")["data"]
    assert report["scan"]["coverage"] == 0.94 and report["scan_outcome"] == "done"
    assert step_by_id(result, "found")["data"]["surfaces"][0]["depth_step"] == 0.4
    assert step_by_id(result, "drift")["data"]["left"]["dx"] == 1.5
    assert "/lab/found/left" in fake.paths() and "/lab/camera/drift" in fake.paths()


def test_scan_report_of_an_unknown_projector_fails(lab: Lab):
    result, _ = run_steps(lab, [{"id": "r", "op": "scan.report", "input": {"projector": "ceiling"}}])
    to_have_failed(result, "r", "no projector 'ceiling'")


def test_pictures_are_attached_not_put_in_the_text(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "photo", "op": "camera.photo", "input": {"settle_ms": 500, "frames": 5}},
        {"id": "crop", "op": "camera.crop", "input": {"box": [10, 10, 20, 10], "scale": 4}},
        {"id": "scanphoto", "op": "camera.crop", "input": {"box": [0, 0, 32, 18], "projector": "left"}},
        {"id": "frame", "op": "projector.frame", "input": {"projector": "right"}},
        {"id": "map", "op": "scan.picture", "input": {"projector": "left", "which": "map"}},
    ])
    assert result["ok"], result["text"]
    pictures = {(a.step, a.name): a.size for a in lab.take_attachments()}
    assert pictures == {
        ("photo", "camera.png"): (128, 72),
        ("crop", "crop.png"): (80, 40),
        ("scanphoto", "crop.png"): (96, 54),
        ("frame", "right.png"): (96, 54),
        ("map", "left-map.png"): (128, 72),
    }
    assert lab.take_attachments() == []
    assert "/lab/camera.png?settle_ms=500&frames=5" in fake.paths()
    assert "/lab/scan/left/photo.png" in fake.paths() and "/lab/scan/left/map.png" in fake.paths()
    assert "PNG" not in result["text"] and "\\x89" not in result["text"]


def test_a_picture_the_lab_refuses_is_the_labs_reason(lab: Lab):
    result, _ = run_steps(lab, [{"id": "m", "op": "scan.picture", "input": {"projector": "right", "which": "map"}}])
    to_have_failed(result, "m", "right has no scan")


# ---------- the wall ----------


def test_wall_operations_send_the_documented_bodies(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "scan", "op": "scan.run", "input": {"projector": "left"}},
        {"id": "near", "op": "scan.closeup", "input": {"projector": "left", "box": [600, 300, 240, 180], "slow": True}},
        {"id": "proj", "op": "check.projector", "input": {"projector": "left"}},
        {"id": "again", "op": "scan.realign"},
        {"id": "grid", "op": "wall.pattern", "input": {"projector": "left", "pattern": {"kind": "checker", "size": 64}}},
    ])
    assert result["ok"], result["text"]
    bodies = {p: b for m, p, b in fake.requests if m == "POST"}
    assert bodies["/lab/scan"] == {"projector": "left"}
    assert bodies["/lab/closeup"] == {"projector": "left", "box": [600, 300, 240, 180], "slow": True}
    assert bodies["/lab/projector_check"] == {"projector": "left"}
    assert {"do": "show_pattern", "projector": "left", "pattern": {"kind": "checker", "size": 64}} in fake.actions


def test_wall_operations_run_one_at_a_time():
    fake = FakeLab(wall_seconds=0.15)
    lab = Lab(fake, ask_before_changes=False)
    result, _ = run_steps(lab, [
        {"id": "a", "op": "check.projector", "input": {"projector": "left"}},
        {"id": "b", "op": "scan.closeup", "input": {"projector": "left", "box": [0, 0, 100, 100]}},
        {"id": "c", "op": "check.outline", "input": {"projector": "left", "surfaces": ["box"]}},
    ])
    assert result["ok"], result["text"]
    assert fake.most_on_wall == 1


def test_a_busy_wall_is_the_labs_409(lab: Lab, fake: FakeLab):
    fake.refuse["/lab/closeup"] = "a projector check has the wall"
    result, _ = run_steps(lab, [{"id": "near", "op": "scan.closeup", "input": {"projector": "left", "box": [0, 0, 9, 9]}}])
    to_have_failed(result, "near", "409: a projector check has the wall")


def test_check_outline_of_surfaces_is_in_projector_px(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "check", "op": "check.outline", "input": {"projector": "left", "surfaces": ["box"], "step": "darker"}},
    ])
    assert result["ok"], result["text"]
    body = next(b for m, p, b in fake.requests if p == "/lab/outline_check")
    assert body == {"projector": "left", "step": "darker",
                    "points": [[480.0, 270.0], [960.0, 270.0], [960.0, 540.0], [480.0, 540.0]]}
    check = step_by_id(result, "check")["items"][0]
    assert check.surface == "box" and check.median == 1.4 and check.corrected[0] == [482.0, 270.0]
    assert "box: median 1.4 px, worst 2.1 px off the edge" in result["text"]


def test_check_outline_of_several_sends_outlines(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [{"id": "check", "op": "check.outline", "input": {
        "projector": "left", "surfaces": ["box", "wall-left"], "outlines": [[[10, 10], [50, 10], [30, 40]]]}}])
    assert result["ok"], result["text"]
    body = next(b for m, p, b in fake.requests if p == "/lab/outline_check")
    assert len(body["outlines"]) == 3 and "points" not in body
    to_have_matched(result, "check", 3)


def test_check_outline_refuses_a_surface_on_another_projector(lab: Lab):
    result, _ = run_steps(lab, [{"id": "c", "op": "check.outline", "input": {"projector": "left", "surfaces": ["logo"]}}])
    to_have_failed(result, "c", "is on 'right', not 'left'")


# ---------- edits ----------


def test_apply_correction_takes_the_checks_result_by_reference(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "check", "op": "check.outline", "input": {"projector": "left", "surfaces": ["box"]}},
        {"id": "fix", "op": "surfaces.applyCorrection", "input": {"check": "$check"}},
    ])
    assert result["ok"], result["text"]
    sent = [a for a in fake.actions if a["do"] == "set_corners"]
    assert sent == [{"do": "set_corners", "surface": "box",
                     "corners": [[0.251042, 0.25], [0.501042, 0.25], [0.501042, 0.5], [0.251042, 0.5]]}]
    assert step_by_id(result, "fix")["data"]["applied"][0]["moved_px"] == 2.0


def test_apply_correction_skips_a_large_move(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "check", "op": "check.outline", "input": {"projector": "left", "surfaces": ["box"]}},
        {"id": "fix", "op": "surfaces.applyCorrection", "input": {"check": "$check", "max_move": 1}},
    ])
    to_have_failed(result, "fix", "a corner would move 2 projector px")
    assert not [a for a in fake.actions if a["do"] == "set_corners"]


def test_apply_correction_refuses_a_reference_of_the_wrong_kind(lab: Lab):
    result, _ = run_steps(lab, [
        {"id": "all", "op": "surfaces.find"},
        {"id": "fix", "op": "surfaces.applyCorrection", "input": {"check": "$all"}},
    ])
    assert not result["ok"]
    assert "outlineChecks" in result["text"]


@pytest.mark.parametrize(("op", "given", "sent"), [
    ("surfaces.setCorners", {"surface": "box", "corners": [[0, 0], [1, 0], [1, 1], [0, 1]]},
     {"do": "set_corners", "surface": "box", "corners": [[0, 0], [1, 0], [1, 1], [0, 1]]}),
    ("surfaces.fromOutline", {"projector": "left", "points": [[0.1, 0.1], [0.2, 0.1], [0.15, 0.2]], "name": "bowl"},
     {"do": "outline_surface", "projector": "left", "points": [[0.1, 0.1], [0.2, 0.1], [0.15, 0.2]], "name": "bowl"}),
    ("surfaces.fromOutline", {"projector": "left", "points": [[192, 108], [384, 108], [288, 216]], "pixels": True,
                              "guard": 0},
     {"do": "outline_surface", "projector": "left", "points": [[0.1, 0.1], [0.2, 0.1], [0.15, 0.2]], "guard": 0}),
    ("surfaces.square", {"surface": "box", "checker": True}, {"do": "square_surface", "surface": "box", "checker": True}),
    ("surfaces.pin", {"surface": "box", "name": "nose", "at": [0.3, 0.3]},
     {"do": "pin", "surface": "box", "name": "nose", "at": [0.3, 0.3]}),
    ("surfaces.straightScreen", {"projector": "left"}, {"do": "straight_screen", "projector": "left"}),
    ("levels.balance", {}, {"do": "balance_levels"}),
    ("camera.follow", {"dx": 1.5, "dy": -0.5}, {"do": "follow_camera", "dx": 1.5, "dy": -0.5}),
    ("looks.apply", {"look": "ocean", "surface": "box"}, {"do": "apply_look", "look": "ocean", "surface": "box"}),
    ("show.make", {"minutes": 10}, {"do": "make_show", "minutes": 10}),
    ("cues.store", {"name": "Dusk", "fade": 2.5}, {"do": "store_cue", "name": "Dusk", "fade": 2.5}),
    ("songs.add", {"paths": ["C:/music/a.mp3"]}, {"do": "add_songs", "paths": ["C:/music/a.mp3"]}),
])
def test_edits_send_one_action(lab: Lab, fake: FakeLab, op: str, given: dict, sent: dict):
    result, _ = run_steps(lab, [{"id": "edit", "op": op, "input": given}])
    assert result["ok"], result["text"]
    assert fake.actions[-1] == sent
    assert ("POST", "/lab/act", [sent]) in fake.requests


def test_an_action_the_lab_refuses_fails_with_its_reason(lab: Lab):
    result, _ = run_steps(lab, [{"id": "look", "op": "looks.apply", "input": {"look": "volcano"}}])
    to_have_failed(result, "look", "apply_look: no look volcano")


# ---------- vision ----------


def test_vision_routes(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "snap", "op": "vision.snap", "input": {"projector": "left", "points": [[10, 10], [20, 10], [15, 20]],
                                                      "reach": 4, "step": "darker"}},
        {"id": "proj", "op": "vision.toProjector", "input": {"projector": "left", "points": [[64, 36]]}},
    ])
    assert result["ok"], result["text"]
    bodies = {p: b for m, p, b in fake.requests if m == "POST"}
    assert bodies["/lab/vision/snap"] == {"projector": "left", "points": [[10, 10], [20, 10], [15, 20]],
                                          "reach": 4, "step": "darker"}
    assert step_by_id(result, "proj")["data"]["points"] == [[0.5, 0.5]]


# ---------- approvals ----------


def test_a_change_waits_for_the_person_and_runs_once_approved(fake: FakeLab):
    lab = Lab(fake, ask_before_changes=True)
    from weftai.testing import create_test_runtime

    from lumap_assistant.ops import LIMITS, registry

    test = create_test_runtime(registry(), lab, {"limits": LIMITS})

    async def go():
        first = await test.run_steps([
            {"id": "all", "op": "surfaces.find"},
            {"id": "move", "op": "surfaces.setCorners", "note": "square the box",
             "input": {"surface": "box", "corners": [[0, 0], [1, 0], [1, 1], [0, 1]]}},
        ])
        request = to_be_waiting(first, "move")
        assert request["note"] == "square the box"
        assert not fake.actions, "nothing is sent before the person says yes"
        assert "Nothing in this step has happened yet" in first["text"]
        second = await decide(test, first, "approve")
        return second

    second = asyncio.run(go())
    assert step_by_id(second, "move")["status"] == "ok"
    assert fake.actions == [{"do": "set_corners", "surface": "box", "corners": [[0, 0], [1, 0], [1, 1], [0, 1]]}]


def test_a_declined_change_never_reaches_the_lab(fake: FakeLab):
    lab = Lab(fake, ask_before_changes=True)
    from weftai.testing import create_test_runtime

    from lumap_assistant.ops import LIMITS, registry

    test = create_test_runtime(registry(), lab, {"limits": LIMITS})

    async def go():
        first = await test.run_steps([{"id": "scan", "op": "scan.run"}])
        to_be_waiting(first, "scan")
        return await decide(test, first, "decline")

    second = asyncio.run(go())
    assert step_by_id(second, "scan")["status"] == "skipped"
    assert "/lab/scan" not in fake.paths()


def test_checks_and_reads_never_ask(fake: FakeLab):
    lab = Lab(fake, ask_before_changes=True)
    result, _ = run_steps(lab, [
        {"id": "c", "op": "check.outline", "input": {"projector": "left", "surfaces": ["box"]}},
        {"id": "p", "op": "check.projector", "input": {"projector": "left"}},
        {"id": "s", "op": "surfaces.find"},
    ])
    assert result["ok"] and not result["pending"], result["text"]


def test_a_read_only_run_refuses_writes(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [{"id": "b", "op": "levels.balance"}], allowWrites=False)
    assert not result["ok"]
    assert not fake.actions


# ---------- plan validation ----------


def test_an_unknown_operation_suggests_the_nearest(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [{"id": "x", "op": "surface.find"}])
    assert not result["ok"]
    assert "surfaces.find" in result["text"]
    assert fake.requests == []


def test_a_wrong_input_is_refused_before_anything_runs(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "photo", "op": "camera.photo"},
        {"id": "near", "op": "scan.closeup", "input": {"projector": "left", "box": [1, 2, 3]}},
    ])
    assert not result["ok"]
    assert "box" in result["text"]
    assert fake.requests == []


def test_a_reference_to_a_later_step_is_refused(lab: Lab, fake: FakeLab):
    result, _ = run_steps(lab, [
        {"id": "fix", "op": "surfaces.applyCorrection", "input": {"check": "$check"}},
    ])
    assert not result["ok"]
    assert "check" in result["text"]
    assert fake.requests == []

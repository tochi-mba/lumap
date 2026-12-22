"""The TouchDesigner starter script, run against a stand-in for TouchDesigner.

TouchDesigner is not here, so the stand-in knows only what the script may use: the operators and
their settings as Derivative's pages name them (docs.derivative.ca, read on 22 December 2026 for
the 2025 builds). A setting that is not on the operator's page fails, as it would there.
"""

from __future__ import annotations

import contextlib
import io
import json
import math
import tempfile
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "examples" / "touchdesigner-starter" / "lumap_touchdesigner.py"

SIZE = "outputresolution resolutionw resolutionh format"
LAYERS = "operand size prefit"
# Operator: its settings, from https://docs.derivative.ca/<page>.
PAGES = {
    "baseCOMP": "",  # Base_COMP
    "tableDAT": "",  # Table_DAT
    "textDAT": "",  # Text_DAT
    "oscinDAT": "active port address callbacks maxlines clamp",  # OSC_In_DAT
    "oscoutDAT": "active address port",  # OSC_Out_DAT
    "dattoCHOP": "dat output firstrow firstcolumn",  # DAT_to_CHOP
    "circleTOP": (  # Circle_TOP
        "radiusx radiusy radiusunit centerx centery centerunit fillcolorr fillcolorg fillcolorb "
        "fillalpha bgcolorr bgcolorg bgcolorb bgalpha " + SIZE
    ),
    "compositeTOP": f"{LAYERS} {SIZE}",  # Composite_TOP
    "overTOP": f"size prefit {SIZE}",  # Over_TOP
    "selectTOP": f"top {SIZE}",  # Select_TOP
    "constantTOP": f"colorr colorg colorb alpha {SIZE}",  # Constant_TOP
    "moviefileinTOP": f"file reloadpulse {SIZE}",  # Movie_File_In_TOP
    "syphonspoutoutTOP": f"active sendername {SIZE}",  # Syphon_Spout_Out_TOP
}
# The values a menu takes, from the same pages.
MENUS = {
    "outputresolution": {"custom"},
    "format": {"rgba8fixed"},
    "output": {"single", "chanperrow", "chanpercol", "chanpervalue"},
    "firstrow": {"ignored", "names", "values"},
    "firstcolumn": {"ignored", "names", "values"},
    "operand": {"add", "maximum", "over"},
    "size": {"input1", "input2"},
    "prefit": {"fill"},
}
UNITS = ["Pixels", "Fraction (0-1)", "Fraction Aspect (0-1 considering aspect ratio)"]


class Par:
    def __init__(self, name):
        self.name, self._val, self._expr = name, None, None
        self.menuLabels = UNITS if name.endswith("unit") else None
        self.menuIndex, self.pulses = None, 0

    @property
    def val(self):
        return self._val

    @val.setter
    def val(self, value):
        if self.name in MENUS and value not in MENUS[self.name]:
            raise AssertionError(f"{self.name} has no choice {value!r}")
        self._val, self._expr = value, None

    @property
    def expr(self):
        return self._expr

    @expr.setter
    def expr(self, text):
        self._expr = text

    def pulse(self):
        self.pulses += 1


class Pars:
    def __init__(self, names):
        self.__dict__.update({name: Par(name) for name in names})

    def __getitem__(self, name):
        return self.__dict__.get(name)


class Cell:
    def __init__(self, val):
        self.val = str(val)


class Op:
    def __init__(self, kind, name, parent):
        self.kind, self.name, self._parent = kind, name, parent
        self.par = Pars(PAGES[kind].split())
        self.isCOMP = kind.endswith("COMP")
        self.children, self.rows, self.wires, self.sent = {}, [], {}, []
        self.nodeX = self.nodeY = 0
        self.viewer, self.text = False, ""

    @property
    def path(self):
        return f"{self._parent.path}/{self.name}" if self._parent else ""

    @property
    def inputConnectors(self):
        def connector(i):
            return types.SimpleNamespace(connect=lambda other: self.wires.__setitem__(i, other))

        return [connector(i) for i in range(4)]

    def parent(self):
        return self._parent

    def op(self, name):
        return self.children.get(name)

    def create(self, kind, name):
        assert name not in self.children, f"{name} was made twice"
        self.children[name] = Op(kind, name, self)
        return self.children[name]

    # A table.
    def clear(self):
        self.rows = []

    def row(self, name):
        return next((r for r in self.rows if r[0].val == name), None)

    def appendRow(self, cells):
        self.rows.append([Cell(c) for c in cells])

    def __setitem__(self, where, value):
        name, column = where
        self.row(name)[column] = Cell(value)

    def sendOSC(self, address, *values):
        self.sent.append((address, *values))


class StarterTests(unittest.TestCase):
    def setUp(self):
        self.project = Op("baseCOMP", "project1", None)
        self.me = self.project.create("textDAT", "text1")
        self.source = SCRIPT.read_text(encoding="utf-8")

    def run_script(self, kit="", free=False):
        source = self.source.replace('\nKIT = ""\n', f"\nKIT = {json.dumps(str(kit))}\n", 1)
        around = {
            "me": self.me,
            "app": types.SimpleNamespace(build="2025.33550"),
            "licenses": types.SimpleNamespace(isNonCommercial=free),
        }
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            # Names a script makes may land apart from the ones it is given.
            exec(compile(source, str(SCRIPT), "exec"), around, {})
        self.lumap = self.project.op("lumap")
        return said.getvalue()

    def hear(self, address, *args):
        module = {}
        exec(self.lumap.op("from_lumap_callbacks").text, module)
        ears = self.lumap.op("from_lumap")
        module["onReceiveOSC"](ears, 0, "", b"", 0.0, address, list(args), None)

    def room(self):
        return {r[0].val: float(r[1].val) for r in self.lumap.op("room_table").rows}

    def value(self, node, name):
        """A setting's value now, with its expression worked out."""
        par = self.lumap.op(node).par[name]
        if par.expr is None:
            return par.val
        room = self.room()
        names = {
            "op": lambda _: room,
            "math": math,
            "absTime": types.SimpleNamespace(seconds=0.0),
        }
        return eval(par.expr, names)

    def test_without_a_kit_the_picture_goes_out_and_the_script_says_how_to_get_one(self):
        said = self.run_script()
        self.assertNotIn("has no setting", said)
        self.assertIn("1920 x 1080", said)
        self.assertIn("Complete Game Kit", said)
        out = self.lumap.op("to_lumap")
        self.assertEqual(out.par.sendername.val, "lumap-game")
        wall = out.wires[0]
        self.assertEqual((wall.par.resolutionw.val, wall.par.resolutionh.val), (1920, 1080))
        self.assertEqual(wall.par.format.val, "rgba8fixed")
        self.assertIs(wall.wires[0], self.lumap.op("your_picture"))
        self.assertIs(self.lumap.op("your_picture").par.top.val, self.lumap.op("example"))
        self.assertEqual(self.lumap.op("from_lumap").par.port.val, 9001)
        self.assertIsNone(self.lumap.op("guide"))

    def test_a_kit_gives_the_size_the_name_the_port_and_the_plan(self):
        with tempfile.TemporaryDirectory() as folder:
            kit = Path(folder)
            stage = {
                "canvas_width": 3840,
                "canvas_height": 1080,
                "spout_sender": "my-wall",
                "osc_port": 9005,
            }
            (kit / "stage.json").write_text(json.dumps(stage), encoding="utf-8")
            (kit / "stage_template.png").write_bytes(b"")
            self.run_script(kit)
            wall = self.lumap.op("wall_picture")
            self.assertEqual((wall.par.resolutionw.val, wall.par.resolutionh.val), (3840, 1080))
            self.assertEqual(self.lumap.op("to_lumap").par.sendername.val, "my-wall")
            self.assertEqual(self.lumap.op("from_lumap").par.port.val, 9005)
            self.assertTrue(self.lumap.op("guide").par.file.val.endswith("stage_template.png"))
            # The guide is looked at and never sent.
            self.assertIs(self.lumap.op("to_lumap").wires[0], wall)
            self.assertNotIn(self.lumap.op("guide"), wall.wires.values())

            (kit / "room-backdrop.png").write_bytes(b"")
            said = self.run_script(kit, free=True)
            self.assertTrue(self.lumap.op("guide").par.file.val.endswith("room-backdrop.png"))
            self.assertEqual((wall.par.resolutionw.val, wall.par.resolutionh.val), (1280, 360))
            self.assertIn("1280 x 360", said)

    def test_a_kit_that_cannot_be_read_is_said_and_stops_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            said = self.run_script(folder)
        self.assertIn("stage.json could not be read", said)
        self.assertIsNotNone(self.lumap.op("to_lumap"))

    def test_running_it_again_keeps_the_picture_you_chose(self):
        self.run_script()
        mine = self.project.create("constantTOP", "mine")
        self.lumap.op("your_picture").par.top.val = mine
        self.hear("/lumap/zone/door", 0.5)
        before = set(self.lumap.children)
        self.run_script()
        self.assertIs(self.lumap.op("your_picture").par.top.val, mine)
        self.assertEqual(set(self.lumap.children), before)
        self.assertEqual(self.room()["zone_door"], 0.5)

    def test_something_else_called_lumap_is_left_alone(self):
        self.project.create("textDAT", "lumap")
        with self.assertRaisesRegex(RuntimeError, "Rename it"):
            self.run_script()

    def test_a_hand_is_where_it_is_and_stays_there_when_it_goes(self):
        self.run_script()
        self.hear("/lumap/stage/hand/0", 0.25, 0.1, 1.0, 1.0, 0.0, 0.9)
        room = self.room()
        # Near the top: lumap says 0.1 from above, TouchDesigner 0.9 from below.
        self.assertEqual((room["hand0_x"], room["hand0_y"]), (0.25, 0.9))
        self.assertAlmostEqual(self.value("hand_disc", "centerx"), -480)
        self.assertAlmostEqual(self.value("hand_disc", "centery"), 432)
        self.hear("/lumap/stage/hand/0", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        room = self.room()
        self.assertEqual(room["hand0_seen"], 0)
        self.assertEqual(room["hand0_pinch"], 0)
        self.assertEqual((room["hand0_x"], room["hand0_y"]), (0.25, 0.9))
        # With no hand the disc wanders, from the middle.
        self.assertAlmostEqual(self.value("hand_disc", "centerx"), 0)

    def test_the_beat_swells_the_disc_and_the_first_controller_moves_the_other(self):
        self.run_script()
        still = self.value("hand_disc", "radiusx")
        self.hear("/lumap/stage/audio/beat", 1.0)
        self.assertGreater(self.value("hand_disc", "radiusx"), still)
        self.assertEqual(self.value("controller_disc", "fillcolorr"), 0)
        self.hear("/lumap/player/1/here", 1.0)
        self.hear("/lumap/player/1/colour", 0.5, 0.25, 1.0)
        self.hear("/lumap/player/1/move", 1.0, -1.0)
        self.assertEqual(self.value("controller_disc", "fillcolorr"), 0.5)
        self.assertGreater(self.value("controller_disc", "centerx"), 0)
        self.assertLess(self.value("controller_disc", "centery"), 0)

    def test_touches_zones_and_presses_come_under_their_names(self):
        self.run_script()
        self.hear("/lumap/stage/touch/left door", 0.5, 0.5, 0.8, 1.0)
        self.hear("/lumap/stage/audio/bands", 0.8, 0.5, 0.3)
        self.hear("/lumap/gamepad/launch", 1.0)
        self.hear("/lumap/gamepad/launch", 1.0)
        self.hear("/lumap/not/known", 1.0)
        room = self.room()
        self.assertEqual((room["touch_left_door"], room["touch_left_door_strength"]), (1, 0.8))
        self.assertEqual((room["low"], room["mid"], room["high"]), (0.8, 0.5, 0.3))
        self.assertEqual(room["phone_launch"], 2)
        self.assertNotIn("-", room)

    def test_lumap_is_answered_when_it_says_hello(self):
        self.run_script()
        self.hear("/lumap/hello", 1.0)
        answer = self.lumap.op("answer_lumap")
        self.assertEqual(answer.sent, [("/game/hello", [1])])
        self.assertEqual((answer.par.address.val, answer.par.port.val), ("127.0.0.1", 9000))
        self.assertEqual(self.room()["lumap_hello"], 1)


if __name__ == "__main__":
    unittest.main()

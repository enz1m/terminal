"""Exercise a fresh English Terminal window on a private nested desktop."""

import os
import subprocess
import time
import unittest
from pathlib import Path

import pyatspi
from gi.repository import GLib


def descendants(node):
    yield node
    for child in node:
        yield from descendants(child)


class Keyboard(unittest.TestCase):
    def test_chrome_round_trip(self):
        outer = Path(os.environ["OUTER_WAYLAND"])
        self.assertTrue(outer.is_socket())
        self.assertTrue(
            outer.resolve().is_relative_to(Path(os.environ["TS_ROOT"]).resolve())
        )
        desktop = pyatspi.Registry.getDesktop(0)
        windows = [
            window for app in desktop for window in app if window.name == "Terminal"
        ]
        self.assertEqual(len(windows), 1)
        controls = list(descendants(windows[0]))
        context = GLib.MainContext.default()

        def press(*keys):
            subprocess.run(
                [
                    os.environ["VKEY"],
                    "d:42",
                    "u:42",
                    *(f"d:{key}" for key in keys),
                    *(f"u:{key}" for key in reversed(keys)),
                ],
                env=dict(os.environ, WAYLAND_DISPLAY=str(outer)),
                check=True,
                timeout=4,
            )
            end = time.monotonic() + 0.6
            while time.monotonic() < end:
                while context.pending():
                    context.iteration(False)
                time.sleep(0.005)
            focused = [
                (n.getRoleName(), n.name)
                for n in controls
                if n.getState().contains(pyatspi.STATE_FOCUSED)
            ]
            print(keys, focused, flush=True)
            self.assertEqual(len(focused), 1)
            return focused[0]

        grid = press(15)
        self.assertEqual(grid[0], "terminal")
        first = press(29, 64)
        self.assertNotEqual(first, grid)
        second = press(15)
        self.assertNotIn(second, (grid, first))
        self.assertEqual(press(42, 15), first)
        self.assertEqual(press(1), grid)
        last = press(29, 42, 64)
        self.assertNotEqual(last, grid)
        self.assertEqual(press(29, 64), grid)
        seen = set()
        for _ in range(len(controls)):
            target = press(29, 64)
            if target == grid:
                break
            self.assertNotIn(target, seen)
            seen.add(target)
        self.assertEqual(target, grid)
        self.assertIn(("button", "History"), seen)
        self.assertIn(("button", "Remote sessions"), seen)
        self.assertIn(("button", "Close"), seen)


if __name__ == "__main__":
    unittest.main()

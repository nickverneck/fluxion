"""Pure tests for native-capture labeling and desktop restoration contracts."""
from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path
from unittest import mock


SCRIPT = Path(__file__).with_name("variant-ui-capture.py")
SPEC = importlib.util.spec_from_file_location("variant_ui_capture", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CAPTURE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CAPTURE)


class SelectionSnapshotTests(unittest.TestCase):
    def setUp(self) -> None:
        self.valid_nodes = [
            {
                "name": "Return wire: Cu · AWG 12 · 2.00 m",
                "role": "tree item",
                "selected": True,
                "focused": True,
                "showing": True,
                "focusable": True,
                "extents": [19, 373, 208, 62],
            },
            {"name": "Properties for Return wire", "role": "heading"},
        ]

    def test_observed_role_and_inspector_are_recorded(self) -> None:
        result = CAPTURE.verify_selection_snapshot(self.valid_nodes, "Return wire")
        self.assertEqual(result["requested_role"], "Return wire")
        self.assertEqual(result["observed_role"], "Return wire")
        self.assertEqual(result["inspector_title"], "Properties for Return wire")
        self.assertTrue(result["selected_tree_item"]["selected"])

    def test_mismatched_role_is_rejected(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "requested 'Outbound wire'"):
            CAPTURE.verify_selection_snapshot(self.valid_nodes, "Outbound wire")

    def test_ambiguous_selected_items_are_rejected(self) -> None:
        nodes = self.valid_nodes + [
            {"name": "Battery: 48 V · 20 Ah", "role": "tree item", "selected": True}
        ]
        with self.assertRaisesRegex(RuntimeError, "exactly one selected"):
            CAPTURE.verify_selection_snapshot(nodes, "Return wire")

    def test_missing_selected_item_is_rejected(self) -> None:
        nodes = [
            {"name": "Return wire: Cu · AWG 12 · 2.00 m", "role": "tree item", "selected": False},
            self.valid_nodes[1],
        ]
        with self.assertRaisesRegex(RuntimeError, "exactly one selected"):
            CAPTURE.verify_selection_snapshot(nodes, "Return wire")

    def test_mismatched_inspector_is_rejected(self) -> None:
        nodes = [self.valid_nodes[0], {"name": "Properties for Outbound wire", "role": "heading"}]
        with self.assertRaisesRegex(RuntimeError, "matching inspector heading"):
            CAPTURE.verify_selection_snapshot(nodes, "Return wire")


class DesktopRestorationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.snapshot = {
            "active_workspace": {"name": "1"},
            "active_window": {"address": "0x1234"},
            "cursor": {"x": 364, "y": 146},
            "atspi_enabled": False,
            "clients": [
                {"class": "com.mitchellh.ghostty", "title": "~", "address": "0x1234"}
            ],
        }

    def test_restoration_dispatches_use_hyprland_lua_focus_and_cursor_last(self) -> None:
        dispatches = CAPTURE.restoration_dispatches(self.snapshot)
        self.assertEqual(
            dispatches,
            [
                (
                    "disable_window_rule",
                    "if ElectroCADVariantUiRule then "
                    "ElectroCADVariantUiRule:set_enabled(false) end",
                ),
                ("focus_workspace", 'hl.dispatch(hl.dsp.focus({workspace="1"}))'),
                (
                    "focus_window",
                    'hl.dispatch(hl.dsp.focus({window="address:0x1234"}))',
                ),
                ("restore_cursor", "hl.dispatch(hl.dsp.cursor.move({x=364,y=146}))"),
            ],
        )

    def test_missing_original_window_omits_window_focus_but_restores_cursor(self) -> None:
        snapshot = {**self.snapshot, "active_window": {"address": "0x0"}}
        names = [name for name, _ in CAPTURE.restoration_dispatches(snapshot)]
        self.assertEqual(names, ["disable_window_rule", "focus_workspace", "restore_cursor"])

    def test_cursor_attempted_even_when_workspace_and_window_focus_fail(self) -> None:
        calls = []

        def fake_hypr_eval(expression: str) -> None:
            calls.append(expression)
            if "dsp.focus" in expression:
                raise RuntimeError("synthetic focus failure")

        with mock.patch.object(CAPTURE, "hypr_eval", side_effect=fake_hypr_eval):
            errors = CAPTURE.restore_desktop(self.snapshot)
        self.assertEqual(len(errors), 2)
        self.assertEqual(len(calls), 4)
        self.assertIn("dsp.cursor.move", calls[-1])

    def test_desktop_and_accessibility_state_verify_when_restored(self) -> None:
        CAPTURE.verify_desktop_restored(self.snapshot, self.snapshot)

    def test_cursor_mismatch_is_reported(self) -> None:
        final = {**self.snapshot, "cursor": {"x": 1, "y": 2}}
        with self.assertRaisesRegex(RuntimeError, "cursor position"):
            CAPTURE.verify_desktop_restored(self.snapshot, final)

    def test_focus_mismatch_is_reported(self) -> None:
        final = {**self.snapshot, "active_window": {"address": "0xbeef"}}
        with self.assertRaisesRegex(RuntimeError, "focused window"):
            CAPTURE.verify_desktop_restored(self.snapshot, final)

    def test_workspace_mismatch_is_reported(self) -> None:
        final = {**self.snapshot, "active_workspace": {"name": "3"}}
        with self.assertRaisesRegex(RuntimeError, "active workspace"):
            CAPTURE.verify_desktop_restored(self.snapshot, final)

    def test_atspi_mismatch_is_reported(self) -> None:
        final = {**self.snapshot, "atspi_enabled": True}
        with self.assertRaisesRegex(RuntimeError, "AT-SPI enabled"):
            CAPTURE.verify_desktop_restored(self.snapshot, final)

    def test_client_set_mismatch_is_reported(self) -> None:
        final = {**self.snapshot, "clients": []}
        with self.assertRaisesRegex(RuntimeError, "desktop clients"):
            CAPTURE.verify_desktop_restored(self.snapshot, final)


if __name__ == "__main__":
    unittest.main()

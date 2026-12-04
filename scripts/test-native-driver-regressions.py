"""Deterministic regression tests for the acceptance driver, not native UI evidence."""

import importlib.util
from pathlib import Path
import unittest
import tempfile
from unittest.mock import Mock, patch

from native_ui_linux import LinuxDriver, Atspi, GLib
from native_acceptance_state import preferences_match, display_preferences_match


class Node:
    def __init__(self, identifier, *, showing=True, focused=False, role="entry"):
        self.identifier = identifier
        self.showing = showing
        self.focused = focused
        self.role = role

    def get_accessible_id(self):
        return self.identifier

    def get_role_name(self):
        return self.role

    def get_state_set(self):
        states = Mock()
        states.contains.side_effect = lambda state: {
            Atspi.StateType.SHOWING: self.showing,
            Atspi.StateType.FOCUSED: self.focused,
        }.get(state, False)
        return states


class FocusRegression(unittest.TestCase):
    def setUp(self):
        self.driver = LinuxDriver.__new__(LinuxDriver)

    def test_exact_focused_control_does_not_match_other_id(self):
        other = Node("other", focused=True)
        wanted = Node("upload-rate", focused=True)
        identity = self.driver.edit_identity(wanted)
        with patch.object(LinuxDriver, "elements", return_value=iter([other, wanted])):
            self.assertIs(self.driver.find_in([], {**identity, "focused": True}), wanted)

    def test_presence_lookup_can_find_offscreen_control(self):
        node = Node("upload-rate", showing=False)
        identity = self.driver.edit_identity(node)
        with patch.object(LinuxDriver, "elements", side_effect=lambda roots: iter([node])):
            self.assertIsNone(self.driver.find_in([], identity))
            self.assertIs(self.driver.find_in([], {**identity, "include_offscreen": True}), node)

    def test_focus_reacquires_instead_of_reading_invalidated_object(self):
        identity = {"id": "upload-rate", "role": "Edit", "exact_id": True}
        initial = Mock()
        initial.get_component_iface.return_value.grab_focus.return_value = True
        initial.get_state_set.side_effect = AssertionError("old node was read")
        replacement = Node("upload-rate", focused=True)
        with patch.object(self.driver, "activate_window") as activate, \
             patch.object(self.driver, "required", return_value=initial) as lookup, \
             patch.object(self.driver, "focused_edit", return_value=replacement) as verify:
            self.assertIs(self.driver.focus_edit(42, identity), replacement)
        activate.assert_called_once_with(42)
        lookup.assert_called_once_with(42, identity, False)
        verify.assert_called_once_with(42, identity)
        initial.get_component_iface.return_value.grab_focus.assert_called_once()

    def test_missing_semantic_id_is_not_accepted(self):
        with self.assertRaisesRegex(RuntimeError, "stable accessible ID"):
            self.driver.edit_identity(Node("", focused=True))


class RevealRegression(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import sys
        spec = importlib.util.spec_from_file_location("desktop_acceptance", Path(__file__).with_name("test-desktop-native.py"))
        cls.module = importlib.util.module_from_spec(spec)
        sys.modules[spec.name] = cls.module
        spec.loader.exec_module(cls.module)

    def test_native_catalog_matches_rust_english_fallback(self):
        import json
        from types import SimpleNamespace
        root = Path(__file__).resolve().parent.parent / "locales"
        harness = SimpleNamespace(catalogs={
            code: json.loads((root / code / "common.json").read_text(encoding="utf-8"))
            for code in ("fr", "en")
        })
        app = SimpleNamespace(locale="fr")
        lookup = lambda key: self.module.Acceptance.text(harness, app, key)
        self.assertEqual(lookup("preferences.manifest"), harness.catalogs["en"]["preferences"]["manifest"])
        self.assertEqual(lookup("preferences.chunk"), harness.catalogs["fr"]["preferences"]["chunk"])
        with self.assertRaises(KeyError):
            lookup("preferences.nonexistent_test_key")

    def test_collapsed_panel_expands_before_scrolling_for_target(self):
        app = object()
        harness = Mock()
        harness.find.side_effect = [None, {"selected": False}, {"selected": True}, {"offscreen": False}]
        self.module.Acceptance.reveal(harness, app, "key", "id", "toggle", "toggle-id")
        self.assertEqual(harness.find.call_args_list[0].kwargs, {"scroll": False})
        harness.press.assert_called_once_with(app, "toggle", "toggle-id", role="Button")
        self.assertEqual(harness.find.call_args_list[-1].kwargs, {"scroll": True})

    def test_expanded_panel_with_omitted_offscreen_control_is_not_toggled(self):
        harness = Mock()
        harness.find.side_effect = [None, {"selected": True}, {"offscreen": False}]
        self.module.Acceptance.reveal(harness, object(), "key", "id", "toggle", "toggle-id")
        harness.press.assert_not_called()

    def test_expanded_but_unreachable_control_still_fails(self):
        harness = Mock()
        harness.find.side_effect = [None, {"selected": True}, None]
        with self.assertRaisesRegex(AssertionError, "not reachable"):
            self.module.Acceptance.reveal(harness, object(), "key", "id", "toggle", "toggle-id")

    def test_unknown_selected_state_uses_existing_visible_scroll_path(self):
        harness = Mock()
        harness.find.side_effect = [None, {"enabled": True}, {"offscreen": False}]
        self.module.Acceptance.reveal(harness, object(), "key", "id", "toggle", "toggle-id")
        harness.press.assert_not_called()

    def test_source_chooser_uses_live_disclosure_before_scrolling(self):
        harness = Mock()
        path = Path("/fixture.txt")
        harness.text.return_value = "Open"
        harness.ui.return_value = {"chooser_pid": 77}
        harness.find.return_value = {"name": path.name}
        self.assertEqual(self.module.Acceptance.choose_source(harness, path), {"chooser_pid": 77})
        harness.reveal.assert_called_once_with(harness.sender, "sender.browseFile", "choose_send", "workspace.chooseSource", "choose-source")
        harness.press.assert_called_once_with(harness.sender, "sender.browseFile", "choose_send", role="Button")

    def test_visible_control_does_not_touch_disclosure(self):
        harness = Mock()
        harness.find.return_value = {"offscreen": False}
        self.module.Acceptance.reveal(harness, object(), "key", "id", "toggle", "toggle-id")
        harness.find.assert_called_once()
        harness.press.assert_not_called()


class VisualStateRegression(unittest.TestCase):
    def setUp(self):
        import importlib.util
        from pathlib import Path
        spec = importlib.util.spec_from_file_location("visual_evidence", Path(__file__).with_name("capture-visual-evidence.py"))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.verify = module.verify_functional_state

    def test_settings_requires_actual_persistence_and_visible_footer(self):
        reference = {"assertions": {"auto_copy_ticket": False, "save_acknowledged": True, "toast_visible": True}}
        native = {"assertions": {"auto_copy_ticket": False, "persisted": True, "save_footer_visible": True}}
        self.verify("settings-save-footer", reference, native)
        for field in ("persisted", "save_footer_visible"):
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                self.verify("settings-save-footer", reference, {"assertions": {**native["assertions"], field: False}})

    def test_invalid_ticket_requires_same_literal_and_actual_error(self):
        reference = {"assertions": {"input": "bad", "form_error_visible": True}}
        native = {"assertions": {"input": "bad", "native_value_confirmed": True, "error": "票据无效或已过期"}}
        self.verify("workspace-invalid-ticket", reference, native)
        for change in ({"input": "different"}, {"native_value_confirmed": False}, {"error": ""}):
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                self.verify("workspace-invalid-ticket", reference, {"assertions": {**native["assertions"], **change}})


class PersistenceRegression(unittest.TestCase):
    def test_incomplete_json_is_not_success_and_final_values_are_required(self):
        with tempfile.TemporaryDirectory() as directory:
            profile = Path(directory)
            config = profile / "config"
            config.mkdir()
            path = config / "preferences.json"
            expected = {"auto_copy_ticket": True, "relay": "disabled"}
            self.assertFalse(preferences_match(profile, expected))
            for partial in ("", "{", '{"auto_copy_ticket": true}', "[]", "null"):
                path.write_text(partial, encoding="utf-8")
                self.assertFalse(preferences_match(profile, expected))
            path.write_text('{"auto_copy_ticket": true, "relay": "disabled"}', encoding="utf-8")
            self.assertTrue(preferences_match(profile, expected))

    def test_missing_expected_key_does_not_match_null(self):
        with tempfile.TemporaryDirectory() as directory:
            profile = Path(directory)
            (profile / "config").mkdir()
            (profile / "config/preferences.json").write_text("{}", encoding="utf-8")
            self.assertFalse(preferences_match(profile, {"limit": None}))

    def test_display_preferences_must_both_match(self):
        with tempfile.TemporaryDirectory() as directory:
            profile = Path(directory)
            config = profile / "config"
            config.mkdir()
            self.assertFalse(display_preferences_match(profile, locale="fr", theme="light"))
            (config / "locale").write_text("fr", encoding="utf-8")
            (config / "theme").write_text("", encoding="utf-8")
            self.assertFalse(display_preferences_match(profile, locale="fr", theme="light"))
            (config / "theme").write_text("light", encoding="utf-8")
            self.assertTrue(display_preferences_match(profile, locale="fr", theme="light"))


class AtspiTextRegression(unittest.TestCase):
    def test_native_text_uses_explicit_text_interface_not_accessible_accessor(self):
        driver = LinuxDriver.__new__(LinuxDriver)
        node = Mock()
        iface = Mock()
        node.get_text_iface.return_value = iface
        iface.get_text.side_effect = AssertionError("Accessible.get_text is an interface accessor")
        with patch.object(driver, "required", return_value=node), patch.object(Atspi.Text, "get_text", return_value="native text") as read:
            self.assertEqual(driver.value_for(42, {"id": "upload-rate"}), "native text")
        read.assert_called_once_with(iface, 0, -1)
        iface.get_text.assert_not_called()


class ChooserRegression(unittest.TestCase):
    def setUp(self):
        self.driver = LinuxDriver.__new__(LinuxDriver)

    def test_chooser_must_be_gone_and_main_foreground(self):
        with patch.object(self.driver, "window", return_value="10"), patch("native_ui_linux.run") as run:
            run.side_effect = ["20"]
            self.assertFalse(self.driver.chooser_closed(42, "20", 77))
            run.side_effect = ["10", "20\n30"]
            self.assertFalse(self.driver.chooser_closed(42, "20", 77))
            run.side_effect = ["10", "30"]
            self.assertTrue(self.driver.chooser_closed(42, "20", 77))

    def test_click_requires_current_modal_and_in_bounds_enabled_button(self):
        from types import SimpleNamespace
        button = Mock()
        identity = ("20", 77, "Choose")
        rectangle = SimpleNamespace(x=120, y=240, width=80, height=30)
        geometry = {"screen_x": 100, "screen_y": 200, "width": 400, "height": 300}
        with patch.object(self.driver, "summary", return_value={"enabled": True, "offscreen": False}), \
             patch.object(Atspi.Component, "get_extents", return_value=rectangle), \
             patch("native_ui_linux.client_geometry", return_value=geometry), \
             patch.object(self.driver, "active_dialog", return_value=("21", 77, "Choose", None)), \
             patch("native_ui_linux.run") as run:
            with self.assertRaisesRegex(RuntimeError, "identity or foreground"):
                self.driver.click_chooser_button(42, identity, button)
            run.assert_not_called()
            self.driver.active_dialog.return_value = (*identity, None)
            self.driver.click_chooser_button(42, identity, button)
            run.assert_called_once_with("xdotool", "mousemove", "160", "255", "click", "1")
            rectangle.x = 600
            with self.assertRaisesRegex(RuntimeError, "outside"):
                self.driver.click_chooser_button(42, identity, button)
            self.assertEqual(run.call_count, 1)


if __name__ == "__main__":
    unittest.main()

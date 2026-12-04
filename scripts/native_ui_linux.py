"""Linux AT-SPI driver for real desktop acceptance in an isolated X11 session."""

from __future__ import annotations

from collections import deque
from datetime import datetime, timezone
import faulthandler
import json
import os
from pathlib import Path
import signal
import subprocess
import time
import uuid

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib  # noqa: E402

from native_x11 import client_geometry, clipboard_owner


def run(*args: str, timeout: float = 8, check: bool = True) -> str:
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout, check=check).stdout.strip()


class LinuxDriver:
    role_names = {
        "push button": "Button", "button": "Button", "text": "Edit", "entry": "Edit",
        "password text": "Edit", "label": "Text", "static": "Text",
        "combo box": "ComboBox", "check box": "CheckBox", "toggle button": "CheckBox",
    }
    evidence_metadata = {
        "accessibility": "AT-SPI; desktop registration cache retained; application cache limited to PARENT|CHILDREN; live names, roles, states and interfaces",
        "upstream_limitation": "accesskit_atspi_common 0.19.1 can report raw ENABLED for a disabled button",
        "effective_enabled": "For action controls: raw_enabled AND live Action.get_n_actions() > 0; raw_enabled and action_count are retained separately",
        "empty_edit": "Only explicit inspect_empty_edit performs the reversible real input probe; ordinary clipboard reads do not certify empty text",
        "input": "set_text resolves fresh native nodes by PID and exact accessible ID after focus/input changes and verifies exact text; attempt_text delegates result verification to the case",
        "request_deadline_seconds": 25,
        "native_stack_dump_seconds": 20,
        "request_deadline": "SIGALRM bounds Python dispatch; individual AT-SPI calls retain their 1500ms timeout; each request is journaled without input values",
        "request_deadline_limitation": "The signal is handled when Python regains control; it cannot hard-interrupt a nonreturning native C call",
    }

    def __init__(self, output: Path):
        if os.environ.get("ALTER_SENDMER_NATIVE_PRIVATE_SESSION") != "1":
            raise RuntimeError("Linux native automation requires test-desktop-native-linux.sh and its private D-Bus/XDG session")
        self.output = output
        self.request_sequence = 0
        self.request_journal = None
        self.clipboard: subprocess.Popen | None = None
        self.windows: dict[int, str] = {}
        self.wm_log = (output / "openbox.log").open("wb")
        self.wm = subprocess.Popen(["openbox", "--sm-disable"], stdout=self.wm_log, stderr=subprocess.STDOUT)
        time.sleep(0.3)
        if self.wm.poll() is not None:
            self.wm_log.close()
            raise RuntimeError("The private native acceptance window manager did not start")
        try:
            self.a11y_bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
            self.a11y_previous = self.a11y_status()
            self.set_a11y_status(True)
            if self.a11y_status() is not True:
                raise RuntimeError("The private AT-SPI bus did not enable accessibility")
            Atspi.init()
            Atspi.set_timeout(1500, 1500)
            self.stack_log = (output / "native-driver-stacks.log").open("a", encoding="utf-8")
        except BaseException:
            try:
                if hasattr(self, "a11y_previous"):
                    self.set_a11y_status(self.a11y_previous)
            finally:
                self.wm.terminate()
                try:
                    self.wm.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    self.wm.kill()
                    self.wm.wait(timeout=3)
                self.wm_log.close()
            raise

    def a11y_status(self) -> bool:
        return self.a11y_bus.call_sync(
            "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Get",
            GLib.Variant("(ss)", ("org.a11y.Status", "IsEnabled")), None,
            Gio.DBusCallFlags.NONE, 5000, None,
        ).unpack()[0]

    def set_a11y_status(self, enabled: bool) -> None:
        self.a11y_bus.call_sync(
            "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
            GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", enabled))), None,
            Gio.DBusCallFlags.NONE, 5000, None,
        )

    @staticmethod
    def pump() -> None:
        context = GLib.MainContext.default()
        for _ in range(100):
            if not context.pending():
                break
            context.iteration(False)

    def roots(self, pid: int | None = None) -> list:
        self.stage("roots/pump")
        self.pump()
        self.stage("roots/get_desktop")
        desktop = Atspi.get_desktop(0)
        # Preserve the registry/children path used by successful native runs.
        # The application mask below excludes all dynamic properties: old
        # state/interface cache bits cannot satisfy libatspi's mask check.
        roots = []
        self.stage("roots/desktop_child_count")
        for index in range(desktop.get_child_count()):
            self.stage("roots/desktop_child", child_index=index)
            child = desktop.get_child_at_index(index)
            self.stage("roots/application_pid", child_index=index)
            if child is not None and (pid is None or child.get_process_id() == pid):
                self.stage("roots/application_structure_cache", child_index=index)
                child.set_cache_mask(Atspi.Cache.PARENT | Atspi.Cache.CHILDREN)
                roots.append(child)
        self.stage("roots/ready", applications=len(roots))
        return roots

    def stage(self, name: str, **extra) -> None:
        if self.request_journal is not None:
            self.request_journal("stage", stage=name, **extra)

    @staticmethod
    def elements(roots):
        count, pending = 0, deque(roots)
        while pending and count < 3000:
            element = pending.popleft()
            if element is None:
                continue
            count += 1
            yield element
            try:
                for index in range(element.get_child_count()):
                    pending.append(element.get_child_at_index(index))
            except GLib.Error:
                continue

    @staticmethod
    def summary(element) -> dict:
        states = element.get_state_set()
        role = element.get_role_name()
        raw_enabled = states.contains(Atspi.StateType.ENABLED)
        action = element.get_action_iface()
        action_count = action.get_n_actions() if action is not None else 0
        needs_action = role in ("push button", "button", "check box", "toggle button", "combo box")
        result = {
            "name": element.get_name() or "", "id": element.get_accessible_id() or "",
            "role": LinuxDriver.role_names.get(role, role), "native_role": role,
            # accesskit_atspi_common 0.19.1 reports ENABLED even for disabled
            # buttons. NSH removes their Click/Focus actions. Keep both facts;
            # never claim that the incorrect upstream ENABLED bit was fixed.
            "raw_enabled": raw_enabled, "action_count": action_count,
            "enabled": raw_enabled and (action_count > 0 if needs_action else True),
            "enabled_basis": "raw_enabled_and_live_action" if needs_action else "raw_enabled",
            "offscreen": not states.contains(Atspi.StateType.SHOWING),
            "focused": states.contains(Atspi.StateType.FOCUSED),
            "selected": states.contains(Atspi.StateType.SELECTED),
            "states": [state.value_nick for state in states.get_states()],
        }
        if role in ("check box", "toggle button"):
            state = Atspi.StateType.PRESSED if role == "toggle button" else Atspi.StateType.CHECKED
            result["checked"] = states.contains(state)
        return result

    def find_in(self, roots, match: dict):
        matches, identified = [], []
        occurrence = match.get("occurrence", 0)
        for element in self.elements(roots):
            try:
                # Filter identity before requesting live states/interfaces.
                # Most traversed nodes cannot match this specific control.
                identifier = element.get_accessible_id() or ""
                exact_id = bool(match.get("id") and match["id"] == identifier)
                if not exact_id and not match.get("name") and not match.get("contains"):
                    continue
                if match.get("name") or match.get("contains"):
                    name = element.get_name() or ""
                    if match.get("name") and match["name"] != name:
                        continue
                    if match.get("contains") and match["contains"] not in name:
                        continue
                native_role = element.get_role_name()
                role = self.role_names.get(native_role, native_role)
                if match.get("role") and match["role"] != role:
                    continue
                if match.get("exact_id") and not exact_id:
                    continue
                states = element.get_state_set()
                if not match.get("include_offscreen") and not states.contains(Atspi.StateType.SHOWING):
                    continue
                if match.get("focused") and not states.contains(Atspi.StateType.FOCUSED):
                    continue
                control = match.get("control")
                if control:
                    if control == "choice" and role != "ComboBox":
                        continue
                    if control == "toggle" and native_role not in ("check box", "toggle button"):
                        continue
                    action = element.get_action_iface()
                    if action is None or action.get_n_actions() == 0:
                        continue
                if exact_id:
                    identified.append(element)
                    if len(identified) > occurrence:
                        return identified[occurrence]
                matches.append(element)
                if not match.get("id") and len(matches) > occurrence:
                    return matches[occurrence]
            except GLib.Error:
                continue
        candidates = identified or matches
        return candidates[occurrence] if len(candidates) > occurrence else None

    def window(self, pid: int) -> str:
        if pid not in self.windows:
            candidates = run("xdotool", "search", "--onlyvisible", "--pid", str(pid), check=False)
            for window in candidates.split():
                if run("xdotool", "getwindowname", window, check=False) == "AlterSendmer":
                    self.windows[pid] = window
                    break
        if pid not in self.windows:
            raise RuntimeError("The native PID has no visible AlterSendmer X11 client")
        return self.windows[pid]

    def activate_window(self, pid: int) -> None:
        run("xdotool", "windowactivate", "--sync", self.window(pid))

    def scroll(self, pid: int, upward: bool) -> None:
        bounds = client_geometry(self.window(pid))
        self.activate_window(pid)
        run("xdotool", "mousemove", str(bounds["screen_x"] + bounds["width"] * 3 // 4),
            str(bounds["screen_y"] + bounds["height"] // 2))
        run("xdotool", "click", "--repeat", "3", "--delay", "15", "4" if upward else "5")

    def find(self, pid: int, match: dict, scroll: bool = True):
        element = self.find_in(self.roots(pid), match)
        if element is not None or not scroll:
            return element
        for _ in range(12):
            self.scroll(pid, True)
        for _ in range(36):
            element = self.find_in(self.roots(pid), match)
            if element is not None:
                return element
            self.scroll(pid, False)
            time.sleep(0.06)
        return None

    def required(self, pid: int, match: dict, scroll: bool = True):
        element = self.find(pid, match, scroll)
        if element is None:
            raise RuntimeError(f"Native AT-SPI control unavailable: {match}")
        return element

    def activate(self, pid: int, element) -> None:
        if not self.summary(element)["enabled"]:
            raise RuntimeError("The requested native control is disabled")
        action = element.get_action_iface()
        if action is not None:
            count = action.get_n_actions()
            preferred = [index for index in range(count) if action.get_action_name(index).lower() in ("click", "press", "activate", "toggle", "select")]
            for index in preferred or list(range(count)):
                if action.do_action(index):
                    self.pump()
                    return
        component = element.get_component_iface()
        if component is None or not component.grab_focus():
            raise RuntimeError("The native control has neither an Action nor keyboard focus")
        self.activate_window(pid)
        run("xdotool", "key", "--clearmodifiers", "space")

    @staticmethod
    def edit_identity(element) -> dict:
        # NSH may recreate accessible nodes after focus/input updates. Save
        # the semantic ID, not an AT-SPI object path or a stale state snapshot.
        identifier = element.get_accessible_id() or ""
        if not identifier or LinuxDriver.role_names.get(element.get_role_name()) != "Edit":
            raise RuntimeError("Native editable control requires a stable accessible ID")
        return {"id": identifier, "role": "Edit", "exact_id": True}

    def focused_edit(self, pid: int, identity: dict):
        deadline = time.monotonic() + 2
        while time.monotonic() < deadline:
            self.pump()
            element = self.find_in(self.roots(pid), {**identity, "focused": True})
            if element is not None:
                return element
            time.sleep(0.03)
        raise RuntimeError("The requested native input is not focused")

    def focus_edit(self, pid: int, identity: dict):
        self.activate_window(pid)
        # Resolve after foreground activation, which can invalidate the old
        # object. Request focus once, then verify a newly resolved live node.
        element = self.required(pid, identity, False)
        component = element.get_component_iface()
        if component is None or not component.grab_focus():
            raise RuntimeError("The native input did not accept focus")
        return self.focused_edit(pid, identity)

    def restore_clipboard(self, original_owner: int, original: bytes) -> None:
        if original_owner:
            self.clipboard_write(original)
            if self.clipboard_read() != original:
                raise RuntimeError("The clipboard content was not restored after reading native input")
        else:
            clipboard_owner(clear=True)
            if clipboard_owner():
                raise RuntimeError("The previously empty clipboard selection was not restored")

    def value(self, pid: int, element) -> str:
        return self.value_for(pid, self.edit_identity(element))

    def value_for(self, pid: int, identity: dict, *, retain_focus: bool = False) -> str:
        element = self.focused_edit(pid, identity) if retain_focus else self.required(pid, identity, False)
        text = element.get_text_iface()
        if text is not None:
            return Atspi.Text.get_text(text, 0, -1)
        if self.summary(element)["role"] != "Edit":
            raise RuntimeError("The native control has no readable Text interface")
        # NSH 0.7.2 supplies AccessKit Node.value without TextRuns, so its Linux
        # entries have no AT-SPI Text interface. Read a real nonempty selection.
        # An unchanged clipboard is ambiguous for an empty field and must fail.
        original_owner = clipboard_owner()
        original = self.clipboard_read() if original_owner else b""
        marker = f"alter-sendmer-read-probe-{uuid.uuid4()}".encode("ascii")
        try:
            if retain_focus:
                self.focused_edit(pid, identity)
            else:
                self.focus_edit(pid, identity)
            self.clipboard_write(marker)
            run("xdotool", "key", "--clearmodifiers", "ctrl+a", "ctrl+c")
            deadline = time.monotonic() + 2
            while time.monotonic() < deadline:
                self.pump()
                copied = self.clipboard_read()
                if copied != marker:
                    self.focused_edit(pid, identity)
                    if not copied:
                        raise RuntimeError("An empty input requires a native Text interface or the explicit reversible empty-input probe")
                    return copied.decode("utf-8")
                time.sleep(0.05)
            raise RuntimeError("AT-SPI exposes no Text interface and copying did not produce text; an empty value cannot be confirmed")
        finally:
            self.restore_clipboard(original_owner, original)

    def inspect_empty_edit(self, pid: int, request: dict) -> dict:
        if request["match"].get("id") != "receive-ticket" or not request.get("disabled_match"):
            raise RuntimeError("The reversible empty-input probe is restricted to receive-ticket with its receive action")
        element = self.required(pid, request["match"])
        if self.summary(element)["role"] != "Edit" or not element.get_state_set().contains(Atspi.StateType.EDITABLE):
            raise RuntimeError("The reversible probe requires the real editable receive-ticket input")
        identity = self.edit_identity(element)
        initial_primary = self.required(pid, request["disabled_match"])
        if self.summary(initial_primary)["enabled"]:
            raise RuntimeError("The empty-input probe requires an initially disabled receive action")
        original_owner = clipboard_owner()
        original = self.clipboard_read() if original_owner else b""
        marker = f"native-empty-edit-{uuid.uuid4()}".encode("ascii")
        pasted, before, restored = False, None, False
        try:
            self.focus_edit(pid, identity)
            run("xdotool", "key", "--clearmodifiers", "ctrl+End")
            self.clipboard_write(marker)
            marker_owner = clipboard_owner()
            run("xdotool", "key", "--clearmodifiers", "--delay", "100", "ctrl+v")
            pasted = True
            run("xdotool", "key", "--clearmodifiers", "--delay", "100", "ctrl+a", "ctrl+c")
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                self.pump()
                # Empty original content copies exactly the insertion marker.
                # Require ownership to move from our xclip to the application,
                # so an unchanged marker cannot stand in for a real copy.
                if clipboard_owner() != marker_owner:
                    copied = self.clipboard_read()
                    self.focused_edit(pid, identity)
                    if not copied.endswith(marker):
                        raise RuntimeError("The native copy did not confirm the appended unique marker")
                    before = copied[:-len(marker)]
                    break
                time.sleep(0.05)
            if before is None:
                raise RuntimeError("The reversible empty-input probe did not observe a real application copy")
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                self.pump()
                primary = self.find(pid, request["disabled_match"], False)
                if primary is not None and self.summary(primary)["enabled"]:
                    break
                time.sleep(0.05)
            else:
                raise RuntimeError("The real receive action never became enabled after the confirmed marker edit")
        finally:
            try:
                if pasted:
                    self.focus_edit(pid, identity)
                    run("xdotool", "key", "--clearmodifiers", "ctrl+z")
                    deadline = time.monotonic() + 3
                    while time.monotonic() < deadline:
                        self.pump()
                        control = self.find(pid, request["disabled_match"], False)
                        if before == b"" and control is not None and not self.summary(control)["enabled"]:
                            restored = True
                            break
                        if before and self.value_for(pid, identity, retain_focus=True).encode("utf-8") == before:
                            restored = True
                            break
                        time.sleep(0.05)
                    if not restored:
                        raise RuntimeError("Undo did not confirm restoration of the editable input and disabled receive action")
            finally:
                self.restore_clipboard(original_owner, original)
        return {
            "empty": before == b"", "original_utf8_bytes": len(before),
            "mechanism": "Native Ctrl+End / unique-marker paste / Ctrl+A+C / clipboard ownership change / Ctrl+Z",
            "real_edit_performed": True, "undo_restored": restored, "clipboard_restored": True,
            "host_state_sequence": ["disabled", "enabled after marker", "disabled after undo"],
            "limitation": "The probe temporarily emits real input changes; absence of old transfer state must be checked before invoking it",
        }

    def set_text(self, pid: int, element, value: str) -> dict:
        if value == "" and element.get_text_iface() is None:
            raise RuntimeError("This input has no native readable empty value; use explicit attempt_text followed by inspect_empty_edit")
        return self.edit_text(pid, element, value, verify_accepted=True)

    def edit_text(self, pid: int, element, value: str, *, verify_accepted: bool) -> dict:
        identity = self.edit_identity(element)
        original_owner = clipboard_owner()
        original = self.clipboard_read() if original_owner else b""
        mechanism = "Native Ctrl+A / clipboard paste" if value else "Native Ctrl+A / BackSpace"
        try:
            self.focus_edit(pid, identity)
            if value:
                self.clipboard_write(value)
                run("xdotool", "key", "--clearmodifiers", "--delay", "100", "ctrl+a", "ctrl+v")
            else:
                run("xdotool", "key", "--clearmodifiers", "--delay", "100", "ctrl+a", "BackSpace")
            # Keep the paste source intact while native input events settle.
            # A rejected edit cannot be certified by its unchanged old value.
            settle = time.monotonic() + 1
            while time.monotonic() < settle:
                self.focused_edit(pid, identity)
                time.sleep(0.04)
            if verify_accepted:
                deadline = time.monotonic() + 3
                while time.monotonic() < deadline:
                    self.focused_edit(pid, identity)
                    observed = self.value_for(pid, identity, retain_focus=True)
                    self.focused_edit(pid, identity)
                    if observed == value:
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError("The complete native input value did not match the requested accepted edit")
        finally:
            self.restore_clipboard(original_owner, original)
        if not verify_accepted:
            return {
                "dispatched": True, "accepted": None, "confirmed_value": None,
                "verification_delegated": True, "focus_confirmed": True,
                "clipboard_restored": True, "input_mechanism": mechanism,
                "bounded_settle_ms": 1000,
            }
        return {
            "dispatched": True, "accepted": True, "exact_native_value_confirmed": True,
            "confirmed_utf8_bytes": len(value.encode("utf-8")), "focus_confirmed": True,
            "clipboard_restored": True, "input_mechanism": mechanism,
        }

    @staticmethod
    def clipboard_read() -> bytes:
        return subprocess.run(["xclip", "-selection", "clipboard", "-o"], capture_output=True, timeout=3, check=True).stdout

    def clipboard_write(self, value: str | bytes) -> None:
        encoded = value.encode("utf-8") if isinstance(value, str) else value
        if self.clipboard is not None and self.clipboard.poll() is None:
            self.clipboard.terminate()
            self.clipboard.wait(timeout=3)
        self.clipboard = subprocess.Popen(
            ["xclip", "-selection", "clipboard", "-quiet"], stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        self.clipboard.stdin.write(encoded)
        self.clipboard.stdin.close()
        deadline = time.monotonic() + 2
        while time.monotonic() < deadline:
            if self.clipboard.poll() is not None:
                raise RuntimeError("The owned clipboard writer exited before taking ownership")
            try:
                if self.clipboard_read() == encoded:
                    return
            except subprocess.CalledProcessError:
                pass
            time.sleep(0.03)
        raise RuntimeError("The owned clipboard writer did not publish its text")

    def active_dialog(self, pid: int):
        """Resolve the foreground chooser, including a separate GTK portal PID."""
        window = run("xdotool", "getactivewindow", check=False)
        if not window or window == self.window(pid):
            return None
        owner = run("xdotool", "getwindowpid", window, check=False)
        title = run("xdotool", "getwindowname", window, check=False)
        if not owner.isdecimal() or not title:
            return None
        owner_pid = int(owner)
        # A dialog from the other test instance must never be operated.
        if owner_pid != pid:
            try:
                executable = Path(os.readlink(f"/proc/{owner_pid}/exe")).name
            except OSError:
                return None
            if executable != "xdg-desktop-portal-gtk":
                return None
        for element in self.elements(self.roots(owner_pid)):
            try:
                if element.get_role() in (Atspi.Role.FILE_CHOOSER, Atspi.Role.DIALOG) and element.get_name() == title and not self.summary(element)["offscreen"]:
                    if run("xdotool", "getactivewindow", check=False) == window:
                        return window, int(owner), title, element
            except GLib.Error:
                continue
        return None

    def chooser_closed(self, pid: int, window: str, owner: int) -> bool:
        # Action success is not modal dismissal. Require the original window
        # to disappear and the intended main window to regain the foreground.
        if run("xdotool", "getactivewindow", check=False) != self.window(pid):
            return False
        visible = run("xdotool", "search", "--onlyvisible", "--pid", str(owner), check=False)
        return window not in visible.split()

    def wait_chooser_closed(self, pid: int, window: str, owner: int, seconds: float) -> bool:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if self.chooser_closed(pid, window, owner):
                return True
            time.sleep(0.08)
        return False

    def click_chooser_button(self, pid: int, identity: tuple, button) -> None:
        window, owner, title = identity
        state = self.summary(button)
        if not state["enabled"] or state["offscreen"]:
            raise RuntimeError("The native chooser acceptance button is not enabled and visible")
        component = button.get_component_iface()
        if component is None:
            raise RuntimeError("The native chooser acceptance button has no screen geometry")
        bounds = Atspi.Component.get_extents(component, Atspi.CoordType.SCREEN)
        geometry = client_geometry(window)
        x, y = bounds.x + bounds.width // 2, bounds.y + bounds.height // 2
        if (bounds.width <= 0 or bounds.height <= 0 or
                not geometry["screen_x"] <= x < geometry["screen_x"] + geometry["width"] or
                not geometry["screen_y"] <= y < geometry["screen_y"] + geometry["height"]):
            raise RuntimeError("The native chooser acceptance button is outside the verified modal client")
        current = self.active_dialog(pid)
        if current is None or current[:3] != identity:
            raise RuntimeError("Native chooser identity or foreground changed before click")
        run("xdotool", "mousemove", str(x), str(y), "click", "1")

    def dialog(self, pid: int, request: dict) -> dict:
        deadline = time.monotonic() + 12
        observed = None
        while time.monotonic() < deadline and observed is None:
            observed = self.active_dialog(pid)
            if observed is None:
                time.sleep(0.1)
        if observed is None:
            raise RuntimeError("A foreground native Linux file chooser did not appear on the private desktop")
        window, owner, title, _ = observed
        accepted = False

        def current_dialog():
            current = self.active_dialog(pid)
            if current is None or current[:3] != (window, owner, title):
                raise RuntimeError("Native chooser identity or foreground changed")
            return current[3]

        try:
            # The GTK location entry is created asynchronously by Ctrl+L.
            # Do not focus the dialog container itself or retain its old tree.
            current_dialog()
            run("xdotool", "key", "--clearmodifiers", "ctrl+l")
            deadline = time.monotonic() + 3
            entry = None
            while time.monotonic() < deadline:
                for element in self.elements([current_dialog()]):
                    try:
                        if element.get_state_set().contains(Atspi.StateType.FOCUSED) and element.get_editable_text_iface() is not None:
                            entry = element
                            break
                    except GLib.Error:
                        continue
                if entry is not None:
                    break
                time.sleep(0.08)
            if entry is None:
                raise RuntimeError("The foreground native file chooser location field is unavailable")
            path = str(Path(request["path"]).resolve())
            if not entry.get_editable_text_iface().set_text_contents(path):
                raise RuntimeError("The native file chooser rejected the fixture path")
            # Read back the live focused entry, never infer acceptance from
            # EditableText's return code alone.
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                confirmed = False
                for element in self.elements([current_dialog()]):
                    try:
                        if element.get_state_set().contains(Atspi.StateType.FOCUSED):
                            iface = element.get_text_iface()
                            if iface is not None and Atspi.Text.get_text(iface, 0, -1) == path:
                                confirmed = True
                                break
                    except GLib.Error:
                        continue
                if confirmed:
                    break
                time.sleep(0.08)
            else:
                raise RuntimeError("The foreground chooser did not read back the complete fixture path")
            # The GTK location entry handles Return to commit a typed path.
            # An accessibility button action can report true while leaving the
            # modal open (observed in CI). Submit the verified live field first.
            current_dialog()
            run("xdotool", "key", "--clearmodifiers", "Return")
            if self.wait_chooser_closed(pid, window, owner, 1.2):
                accepted = True
                return {"title": title, "kind": request["kind"], "mechanism": "Linux foreground GTK chooser / AT-SPI path readback / Return / verified modal dismissal", "chooser_pid": owner}
            # For a directory, Return may navigate rather than select. Use
            # the still-live chooser's real, visible acceptance button once.
            # For a file, do not replay a potentially in-flight submission.
            if request["kind"] != "directory":
                raise RuntimeError("The native file chooser did not close after submitting the verified location")
            accept = None
            for name in (request.get("accept", ""), "Open", "Select", "Select Folder", "Choose", "Save"):
                if name:
                    accept = self.find_in([current_dialog()], {"name": name, "role": "Button"})
                    if accept is not None:
                        break
            if accept is None:
                raise RuntimeError("The foreground native file chooser acceptance button is unavailable")
            self.click_chooser_button(pid, (window, owner, title), accept)
            if not self.wait_chooser_closed(pid, window, owner, 3):
                raise RuntimeError("The native directory chooser did not close after the acceptance click")
            accepted = True
            return {"title": title, "kind": request["kind"], "mechanism": "Linux foreground GTK chooser / AT-SPI path readback / native button click / verified modal dismissal", "chooser_pid": owner}
        finally:
            # A failed chooser must not keep blocking unrelated test cases.
            # Cancel only the exact foreground chooser that we identified.
            if not accepted:
                current = self.active_dialog(pid)
                if current is not None and current[:3] == (window, owner, title):
                    run("xdotool", "key", "--clearmodifiers", "Escape")

    def request(self, request: dict):
        self.request_sequence += 1
        started = time.monotonic()
        match = request.get("match", {})
        identity = {
            "request_id": self.request_sequence, "op": request["op"], "pid": request.get("pid"),
            "target_id": match.get("id"), "target_role": match.get("role"),
        }

        def journal(phase: str, **extra) -> None:
            event = {
                **identity, "phase": phase, "at_utc": datetime.now(timezone.utc).isoformat(),
                "elapsed_ms": round((time.monotonic() - started) * 1000), **extra,
            }
            with (self.output / "native-driver-requests.jsonl").open("a", encoding="utf-8") as stream:
                stream.write(json.dumps(event) + "\n")
                stream.flush()
                os.fsync(stream.fileno())

        def expired(_signum, _frame):
            raise TimeoutError(f"Linux native request exceeded 25 seconds: {identity}")

        previous_handler = signal.signal(signal.SIGALRM, expired)
        previous_timer = signal.setitimer(signal.ITIMER_REAL, 25)
        self.request_journal = journal
        try:
            faulthandler.dump_traceback_later(20, file=self.stack_log)
            journal("begin")
            result = self.dispatch(request)
            journal("returned")
            return result
        except BaseException as error:
            journal("error", error_type=type(error).__name__)
            raise
        finally:
            faulthandler.cancel_dump_traceback_later()
            self.request_journal = None
            signal.setitimer(signal.ITIMER_REAL, 0)
            signal.signal(signal.SIGALRM, previous_handler)
            if previous_timer[0] > 0:
                remaining = max(0.001, previous_timer[0] - (time.monotonic() - started))
                signal.setitimer(signal.ITIMER_REAL, remaining, previous_timer[1])

    def dispatch(self, request: dict):
        op, pid = request["op"], request.get("pid", 0)
        if op == "clipboard_write":
            self.clipboard_write(request["value"])
            return True
        if op == "clipboard_read":
            return self.clipboard_read().decode("utf-8")
        if op == "tree":
            items = []
            for element in self.elements(self.roots(pid)):
                item = self.summary(element)
                item["interfaces"] = list(element.get_interfaces())
                if len(item["name"]) > 100:
                    item["name"] = "[long native text redacted]"
                items.append(item)
            return items
        if op == "find":
            element = self.find(pid, request["match"], request.get("scroll", False))
            return self.summary(element) if element is not None else None
        if op == "activate":
            self.activate(pid, self.required(pid, request["match"]))
        elif op == "value":
            return self.value(pid, self.required(pid, request["match"]))
        elif op == "inspect_empty_edit":
            return self.inspect_empty_edit(pid, request)
        elif op == "set_text":
            return self.set_text(pid, self.required(pid, request["match"]), request["value"])
        elif op == "attempt_text":
            return self.edit_text(pid, self.required(pid, request["match"]), request["value"], verify_accepted=False)
        elif op == "keys":
            self.activate_window(pid)
            if request.get("match"):
                self.required(pid, request["match"]).get_component_iface().grab_focus()
            run("xdotool", "key", "--clearmodifiers", *request["keys_linux"])
        elif op == "select":
            self.activate(pid, self.required(pid, {**request["match"], "control": "choice"}))
            if request["match"].get("id") == "language-select":
                deadline = time.monotonic() + 5
                search = None
                while time.monotonic() < deadline:
                    search = self.find(pid, {"id": "language-search", "role": "Edit"}, False)
                    if search is not None:
                        break
                    time.sleep(0.05)
                if search is None:
                    raise RuntimeError("The native language popup did not expose its search input")
                self.set_text(pid, search, request["value"])
            deadline = time.monotonic() + 5
            option = None
            while time.monotonic() < deadline:
                option = self.find(pid, {"name": request["value"], "control": "option"}, False)
                if option is not None:
                    break
                time.sleep(0.05)
            if option is None:
                raise RuntimeError(f"The native popup did not expose the requested visible option: {request['value']}")
            self.activate(pid, option)
        elif op == "toggle":
            element = self.required(pid, {**request["match"], "control": "toggle"})
            if self.summary(element)["checked"] != request["value"]:
                self.activate(pid, element)
        elif op == "dialog":
            return self.dialog(pid, request)
        elif op == "capture":
            self.activate_window(pid)
            time.sleep(0.25)
            window = self.window(pid)
            geometry = client_geometry(window)
            run("import", "-silent", "-window", window, "-strip", request["path"])
            dimensions = run("identify", "-format", "%w %h", request["path"]).split()
            if tuple(map(int, dimensions)) != (geometry["width"], geometry["height"]):
                raise RuntimeError("The screenshot dimensions do not match the X11 client drawable")
            colors, deviation = run("convert", request["path"], "-shave", "12x12", "-colorspace", "gray", "-format", "%k %[fx:standard_deviation]", "info:").split()
            if int(colors) < 16 or float(deviation) < 0.01:
                raise RuntimeError("The native client capture is blank")
            return {"client": geometry, "crop_origin": {"x": 0, "y": 0}, "dpi": round(geometry["display_dpi"]["x"]), "scale": os.environ.get("GPUI_X11_SCALE_FACTOR"), "method": "X11 client drawable / ImageMagick import"}
        elif op == "resize":
            run("xdotool", "windowsize", self.window(pid), str(request["width"]), str(request["height"]))
            run("xdotool", "windowmove", self.window(pid), "0", "0")
            time.sleep(0.25)
            geometry = client_geometry(self.window(pid))
            if (geometry["width"], geometry["height"]) != (request["width"], request["height"]):
                raise RuntimeError("The native client size does not match the requested dimensions")
            if geometry["screen_x"] < 0 or geometry["screen_y"] < 0 or geometry["screen_x"] + geometry["width"] > geometry["display_size"]["width"] or geometry["screen_y"] + geometry["height"] > geometry["display_size"]["height"]:
                raise RuntimeError("The actual display cannot contain the complete requested native client area")
        elif op == "close":
            # Alt+F4 requests WM_DELETE_WINDOW through the real window manager.
            self.activate_window(pid)
            run("xdotool", "key", "--clearmodifiers", "alt+F4")
        elif op == "scroll_top":
            for _ in range(12):
                self.scroll(pid, True)
            time.sleep(0.15)
        else:
            raise RuntimeError(f"Unsupported Linux native operation: {op}")
        self.pump()
        return True

    def close(self) -> None:
        errors = []
        faulthandler.cancel_dump_traceback_later()
        if self.clipboard is not None and self.clipboard.poll() is None:
            self.clipboard.terminate()
            try:
                self.clipboard.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.clipboard.kill()
                self.clipboard.wait(timeout=3)
                errors.append("Clipboard process needed forced termination")
        try:
            Atspi.exit()
            self.set_a11y_status(self.a11y_previous)
            if self.a11y_status() != self.a11y_previous:
                errors.append("The private accessibility setting was not restored")
        except Exception as error:
            errors.append(str(error))
        if self.wm.poll() is None:
            self.wm.terminate()
            try:
                self.wm.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.wm.kill()
                self.wm.wait(timeout=3)
                errors.append("Private window manager needed forced termination")
        self.wm_log.close()
        self.stack_log.close()
        if errors:
            raise RuntimeError("; ".join(errors))

#!/usr/bin/env python3
"""Exercise built AlterSendmer processes through OS accessibility and real dialogs.

Run on a disposable Windows desktop or through test-desktop-native-linux.sh.
Every transfer uses two independent GUI processes and real sendmer transport.
The report distinguishes a test failure, a blocked case, and an untested feature.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import signal
import shutil
import subprocess
import sys
import time
import traceback

from native_acceptance_fixtures import create, digest, verify
from native_ui_windows import WindowsDriver
from native_acceptance_state import preferences_match, display_preferences_match
import native_boundary_acceptance as boundaries


def now() -> str:
    return datetime.now(timezone.utc).isoformat()


def json_file(path: Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def wait_for(description: str, operation, timeout: float = 30):
    deadline, last_error = time.monotonic() + timeout, None
    while time.monotonic() < deadline:
        try:
            value = operation()
            if value:
                return value
        except (RuntimeError, OSError, ValueError) as error:
            last_error = str(error)
        time.sleep(0.15)
    raise AssertionError(f"Timed out waiting for {description}" + (f"; {last_error}" if last_error else ""))


@dataclass
class Instance:
    name: str
    profile: Path
    process: subprocess.Popen | None = None
    locale: str = "en"
    launches: int = 0


REQUIRED_SCREENSHOTS = {
    "native-startup-and-client-sizes": ("workspace-1024x720", "workspace-760x560"),
    "settings-and-restart-persistence": ("settings-persisted-fr-light",),
    "file-send-receive-and-error-recovery": ("missing-source-error", "file-received-complete"),
    "tm1-directory-and-ticket-file-import": ("directory-received-complete",),
    "real-progress-cancel-and-retry": ("real-active-progress", "transfer-cancelled", "retry-received-complete"),
    "target-conflict-and-terminal-edit": ("target-conflict-preserved", "conflict-recovered-completed", "edited-terminal-ticket-reset", "new-connection-zero-progress"),
    "new-transfer-reset": ("new-transfer-reset-sender", "new-transfer-reset-receiver"),
    "unicode-ticket-byte-boundaries": ("unicode-ticket-byte-limit",),
    "history-restart-and-confirmed-clear": ("history-after-restart", "history-clear-confirmation", "history-cleared"),
    "diagnostics-and-native-export": ("diagnostics-exported",),
    "actual-update-check-and-recovery": ("update-check-result",),
    "native-graceful-shutdown": (),
}


class Acceptance:
    def __init__(self, args):
        self.repo = Path(__file__).resolve().parent.parent
        self.output = args.output.resolve()
        self.output.mkdir(parents=True, exist_ok=False)
        self.binary = args.binary.resolve()
        if not self.binary.is_file():
            raise RuntimeError("The built native binary is unavailable")
        self.catalogs = {code: json_file(self.repo / "locales" / code / "common.json") for code in ("en", "fr")}
        self.fixtures = create(self.output / "fixtures")
        self.expected_fixtures = json_file(self.output / "fixtures" / "expected.json")
        self.sender = Instance("sender", self.output / "profiles" / "sender")
        self.receiver = Instance("receiver", self.output / "profiles" / "receiver")
        self.instances = (self.sender, self.receiver)
        self.tickets = []
        self.auto_copy = False
        self.report = {
            "started_at_utc": now(), "status": "failed", "platform": platform.platform(),
            "binary_sha256": digest(self.binary), "source_revision": self.git("rev-parse", "HEAD"),
            "source_changes": self.git("status", "--porcelain").splitlines(),
            "mechanism": "Two native GUI processes; OS accessibility and file dialogs; actual filesystem verification",
            "profile_contract": "ALTER_SENDMER_PROFILE_DIR; separate sender/receiver; same profile reused on restart",
            "fixture_inventory": self.expected_fixtures,
            "cases": [], "screenshots": [], "processes": [], "cleanup": [],
            "not_covered": [
                "Installed application update/relaunch and OS installer uninstall",
                "Internet peer / relay fallback / weak-network interruption",
                "IME composition, multi-monitor high DPI, drag-and-drop",
                "External browser/file-manager destination verification",
            ],
        }
        self.write_json("native-functional-report.json", self.report)
        self.driver = WindowsDriver(self.output) if sys.platform == "win32" else self.linux_driver()
        self.report["driver_semantics"] = self.driver.evidence_metadata
        self.write_json("native-functional-report.json", self.report)

    def linux_driver(self):
        from native_ui_linux import LinuxDriver
        return LinuxDriver(self.output)

    def git(self, *args) -> str:
        return subprocess.run(["git", "-C", str(self.repo), *args], capture_output=True, text=True, timeout=5, check=True).stdout.strip()

    def text(self, app: Instance, key: str) -> str:
        # Match the generated Rust catalog (build.rs): translated string
        # leaves override English; missing translated leaves use English.
        for locale in dict.fromkeys((app.locale, "en")):
            value = self.catalogs[locale]
            for part in key.split("."):
                if not isinstance(value, dict) or part not in value:
                    value = None
                    break
                value = value[part]
            if isinstance(value, str):
                return value
        raise KeyError(f"Unknown native locale key: {key}")

    def match(self, app: Instance, key: str = "", identifier: str = "", **extra) -> dict:
        return {"name": self.text(app, key) if key else "", "id": identifier, **extra}

    def ui(self, app: Instance, op: str, **data):
        if app.process is None or app.process.poll() is not None:
            raise RuntimeError(f"The {app.name} GUI process is not running")
        return self.driver.request({"op": op, "pid": app.process.pid, **data})

    def find(self, app: Instance, key: str = "", identifier: str = "", *, scroll: bool = False, **extra):
        return self.ui(app, "find", match=self.match(app, key, identifier, **extra), scroll=scroll)

    def press(self, app: Instance, key: str, identifier: str, **extra) -> None:
        self.ui(app, "activate", match=self.match(app, key, identifier, **extra))

    def reveal(self, app: Instance, key: str, identifier: str, toggle_key: str, toggle_id: str) -> None:
        # AT-SPI can omit offscreen children altogether. The NSH disclosure
        # button publishes its selected state; query that state before toggling.
        # On UIA the selected property may be unavailable, so retain the
        # previously exercised visible/scroll lookup on that platform.
        if self.find(app, key, identifier, scroll=False):
            return
        toggle = self.find(app, toggle_key, toggle_id, scroll=True, role="Button")
        if not toggle:
            raise AssertionError(f"The {toggle_id} native disclosure is not reachable")
        selected = toggle.get("selected")
        if selected is None:
            if self.find(app, key, identifier, scroll=True):
                return
            self.press(app, toggle_key, toggle_id, role="Button")
        elif selected is False:
            self.press(app, toggle_key, toggle_id, role="Button")
            wait_for(
                f"the expanded {toggle_id} native disclosure",
                lambda: (self.find(app, toggle_key, toggle_id, scroll=False, role="Button") or {}).get("selected") is True,
            )
        if not self.find(app, key, identifier, scroll=True):
            raise AssertionError(f"The expanded {identifier} native control is not reachable")

    def value(self, app: Instance, key: str, identifier: str) -> str:
        return self.ui(app, "value", match=self.match(app, key, identifier, role="Edit"))

    def navigate(self, app: Instance, page: str) -> None:
        key = {"workspace": "workspace.title", "settings": "preferences.title", "history": "history.title"}[page]
        self.press(app, key, f"nav-{page}", role="Button")

    def launch(self, app: Instance) -> None:
        if app.process is not None and app.process.poll() is None:
            raise RuntimeError("Refusing to launch a second process with the same isolated profile")
        if not app.profile.exists():
            (app.profile / "config").mkdir(parents=True)
            (app.profile / "config" / "locale").write_text("en", encoding="utf-8")
            (app.profile / "config" / "theme").write_text("dark", encoding="utf-8")
        environment = os.environ.copy()
        environment.update(ALTER_SENDMER_PROFILE_DIR=str(app.profile), ALTER_SENDMER_WINDOW_SIZE="1024x720", GPUI_A11Y_ACTIVE="1", RUST_BACKTRACE="1")
        app.launches += 1
        log_name = f"{app.name}-{app.launches}.log"
        with (self.output / log_name).open("wb") as log:
            app.process = subprocess.Popen([str(self.binary)], cwd=self.repo, env=environment, stdout=log, stderr=subprocess.STDOUT)
        self.report["processes"].append({"instance": app.name, "pid": app.process.pid, "launch": app.launches, "log": log_name, "started_at_utc": now()})
        self.write_json("native-functional-report.json", self.report)
        wait_for(f"{app.name} accessible workspace", lambda: self.find(app, "workspace.title", "nav-workspace", role="Button"))

    def quit(self, app: Instance) -> dict:
        if app.process is None:
            return {"already_exited": True}
        if app.process.poll() is not None:
            raise AssertionError(f"{app.name} exited before the requested native quit")
        pid = app.process.pid
        self.ui(app, "close")
        try:
            code = app.process.wait(timeout=12)
        except subprocess.TimeoutExpired as error:
            raise AssertionError(f"{app.name} did not exit after the native close request") from error
        if code != 0:
            raise AssertionError(f"{app.name} native quit returned {code}")
        return {"pid": pid, "exit_code": code, "mechanism": "Native window close request"}

    def capture(self, app: Instance, name: str) -> dict:
        target = self.output / f"{name}.png"
        metadata = self.ui(app, "capture", path=str(target))
        evidence = {"file": target.name, "sha256": digest(target), "captured_at_utc": now(), "instance": app.name, "locale": app.locale, **metadata}
        self.report["screenshots"].append(evidence)
        return evidence

    def case(self, name: str, operation, dependencies=()) -> None:
        case = {"name": name, "started_at_utc": now(), "status": "running"}
        self.report["cases"].append(case)
        case["required_screenshots"] = [f"{item}.png" for item in REQUIRED_SCREENSHOTS[name]]
        screenshot_start = len(self.report["screenshots"])
        statuses = {item["name"]: item["status"] for item in self.report["cases"]}
        unmet = [item for item in dependencies if statuses.get(item) != "passed"]
        if unmet:
            case["status"] = "blocked"
            case["reason"] = f"Required earlier native case did not pass: {', '.join(unmet)}"
        else:
            self.write_json("native-functional-report.json", self.report)
            try:
                case["evidence"] = operation()
                captured = {item["file"] for item in self.report["screenshots"][screenshot_start:]}
                missing = set(case["required_screenshots"]) - captured
                if missing:
                    raise AssertionError(f"Required native visual checkpoints are absent: {sorted(missing)}")
                case["status"] = "passed"
            except Exception as error:
                case["status"] = "failed"
                case["error"] = self.redact(f"{type(error).__name__}: {error}")
                (self.output / f"{name}-error.txt").write_text(self.redact(traceback.format_exc()), encoding="utf-8")
                self.write_json("native-functional-report.json", self.report)
                for app in self.instances:
                    if app.process is not None and app.process.poll() is None:
                        try:
                            tree = self.ui(app, "tree")
                            self.write_json(f"{name}-{app.name}-accessibility.json", tree)
                        except Exception:
                            pass
                        try:
                            self.capture(app, f"{name}-{app.name}-failure")
                        except Exception as capture_error:
                            case.setdefault("failure_capture_errors", []).append(self.redact(str(capture_error)))
        case["screenshots"] = [item["file"] for item in self.report["screenshots"][screenshot_start:]]
        case["finished_at_utc"] = now()
        self.write_json("native-functional-report.json", self.report)
        print(json.dumps({"case": name, "status": case["status"], "error": case.get("error")}), flush=True)

    def redact(self, text: str) -> str:
        for ticket in self.tickets:
            text = text.replace(ticket, "[transfer ticket redacted]")
        return text

    def write_json(self, name: str, value) -> None:
        target = self.output / name
        temporary = target.with_name(target.name + ".tmp")
        with temporary.open("w", encoding="utf-8") as stream:
            stream.write(self.redact(json.dumps(value, ensure_ascii=False, indent=2)) + "\n")
            stream.flush()
            os.fsync(stream.fileno())
        temporary.replace(target)

    def startup(self) -> dict:
        for app in self.instances:
            self.launch(app)
        for width, height in ((1024, 720), (760, 560)):
            self.ui(self.sender, "resize", width=width, height=height)
            screenshot = self.capture(self.sender, f"workspace-{width}x{height}")
            client = screenshot["client"]
            if (client["width"], client["height"]) != (width, height):
                raise AssertionError("Screenshot metadata does not match requested client dimensions")
        self.ui(self.sender, "resize", width=1024, height=720)
        return {"independent_processes": [app.process.pid for app in self.instances], "client_sizes": [[1024, 720], [760, 560]]}

    def settings(self) -> dict:
        app = self.sender
        self.navigate(app, "settings")
        if self.find(app, "preferences.autoCopy", "set_auto_copy", scroll=True, control="toggle").get("checked"):
            raise AssertionError("Automatic ticket copying is unexpectedly enabled in a fresh native profile")
        self.ui(app, "toggle", match=self.match(app, "preferences.autoCopy", "set_auto_copy"), value=True)
        self.ui(app, "toggle", match=self.match(app, "preferences.relay", "set_relay"), value=False)
        choices = (
            ("preferences.retry", "set_retry", "1"),
            ("preferences.chunk", "set_chunk", "8 MiB"),
            ("preferences.maxReceivers", "set_max_receivers", "2 receivers"),
            ("preferences.sessionLifetime", "set_session_lifetime", "15 minutes"),
            ("preferences.cacheRetention", "set_cache_ttl", "1 days"),
        )
        for key, identifier, option in choices:
            self.reveal(app, key, identifier, "workspace.advancedSettings", "settings-more")
            self.ui(app, "select", match=self.match(app, key, identifier), value=option)
        self.ui(app, "toggle", match=self.match(app, "preferences.manifest", "set_manifest"), value=True)
        self.ui(app, "toggle", match=self.match(app, "preferences.receiveCache", "set_recovery"), value=False)
        self.ui(app, "set_text", match=self.match(app, "preferences.uploadRate", "upload-rate", role="Edit"), value="1")
        self.press(app, "preferences.save", "save_preferences", role="Button")
        wait_for("the native save-settings acknowledgement", lambda: self.find(app, "preferences.saved", "settings-save-status", scroll=True))
        self.ui(app, "select", match=self.match(app, "theme.label", "theme-select"), value="Light")
        self.ui(app, "select", match=self.match(app, "language.select", "language-select"), value="Français")
        expected = {
            "relay": "disabled", "retry_limit": 1, "download_limit_mb": 8,
            "max_receivers": 2, "session_lifetime_seconds": 900, "receive_cache_ttl_days": 1,
            "manifest_mode": True, "receive_cache_enabled": False, "max_upload_rate_mib_per_sec": 1,
            "auto_copy_ticket": True,
        }
        wait_for("all native preference changes to persist", lambda: preferences_match(app.profile, expected))
        wait_for("the actual French locale and light theme to persist",
                 lambda: display_preferences_match(app.profile, locale="fr", theme="light"))
        app.locale = "fr"
        wait_for("the French native navigation after the language change",
                 lambda: self.find(app, "preferences.title", "nav-settings", role="Button"))
        exit_evidence = self.quit(app)
        self.launch(app)
        self.navigate(app, "settings")
        self.reveal(app, "preferences.uploadRate", "upload-rate", "workspace.advancedSettings", "settings-more")
        if self.value(app, "preferences.uploadRate", "upload-rate") != "1":
            raise AssertionError("The restarted native upload input did not restore its value")
        if not self.find(app, "preferences.manifest", "set_manifest", scroll=True, control="toggle").get("checked"):
            raise AssertionError("The restarted native manifest switch did not restore its state")
        if self.find(app, "preferences.receiveCache", "set_recovery", scroll=True, control="toggle").get("checked"):
            raise AssertionError("The restarted native cache switch did not restore its state")
        if not self.find(app, "preferences.autoCopy", "set_auto_copy", scroll=True, control="toggle").get("checked"):
            raise AssertionError("The restarted native automatic-copy switch did not restore its state")
        self.auto_copy = True
        self.capture(app, "settings-persisted-fr-light")
        self.ui(app, "select", match=self.match(app, "language.select", "language-select"), value="English")
        wait_for("the restored English locale to persist",
                 lambda: display_preferences_match(app.profile, locale="en", theme="light"))
        app.locale = "en"
        wait_for("the restored English native navigation",
                 lambda: self.find(app, "preferences.title", "nav-settings", role="Button"))
        self.ui(app, "select", match=self.match(app, "theme.label", "theme-select"), value="Dark")
        wait_for("the restored dark theme to persist",
                 lambda: display_preferences_match(app.profile, locale="en", theme="dark"))
        self.navigate(app, "workspace")
        self.navigate(self.receiver, "settings")
        self.ui(self.receiver, "toggle", match=self.match(self.receiver, "preferences.relay", "set_relay"), value=False)
        self.navigate(self.receiver, "workspace")
        return {"persisted_preferences": expected, "restarted_with_locale": "fr", "restarted_with_theme": "light", "quit": exit_evidence}

    def choose_source(self, path: Path) -> dict:
        app = self.sender
        self.navigate(app, "workspace")
        kind = "directory" if path.is_dir() else "file"
        identifier, key = ("choose_folder", "sender.browseFolder") if kind == "directory" else ("choose_send", "sender.browseFile")
        if not self.find(app, key, identifier, scroll=True):
            self.press(app, "workspace.chooseSource", "choose-source", role="Button")
        self.press(app, key, identifier, role="Button")
        evidence = self.ui(app, "dialog", kind=kind, path=str(path), accept=self.text(app, "transfer.folder" if kind == "directory" else "sender.browseFile"))
        wait_for("the selected source name", lambda: self.find(app, identifier="selected-name", name=path.name, scroll=True))
        return evidence

    def choose_output(self, name: str) -> Path:
        path = self.output / "received" / name
        path.mkdir(parents=True, exist_ok=False)
        app = self.receiver
        self.navigate(app, "workspace")
        self.reveal(app, "browse", "choose_save", "workspace.receiveOptions", "receive-options")
        self.press(app, "browse", "choose_save", role="Button")
        self.ui(app, "dialog", kind="directory", path=str(path), accept=self.text(app, "receiver.saveToFolder"))
        wait_for("the native output folder value", lambda: Path(self.value(app, "receiver.saveToFolder", "save-path")) == path)
        return path

    def start_sender(self, retry: bool = False) -> str:
        app = self.sender
        sentinel = f"native-acceptance-clipboard-sentinel-{len(self.tickets)}"
        self.driver.request({"op": "clipboard_write", "value": sentinel})
        self.press(app, "transfer.tryAgain" if retry else "sender.startSharing", "send-primary", role="Button")
        ticket = wait_for("a real sender ticket", lambda: self.value(app, "sender.shareThisTicket", "sender-ticket"), timeout=60)
        self.tickets.append(ticket)
        clipboard = self.driver.request({"op": "clipboard_read"})
        if self.auto_copy and clipboard != ticket:
            raise AssertionError("Automatic copy did not publish the actual ticket when sharing became ready")
        if not self.auto_copy and clipboard != sentinel:
            raise AssertionError("Sharing overwrote the clipboard while automatic copy was disabled")
        self.press(app, "sender.copyToClipboard", "copy_ticket", role="Button")
        if self.driver.request({"op": "clipboard_read"}) != ticket:
            raise AssertionError("Copy ticket did not write the actual native sender ticket")
        self.press(app, "sender.saveTicket", "save_ticket", role="Button")
        return ticket

    def paste_ticket(self, ticket: str) -> None:
        self.reveal(self.receiver, "receiver.pasteFromClipboard", "paste_ticket", "workspace.receiveOptions", "receive-options")
        self.press(self.receiver, "receiver.pasteFromClipboard", "paste_ticket", role="Button")
        wait_for("the native receiver ticket after clipboard paste", lambda: self.value(self.receiver, "receiver.ticketLabel", "receive-ticket") == ticket)

    def complete(self, source: Path, output: Path, *, timestamps: bool = False) -> dict:
        app = self.receiver
        wait_for("the native completed result", lambda: self.find(app, identifier="completion-status", contains=self.text(app, "transfer.complete"), scroll=True), timeout=100)
        key = next(name for name, fixture in self.fixtures.items() if fixture == source)
        result = verify(self.expected_fixtures[key], source, output / source.name, timestamps=timestamps)
        if not self.find(app, identifier="completed-name", name=source.name, scroll=True):
            raise AssertionError("Native completion names the wrong received item")
        return result

    def stop_sender(self) -> None:
        self.navigate(self.sender, "workspace")
        self.press(self.sender, "sender.stopSharing", "stop-active-transfer", role="Button")
        wait_for("sender cleanup and the enabled native source picker", lambda: (self.find(self.sender, "workspace.chooseSource", "choose-source", scroll=True, role="Button") or {}).get("enabled"), timeout=20)

    def reset(self, app: Instance) -> None:
        self.navigate(app, "workspace")
        self.press(app, "transfer.newTransfer", "new_transfer", role="Button")

    def file_roundtrip(self) -> dict:
        source = self.fixtures["file"]
        picker = self.choose_source(source)
        hidden = source.with_suffix(source.suffix + ".temporarily-missing")
        source.rename(hidden)
        try:
            self.press(self.sender, "sender.startSharing", "send-primary", role="Button")
            wait_for("the actual missing-source error", lambda: self.find(self.sender, "errors.sharingFailed", scroll=True), timeout=40)
            self.capture(self.sender, "missing-source-error")
        finally:
            hidden.rename(source)
        # sendmer classifies a missing source as non-retryable InvalidInput.
        # Recover by selecting the restored real source; cancellation below
        # exercises the application's separate, genuinely retryable path.
        self.choose_source(source)
        ticket = self.start_sender()
        ticket_path = source.with_name(source.name + ".sendme.ticket")
        wait_for("the actual saved ticket file", lambda: ticket_path.exists() and ticket_path.read_text(encoding="utf-8").strip() == ticket)
        output = self.choose_output("file")
        self.paste_ticket(ticket)
        self.press(self.receiver, "receiver.startReceiving", "receive-primary", role="Button")
        result = self.complete(source, output)
        self.stop_sender()
        self.capture(self.receiver, "file-received-complete")
        return {"source_picker": picker, "missing_source_recovery": "Reselect after non-retryable InvalidInput failure", "automatic_ticket_copy_checked": True, "ticket_saved_sha256": digest(ticket_path), **result}

    def folder_roundtrip(self) -> dict:
        self.reset(self.sender)
        self.reset(self.receiver)
        self.navigate(self.sender, "settings")
        self.ui(self.sender, "toggle", match=self.match(self.sender, "preferences.autoCopy", "set_auto_copy"), value=False)
        self.press(self.sender, "preferences.save", "save_preferences", role="Button")
        self.auto_copy = False
        source = self.fixtures["folder"]
        picker = self.choose_source(source)
        ticket = self.start_sender()
        ticket_path = source.with_name(source.name + ".sendme.ticket")
        wait_for("the folder ticket file", lambda: ticket_path.exists() and ticket_path.read_text(encoding="utf-8").strip() == ticket)
        output = self.choose_output("folder")
        self.reveal(self.receiver, "receiver.importTicket", "import_ticket", "workspace.receiveOptions", "receive-options")
        self.press(self.receiver, "receiver.importTicket", "import_ticket", role="Button")
        imported = self.ui(self.receiver, "dialog", kind="file", path=str(ticket_path), accept=self.text(self.receiver, "receiver.importTicket"))
        wait_for("the imported native ticket value", lambda: self.value(self.receiver, "receiver.ticketLabel", "receive-ticket") == ticket)
        self.press(self.receiver, "receiver.startReceiving", "receive-primary", role="Button")
        result = self.complete(source, output, timestamps=True)
        self.stop_sender()
        self.capture(self.receiver, "directory-received-complete")
        return {"source_picker": picker, "import_picker": imported, "automatic_copy_disabled_preserved_clipboard": True, "manual_copy_checked": True, **result}

    def cancel_retry(self) -> dict:
        self.reset(self.sender)
        self.reset(self.receiver)
        source = self.fixtures["large"]
        self.choose_source(source)
        ticket = self.start_sender()
        output = self.choose_output("cancel-retry")
        self.paste_ticket(ticket)
        self.press(self.receiver, "receiver.startReceiving", "receive-primary", role="Button")

        def active_progress():
            progress = self.find(self.receiver, identifier="active-transfer-progress", contains="%", scroll=True)
            value = re.match(r"(\d+)%", progress["name"]) if progress else None
            return progress["name"] if value and 0 < int(value.group(1)) < 100 else None

        observed = wait_for("nonzero native receiver progress before cancellation", active_progress, timeout=45)
        self.capture(self.receiver, "real-active-progress")
        if active_progress() is None:
            raise AssertionError("Transfer finished or stopped before the active progress screenshot could be confirmed")
        self.press(self.receiver, "receiver.stopReceiving", "stop-active-transfer", role="Button")
        wait_for("native cancelled result and completed cleanup", lambda: (self.find(self.receiver, "transfer.tryAgain", "receive-primary", scroll=True) or {}).get("enabled"), timeout=20)
        if (output / source.name).exists():
            raise AssertionError("A cancelled transfer exposed a completed export")
        if not self.find(self.receiver, identifier="completion-status", contains=self.text(self.receiver, "transfer.stopped"), scroll=True):
            raise AssertionError("Native cancellation did not show its stopped result")
        self.capture(self.receiver, "transfer-cancelled")
        self.press(self.receiver, "transfer.tryAgain", "receive-primary", role="Button")
        result = self.complete(source, output)
        self.stop_sender()
        self.capture(self.receiver, "retry-received-complete")
        return {"observed_progress_before_stop": observed, "retry_action": "Native Try again", **result}

    def history(self) -> dict:
        app = self.receiver
        path = app.profile / "data" / "history.json"
        entries = json_file(path)
        if len(entries) < 4:
            raise AssertionError("Native receive history lost completed or cancelled outcomes")
        serialized = path.read_text(encoding="utf-8")
        if any(ticket in serialized for ticket in self.tickets) or str(self.output) in serialized:
            raise AssertionError("History persisted a capability ticket or absolute fixture path")
        self.quit(app)
        self.launch(app)
        self.navigate(app, "history")
        if not self.find(app, identifier="history-name", name=self.fixtures["large"].name, scroll=True):
            raise AssertionError("The restarted history UI did not restore the received item")
        self.capture(app, "history-after-restart")
        self.press(app, "history.clear", "clear-history-confirm", role="Button")
        wait_for("the visible history clear confirmation", lambda: self.find(app, "workspace.keepHistory", "keep-history", scroll=True, role="Button"))
        self.capture(app, "history-clear-confirmation")
        self.press(app, "workspace.keepHistory", "keep-history", role="Button")
        if json_file(path) != entries:
            raise AssertionError("Cancelling the clear-history confirmation deleted persisted history")
        self.press(app, "history.clear", "clear-history-confirm", role="Button")
        self.press(app, "history.clear", "clear_history", role="Button", occurrence=-1)
        wait_for("the empty persisted history", lambda: json_file(path) == [])
        if not self.find(app, "history.empty", scroll=True):
            raise AssertionError("The native history page did not show its empty state")
        self.capture(app, "history-cleared")
        return {"persisted_entries_before_clear": entries, "confirmation_cancel_preserved_history": True, "confirmed_clear": True}

    def diagnostics(self) -> dict:
        app = self.receiver
        self.navigate(app, "settings")
        self.reveal(app, "diagnostics.action", "diagnostics", "workspace.advancedSettings", "settings-more")
        self.press(app, "diagnostics.action", "diagnostics", role="Button")
        report = wait_for("a real diagnostic report", lambda: self.value(app, "diagnostics.action", "diagnostics-report"))
        if "0.13" not in report or not report.strip():
            raise AssertionError("The diagnostic report lacks the real sendmer runtime version")
        destination = self.output / "diagnostics-export"
        destination.mkdir()
        self.press(app, "diagnostics.save", "save_diagnostics", role="Button")
        picker = self.ui(app, "dialog", kind="directory", path=str(destination), accept=self.text(app, "diagnostics.savePrompt"))
        files = wait_for("a real exported diagnostic file", lambda: list(destination.glob("*.txt")))
        if len(files) != 1 or files[0].read_text(encoding="utf-8").strip() != report.strip():
            raise AssertionError("The diagnostic export differs from the visible native report")
        if any(ticket in report for ticket in self.tickets) or str(self.output) in report:
            raise AssertionError("Diagnostics exposed a capability ticket or absolute fixture path")
        self.capture(app, "diagnostics-exported")
        return {"picker": picker, "report_sha256": digest(files[0]), "file": str(files[0].relative_to(self.output))}

    def update_check(self) -> dict:
        app = self.receiver
        self.navigate(app, "settings")
        self.reveal(app, "update.checkNow", "check_updates", "workspace.advancedSettings", "settings-more")
        results = []

        def read_status():
            value = self.find(app, identifier="update-status")
            if not value:
                for prefix in (self.text(app, "update.checking"), self.text(app, "update.upToDate"), self.text(app, "update.failed"), self.text(app, "update.found").split("{{version}}")[0]):
                    value = self.find(app, contains=prefix)
                    if value:
                        break
            return value["name"] if value else ""

        def enabled_check():
            control = self.find(app, "update.checkNow", "check_updates", scroll=True, role="Button")
            return control if control and control.get("enabled") and control.get("action_count", 0) > 0 else None

        for attempt in range(2):
            before_control = wait_for("an enabled native update check with an available Action", enabled_check, timeout=45)
            previous_status = read_status()
            self.press(app, "update.checkNow", "check_updates", role="Button")
            observed_checking = False
            checking_control = None
            request_observed = False
            deadline = time.monotonic() + 45
            outcome = None
            while time.monotonic() < deadline:
                label = read_status()
                control = self.find(app, "update.checkNow", "check_updates", role="Button") or {}
                if label != read_status():
                    # Do not combine a Checking label from one frame with an
                    # already re-enabled button from its completed next frame.
                    time.sleep(0.05)
                    continue
                if not control:
                    time.sleep(0.05)
                    continue
                if control and not control["enabled"] or label and label != previous_status:
                    request_observed = True
                if label == self.text(app, "update.checking"):
                    observed_checking = True
                    checking_control = control
                    if control.get("enabled"):
                        raise AssertionError("The check-update action remained enabled during its native Checking state")
                elif request_observed and control.get("enabled") and control.get("action_count", 0) > 0:
                    if label.startswith(self.text(app, "update.failed")):
                        outcome = "error"
                    elif label == self.text(app, "update.upToDate"):
                        outcome = "up_to_date"
                    elif label.startswith(self.text(app, "update.found").split("{{version}}")[0]):
                        outcome = "available"
                    if outcome:
                        break
                time.sleep(0.1)
            if outcome is None:
                raise AssertionError("This update request was not confirmed by a new native busy state or changed result, followed by an enabled retry action")
            results.append({
                "attempt": attempt + 1, "native_status": label, "outcome": outcome,
                "request_observed": request_observed, "checking_disabled_observed": observed_checking,
                "checking_observation": "observed_disabled" if observed_checking else "not_observed",
                "before_control": before_control, "checking_control": checking_control, "terminal_control": control,
            })
            if outcome != "error":
                break
        self.capture(app, "update-check-result")
        return {"attempts": results, "endpoint": "Production signed update manifest", "download_install_exercised": False, "network_success": any(item["outcome"] in ("up_to_date", "available") for item in results)}

    def shutdown(self) -> dict:
        return {app.name: self.quit(app) for app in self.instances}

    def cleanup(self) -> None:
        for app in self.instances:
            if app.process is None:
                continue
            entry = {
                "instance": app.name, "pid": app.process.pid, "forced": False,
                "status": "running", "exit_code": None,
                "running_before_cleanup": app.process.poll() is None,
            }
            self.report["cleanup"].append(entry)
            self.write_json("native-functional-report.json", self.report)
            if app.process.poll() is None:
                try:
                    self.ui(app, "close")
                    app.process.wait(timeout=5)
                except Exception:
                    entry["forced"] = True
                    app.process.terminate()
                    try:
                        app.process.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        app.process.kill()
                        app.process.wait(timeout=3)
            entry["exit_code"] = app.process.poll()
            entry["status"] = "completed"
            self.write_json("native-functional-report.json", self.report)
        try:
            self.driver.close()
        except Exception as error:
            self.report["cleanup_error"] = str(error)
        for ticket_file in (self.output / "fixtures").glob("*.sendme.ticket"):
            ticket_file.unlink()
        # Keep small, reviewable evidence; payloads and receive caches are
        # reproducible from native_acceptance_fixtures.py and never uploaded.
        for path in (self.output / "fixtures").iterdir():
            if path.name == "expected.json":
                continue
            if path.is_dir():
                shutil.rmtree(path)
            else:
                path.unlink()
        disposable = [self.output / "received"]
        for app in self.instances:
            for name in ("cache", "downloads"):
                disposable.append(app.profile / name)
        cleanup_errors = []
        for path in disposable:
            try:
                if path.exists():
                    shutil.rmtree(path)
            except OSError as error:
                cleanup_errors.append(f"{path.relative_to(self.output)}: {error}")
        remaining = [str(path.relative_to(self.output)) for path in disposable if path.exists()]
        if cleanup_errors or remaining:
            self.report["cleanup_error"] = "; ".join([self.report.get("cleanup_error", ""), *cleanup_errors, f"Remaining payload directories: {remaining}"])
        redacted_logs = []
        for path in self.output.glob("*.log"):
            contents = path.read_text(encoding="utf-8", errors="replace")
            redacted = self.redact(contents)
            if redacted != contents:
                path.write_text(redacted, encoding="utf-8")
                redacted_logs.append(path.name)
        self.report["artifact_cleanup"] = {"reproducible_payloads_removed": not remaining, "remaining_payload_directories": remaining, "ticket_files_removed": not list((self.output / "fixtures").glob("*.sendme.ticket")), "ticket_redacted_logs": redacted_logs}

    def run(self) -> int:
        plan = (
            ("native-startup-and-client-sizes", self.startup, ()),
            ("settings-and-restart-persistence", self.settings, ("native-startup-and-client-sizes",)),
            ("file-send-receive-and-error-recovery", self.file_roundtrip, ("settings-and-restart-persistence",)),
            ("tm1-directory-and-ticket-file-import", self.folder_roundtrip, ("file-send-receive-and-error-recovery",)),
            ("real-progress-cancel-and-retry", self.cancel_retry, ("tm1-directory-and-ticket-file-import",)),
            ("target-conflict-and-terminal-edit", lambda: boundaries.target_conflict_and_terminal_edit(self, wait_for), ("real-progress-cancel-and-retry",)),
            ("new-transfer-reset", lambda: boundaries.new_transfer_reset(self, wait_for), ("target-conflict-and-terminal-edit",)),
            ("unicode-ticket-byte-boundaries", lambda: boundaries.unicode_ticket_byte_boundaries(self, wait_for), ("new-transfer-reset",)),
            ("history-restart-and-confirmed-clear", self.history, ("real-progress-cancel-and-retry",)),
            ("diagnostics-and-native-export", self.diagnostics, ("native-startup-and-client-sizes",)),
            ("actual-update-check-and-recovery", self.update_check, ("native-startup-and-client-sizes",)),
            ("native-graceful-shutdown", self.shutdown, ("native-startup-and-client-sizes",)),
        )
        self.report["planned_cases"] = [item[0] for item in plan]
        self.write_json("native-functional-report.json", self.report)
        completed_all_cases = False
        try:
            for name, operation, dependencies in plan:
                self.case(name, operation, dependencies)
            completed_all_cases = True
        except BaseException as error:
            self.report["aborted"] = self.redact(f"{type(error).__name__}: {error}")
            for case in self.report["cases"]:
                if case["status"] == "running":
                    case["status"] = "aborted"
                    case["finished_at_utc"] = now()
            self.write_json("native-functional-report.json", self.report)
            (self.output / "aborted-error.txt").write_text(self.redact(traceback.format_exc()), encoding="utf-8")
            raise
        finally:
            try:
                self.cleanup()
            except BaseException as error:
                self.report["cleanup_error"] = self.redact(f"{type(error).__name__}: {error}")
            passed = completed_all_cases and len(self.report["cases"]) == len(plan) and all(case["status"] == "passed" for case in self.report["cases"])
            clean = all(not item["forced"] and item["exit_code"] == 0 for item in self.report["cleanup"])
            self.report["status"] = "passed" if passed and clean and not self.report.get("cleanup_error") else "failed"
            self.report["finished_at_utc"] = now()
            self.write_json("native-functional-report.json", self.report)
        return 0 if self.report["status"] == "passed" else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="Fresh evidence directory; existing directories are rejected")
    parser.add_argument("--binary", type=Path, default=Path(__file__).resolve().parent.parent / "target" / "debug" / ("alter-sendmer.exe" if sys.platform == "win32" else "alter-sendmer"))
    args = parser.parse_args()
    if sys.platform not in ("win32", "linux"):
        parser.error("Full native functional acceptance currently supports Windows UIA and Linux AT-SPI only")
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"Native functional acceptance interrupted by signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    return Acceptance(args).run()


if __name__ == "__main__":
    raise SystemExit(main())

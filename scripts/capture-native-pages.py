#!/usr/bin/env python3
"""Capture real desktop pages at measured client sizes for prototype comparison.

The fixture is a fresh, idle native profile. No fake history or progress is
injected to resemble the prototype's demo rows.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import time

from native_ui_windows import WindowsDriver


def wait_for(description, operation, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if operation():
            return
        time.sleep(0.15)
    raise RuntimeError(f"Timed out waiting for {description}")


def persisted(profile, expected):
    path = profile / "config/preferences.json"
    return path.exists() and all(json.loads(path.read_text(encoding="utf-8")).get(key) == value for key, value in expected.items())


def capture_state(driver, app, output, report, locale, view, theme, width, height, *, asserted_state="idle", assertions=None):
    target = output / f"native-{view}-{theme}-{width}x{height}.png"
    previous, stable = None, 0
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        metadata = driver.request({"pid": app.pid, "op": "capture", "path": str(target)})
        signature = hashlib.sha256(target.read_bytes()).hexdigest()
        stable = stable + 1 if previous == signature else 0
        previous = signature
        if stable >= 2:
            break
        time.sleep(0.15)
    if stable < 2:
        raise RuntimeError("The native page did not present three stable frames before capture")
    if (metadata["client"]["width"], metadata["client"]["height"]) != (width, height):
        raise RuntimeError("The measured native client area differs from the requested comparison size")
    report["captures"].append({
        "file": target.name, "view": view, "theme": theme, "locale": locale,
        "asserted_state": asserted_state, "assertions": assertions or {},
        "captured_at_utc": datetime.now(timezone.utc).isoformat(),
        "sha256": signature, "stable_samples": stable + 1, **metadata,
    })


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--locale", default="zh-CN")
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    binary = (args.binary or repo / "target/debug" / ("alter-sendmer.exe" if sys.platform == "win32" else "alter-sendmer")).resolve()
    catalog = json.loads((repo / "locales" / args.locale / "common.json").read_text(encoding="utf-8"))
    revision = subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"], text=True, timeout=5).strip()
    report = {
        "status": "failed", "kind": "real-native-desktop", "source_commit": revision,
        "source_changes": subprocess.check_output(["git", "-C", str(repo), "status", "--porcelain"], text=True, timeout=5).splitlines(),
        "platform": platform.platform(), "locale": args.locale,
        "state": "Fresh isolated profile, actual settings save and invalid-ticket rejection; no synthetic transfer state",
        "started_at_utc": datetime.now(timezone.utc).isoformat(), "captures": [], "processes": [],
    }
    with binary.open("rb") as stream:
        report["binary_sha256"] = hashlib.file_digest(stream, "sha256").hexdigest()
    if sys.platform == "win32":
        driver = WindowsDriver(output)
    elif sys.platform == "linux":
        from native_ui_linux import LinuxDriver
        driver = LinuxDriver(output)
    else:
        parser.error("Pixel-accurate client capture currently supports Windows and Linux; use the macOS capture script for framed windows")
    report["driver_semantics"] = driver.evidence_metadata
    app = None
    try:
        for theme in ("dark", "light"):
            profile = output / f"profile-{theme}"
            (profile / "config").mkdir(parents=True)
            (profile / "config/locale").write_text(args.locale, encoding="utf-8")
            (profile / "config/theme").write_text(theme, encoding="utf-8")
            environment = os.environ.copy()
            environment.update(ALTER_SENDMER_PROFILE_DIR=str(profile), ALTER_SENDMER_WINDOW_SIZE="1024x720", GPUI_A11Y_ACTIVE="1", RUST_BACKTRACE="1")
            with (output / f"native-{theme}.log").open("wb") as log:
                app = subprocess.Popen([str(binary)], cwd=repo, env=environment, stdout=log, stderr=subprocess.STDOUT)
            process_record = {"pid": app.pid, "theme": theme, "started_at_utc": datetime.now(timezone.utc).isoformat()}
            report["processes"].append(process_record)
            deadline = time.monotonic() + 30
            ready = False
            while time.monotonic() < deadline:
                if app.poll() is not None:
                    raise RuntimeError(f"The native app exited before its accessible window: {app.returncode}")
                try:
                    ready = bool(driver.request({"pid": app.pid, "op": "find", "match": {"id": "nav-workspace", "name": catalog["workspace"]["title"], "role": "Button"}}))
                except RuntimeError:
                    pass
                if ready:
                    break
                time.sleep(0.15)
            if not ready:
                raise RuntimeError("The native navigation was not accessible within 30 seconds")
            driver.request({"pid": app.pid, "op": "activate", "match": {"id": "nav-settings", "name": catalog["preferences"]["title"], "role": "Button"}})
            for identifier, key, checked in (
                ("set_auto_copy", "autoCopy", True),
                ("set_recovery", "receiveCache", True),
                ("set_relay", "relay", False),
            ):
                driver.request({"pid": app.pid, "op": "toggle", "match": {"id": identifier, "name": catalog["preferences"][key]}, "value": checked})
            driver.request({"pid": app.pid, "op": "activate", "match": {"id": "save_preferences", "name": catalog["preferences"]["save"], "role": "Button"}})
            expected_preferences = {"auto_copy_ticket": True, "receive_cache_enabled": True, "relay": "disabled"}
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline:
                path = profile / "config/preferences.json"
                if path.exists() and all(json.loads(path.read_text(encoding="utf-8")).get(key) == value for key, value in expected_preferences.items()):
                    break
                time.sleep(0.15)
            else:
                raise RuntimeError("The real native settings did not persist the reference's three switch states")
            process_record["preferences_set_through_native_ui"] = expected_preferences
            for width, height in ((1024, 720), (760, 560), (1440, 1024)):
                driver.request({"pid": app.pid, "op": "resize", "width": width, "height": height})
                for view, label_key, identifier in (
                    ("workspace", ("workspace", "title"), "nav-workspace"),
                    ("activity", ("history", "title"), "nav-history"),
                    ("settings", ("preferences", "title"), "nav-settings"),
                ):
                    driver.request({"pid": app.pid, "op": "activate", "match": {"id": identifier, "name": catalog[label_key[0]][label_key[1]], "role": "Button"}})
                    # Ask the main scroll area to return to its first visible heading.
                    # No form input has focus and no application state is changed.
                    driver.request({"pid": app.pid, "op": "scroll_top"})
                    capture_state(driver, app, output, report, args.locale, view, theme, width, height)
                if (width, height) == (760, 560):
                    # A real switch change invalidates the prior saved acknowledgement.
                    # Reach the footer by native scrolling; never render a synthetic state.
                    auto_copy = {"id": "set_auto_copy", "name": catalog["preferences"]["autoCopy"], "control": "toggle"}
                    save = {"id": "save_preferences", "name": catalog["preferences"]["save"], "role": "Button"}
                    saved = {"id": "settings-save-status", "name": catalog["preferences"]["saved"]}
                    driver.request({"pid": app.pid, "op": "toggle", "match": auto_copy, "value": False})
                    wait_for("the changed native setting", lambda: (driver.request({"pid": app.pid, "op": "find", "match": auto_copy, "scroll": True}) or {}).get("checked") is False)
                    driver.request({"pid": app.pid, "op": "activate", "match": save})
                    wait_for("the visible save acknowledgement", lambda: driver.request({"pid": app.pid, "op": "find", "match": saved, "scroll": True}))
                    wait_for("the persisted changed settings", lambda: persisted(profile, {**expected_preferences, "auto_copy_ticket": False}))
                    if not driver.request({"pid": app.pid, "op": "find", "match": save, "scroll": False}):
                        raise RuntimeError("The save button and acknowledgement must both be visible")
                    capture_state(driver, app, output, report, args.locale, "settings-save-footer", theme, width, height,
                                  asserted_state="settings_saved_after_change", assertions={"auto_copy_ticket": False, "persisted": True, "save_footer_visible": True})
                    # Restore the original reference values before the next static page.
                    driver.request({"pid": app.pid, "op": "toggle", "match": auto_copy, "value": True})
                    driver.request({"pid": app.pid, "op": "activate", "match": save})
                    wait_for("restored reference preferences", lambda: persisted(profile, expected_preferences))
                    wait_for("restored saved acknowledgement", lambda: driver.request({"pid": app.pid, "op": "find", "match": saved, "scroll": True}))

            # Error-state capture deliberately uses a harmless, invalid literal,
            # not a live transfer ticket. Execute after all idle captures.
            driver.request({"pid": app.pid, "op": "resize", "width": 1024, "height": 720})
            driver.request({"pid": app.pid, "op": "activate", "match": {"id": "nav-workspace", "name": catalog["workspace"]["title"], "role": "Button"}})
            driver.request({"pid": app.pid, "op": "scroll_top"})
            invalid = "bad"
            ticket = {"id": "receive-ticket", "name": catalog["receiver"]["ticketLabel"], "role": "Edit"}
            receive = {"id": "receive-primary", "name": catalog["receiver"]["startReceiving"], "role": "Button"}
            if driver.request({"pid": app.pid, "op": "find", "match": {"id": "workspace-error"}, "scroll": False}):
                raise RuntimeError("The invalid-ticket scenario must start without an old error")
            edit = driver.request({"pid": app.pid, "op": "set_text", "match": ticket, "value": invalid})
            if not edit.get("accepted") or driver.request({"pid": app.pid, "op": "value", "match": ticket}) != invalid:
                raise RuntimeError("The native ticket edit was not confirmed")
            wait_for("the enabled receive action", lambda: (driver.request({"pid": app.pid, "op": "find", "match": receive, "scroll": True}) or {}).get("enabled"))
            driver.request({"pid": app.pid, "op": "activate", "match": receive})
            error = {"id": "workspace-error", "contains": catalog["receiver"]["invalidTicket"]}
            wait_for("the native invalid-ticket error", lambda: driver.request({"pid": app.pid, "op": "find", "match": error, "scroll": True}))
            capture_state(driver, app, output, report, args.locale, "workspace-invalid-ticket", theme, 1024, 720,
                          asserted_state="short_ticket_rejected", assertions={"input": invalid, "native_value_confirmed": True, "error": catalog["receiver"]["invalidTicket"]})
            driver.request({"pid": app.pid, "op": "close"})
            process_record["exit_code"] = app.wait(timeout=12)
            process_record["forced"] = False
            if process_record["exit_code"] != 0:
                raise RuntimeError("The native app did not exit successfully after the close request")
            app = None
        report["status"] = "passed"
    except BaseException as error:
        report["error"] = f"{type(error).__name__}: {error}"
        report["status"] = "failed"
        print(report["error"], file=sys.stderr, flush=True)
        if app is not None and app.poll() is None:
            try:
                tree = driver.request({"pid": app.pid, "op": "tree"})
                (output / "failure-accessibility.json").write_text(json.dumps(tree, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            except Exception as tree_error:
                report["failure_tree_error"] = str(tree_error)
            try:
                target = output / "failure-native-client.png"
                report["failure_capture"] = driver.request({"pid": app.pid, "op": "capture", "path": str(target)})
                report["failure_capture"].update(file=target.name, captured_at_utc=datetime.now(timezone.utc).isoformat())
            except Exception as capture_error:
                report["failure_capture_error"] = str(capture_error)
    finally:
        if app is not None and app.poll() is None:
            try:
                driver.request({"pid": app.pid, "op": "close"})
                app.wait(timeout=5)
            except Exception:
                report["forced_cleanup"] = True
                app.terminate()
                try:
                    app.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=3)
        try:
            driver.close()
        except Exception as error:
            report["status"] = "failed"
            report["driver_cleanup_error"] = str(error)
        report["finished_at_utc"] = datetime.now(timezone.utc).isoformat()
        (output / "native-index.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": report["status"], "captures": len(report["captures"]), "output": str(output)}), flush=True)
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"Native page capture interrupted by signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    raise SystemExit(main())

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
        "state": "Fresh isolated profile, idle workspace, empty real history; no synthetic transfer state",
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
                        "file": target.name, "view": view, "theme": theme, "locale": args.locale,
                        "captured_at_utc": datetime.now(timezone.utc).isoformat(),
                        "sha256": signature, "stable_samples": stable + 1, **metadata,
                    })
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

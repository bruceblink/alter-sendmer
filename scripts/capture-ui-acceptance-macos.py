#!/usr/bin/env python3
"""Capture actual macOS GPUI windows; do not claim unexecuted AX or transfer tests."""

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


def run(*command: str, timeout: float = 15) -> str:
    result = subprocess.run(command, text=True, capture_output=True, timeout=timeout)
    if result.returncode:
        details = (result.stderr or result.stdout).strip()[-4000:]
        raise RuntimeError(f"{Path(command[0]).name} {command[1:]} exited with {result.returncode}: {details}")
    return result.stdout.strip()


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--locale", default="en")
    parser.add_argument("--theme", choices=("dark", "light", "system"), default="dark")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("This script requires a real macOS desktop")
    repo = Path(__file__).resolve().parent.parent
    binary = (args.binary or repo / "target/debug/alter-sendmer").resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    helper = output / "native-macos-inspect"
    report = {
        "status": "failed", "started_at_utc": utc_now(), "platform": platform.platform(),
        "source_revision": run("git", "-C", str(repo), "rev-parse", "HEAD"),
        "source_changes": run("git", "-C", str(repo), "status", "--porcelain").splitlines(),
        "binary_sha256": sha256(binary), "locale": args.locale, "theme": args.theme,
        "scope": "Real macOS launch, visible GPU window, nonblank two-size screenshot, normal quit",
        "limitations": [
            "Screenshots include the native window frame; client area has not been measured through AX",
            "Requested sizes are logical launch bounds; screenshot pixels and CGWindow bounds are recorded separately",
            "No transfer, native picker, settings interaction, installer, or update workflow is asserted",
        ],
        "screenshots": [], "processes": [],
    }
    app = None
    try:
        compilation = subprocess.run(
            ["swiftc", str(Path(__file__).with_name("native-macos-inspect.swift")), "-o", str(helper)],
            text=True, capture_output=True, timeout=60,
        )
        (output / "native-helper-build.log").write_text(compilation.stdout + compilation.stderr, encoding="utf-8")
        if compilation.returncode:
            raise RuntimeError("The macOS window inspection helper did not compile")
        for width, height in ((1024, 720), (760, 560)):
            profile = output / f"profile-{width}x{height}"
            (profile / "config").mkdir(parents=True)
            (profile / "config/locale").write_text(args.locale, encoding="utf-8")
            (profile / "config/theme").write_text(args.theme, encoding="utf-8")
            environment = os.environ.copy()
            environment.update(ALTER_SENDMER_PROFILE_DIR=str(profile), ALTER_SENDMER_WINDOW_SIZE=f"{width}x{height}", GPUI_A11Y_ACTIVE="1", RUST_BACKTRACE="1")
            with (output / f"native-{width}x{height}.log").open("wb") as log:
                app = subprocess.Popen([str(binary)], cwd=repo, env=environment, stdout=log, stderr=subprocess.STDOUT)
            record = {"pid": app.pid, "requested_logical_bounds": {"width": width, "height": height}}
            report["processes"].append(record)
            deadline = time.monotonic() + 30
            window = None
            inspection = None
            while time.monotonic() < deadline:
                if app.poll() is not None:
                    raise RuntimeError(f"Native application exited before its window appeared: {app.returncode}")
                inspection = json.loads(run(str(helper), "inspect", str(app.pid)))
                record["last_inspection"] = inspection
                if inspection["application_registered"] and inspection["windows"]:
                    window = next((item for item in inspection["windows"] if item["title"] == "AlterSendmer"), inspection["windows"][0])
                    break
                time.sleep(0.2)
            if window is None:
                raise RuntimeError("No visible native macOS window appeared within 30 seconds")
            record["inspection"] = inspection
            run(str(helper), "focus", str(app.pid))
            target = output / f"workspace-{width}x{height}.png"
            previous, stable, metrics = None, 0, None
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                run("screencapture", "-x", "-o", "-l", str(window["id"]), str(target))
                metrics = json.loads(run(str(helper), "image", str(target)))
                nonblank = metrics["sampled_colors"] >= 16 and metrics["brightness_standard_deviation"] >= 0.01
                signature = metrics["pixel_sha256"]
                stable = stable + 1 if nonblank and previous == signature else 0
                previous = signature if nonblank else None
                if stable >= 2:
                    break
                time.sleep(0.35)
            if stable < 2:
                raise RuntimeError("No stable nonblank native macOS frame appeared within 15 seconds")
            report["screenshots"].append({
                "file": target.name, "sha256": sha256(target), "native_window": window,
                "client_geometry_verified": False, "requested_logical_bounds": record["requested_logical_bounds"],
                "captured_at_utc": utc_now(), "stable_samples": stable + 1, **metrics,
            })
            requested = json.loads(run(str(helper), "quit", str(app.pid)))
            if not requested["normal_quit_requested"]:
                raise RuntimeError("macOS rejected the normal application quit request")
            code = app.wait(timeout=12)
            record["exit_code"] = code
            record["forced"] = False
            if code:
                raise RuntimeError(f"The native application exited with {code}")
            app = None
        report["status"] = "passed"
    except BaseException as error:
        report["error"] = f"{type(error).__name__}: {error}"
        report["status"] = "failed"
        print(report["error"], file=sys.stderr, flush=True)
    finally:
        if app is not None and app.poll() is None:
            try:
                run(str(helper), "quit", str(app.pid))
                app.wait(timeout=5)
            except Exception:
                report["forced_cleanup"] = True
                app.terminate()
                try:
                    app.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=3)
        report["finished_at_utc"] = utc_now()
        (output / "capture-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": report["status"], "output": str(output)}), flush=True)
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"Native macOS capture interrupted by signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    raise SystemExit(main())

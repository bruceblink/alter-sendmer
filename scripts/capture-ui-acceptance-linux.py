#!/usr/bin/env python3
"""Native X11 rendering smoke test; invoked by capture-ui-acceptance-linux.sh.

Only window discovery, map/raise, resize and pixel capture are automated here.
No coordinates are used to click controls or claim functional UI acceptance.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import time
from datetime import datetime, timezone

from native_x11 import client_geometry


def run(*args: str, timeout: float = 8, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(args, text=True, capture_output=True, timeout=timeout, check=check)


def sha256(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def ensure_alive(app: subprocess.Popen) -> None:
    code = app.poll()
    if code is not None:
        raise RuntimeError(f"The native application exited with {code}; inspect native-app.log")


def find_window(app: subprocess.Popen) -> str:
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        ensure_alive(app)
        result = run("xdotool", "search", "--onlyvisible", "--pid", str(app.pid), check=False)
        for window in result.stdout.split():
            title = run("xdotool", "getwindowname", window, check=False).stdout.strip()
            if title == "AlterSendmer":
                return window
        time.sleep(0.2)
    raise RuntimeError("No visible AlterSendmer window belonging to the native PID appeared in 30s")


def geometry(window: str) -> dict[str, int]:
    fields = run("xdotool", "getwindowgeometry", "--shell", window).stdout.splitlines()
    return {key: int(value) for key, value in (line.split("=", 1) for line in fields)}


def image_metrics(path: Path) -> dict:
    dimensions = run("identify", "-format", "%w %h", str(path)).stdout.split()
    # Ignore the small outer border. A plain clear surface must not pass because
    # its border or differently coloured RGB channels create superficial contrast.
    pixels = run(
        "convert", str(path), "-shave", "12x12", "-colorspace", "gray",
        "-format", "%k %[fx:standard_deviation]", "info:",
    ).stdout.split()
    signature = run("identify", "-format", "%#", str(path)).stdout.strip()
    return {
        "width": int(dimensions[0]),
        "height": int(dimensions[1]),
        "interior_gray_colors": int(pixels[0]),
        "interior_gray_standard_deviation": float(pixels[1]),
        "pixel_signature": signature,
    }


def capture_size(app: subprocess.Popen, window: str, output: Path, width: int, height: int) -> dict:
    run("xdotool", "windowsize", window, str(width), str(height))
    run("xdotool", "windowmove", window, "0", "0")
    run("xdotool", "windowmap", window)
    run("xdotool", "windowraise", window)
    deadline = time.monotonic() + 15
    candidate = output / f"candidate-{width}x{height}.png"
    previous = None
    stable_samples = 0
    observed = {}
    try:
        while time.monotonic() < deadline:
            ensure_alive(app)
            bounds = geometry(window)
            if (bounds["WIDTH"], bounds["HEIGHT"]) != (width, height):
                time.sleep(0.2)
                continue
            run("import", "-silent", "-window", window, "-strip", str(candidate))
            observed = image_metrics(candidate)
            nonblank = (
                (observed["width"], observed["height"]) == (width, height)
                and observed["interior_gray_colors"] >= 16
                and observed["interior_gray_standard_deviation"] >= 0.01
            )
            signature = observed["pixel_signature"]
            stable_samples = stable_samples + 1 if nonblank and previous == signature else 0
            previous = signature if nonblank else None
            if stable_samples >= 2:
                screenshot = output / f"workspace-{width}x{height}.png"
                candidate.replace(screenshot)
                ensure_alive(app)
                return {
                    "file": screenshot.name,
                    "captured_at_utc": utc_now(),
                    "window_geometry": bounds,
                    "client": client_geometry(window),
                    "crop_origin": {"x": 0, "y": 0},
                    "dpi": 96,
                    "scale": os.environ.get("GPUI_X11_SCALE_FACTOR"),
                    "capture_method": "Native X11 client drawable; no window decorations in this Xvfb session",
                    "sha256": sha256(screenshot),
                    "stable_pixel_samples": stable_samples + 1,
                    **observed,
                }
            time.sleep(0.35)
    finally:
        candidate.unlink(missing_ok=True)
    raise RuntimeError(
        f"No stable, nonblank {width}x{height} native frame within 15s; last metrics: {observed}"
    )


def stop_app(app: subprocess.Popen | None) -> None:
    if app is None or app.poll() is not None:
        return
    app.terminate()
    try:
        app.wait(timeout=3)
    except subprocess.TimeoutExpired:
        app.kill()
        app.wait(timeout=2)


def interrupted(signum: int, _frame) -> None:
    raise InterruptedError(f"Capture interrupted by signal {signum}")


def main() -> int:
    binary, output_arg, locale, theme, repo_arg = sys.argv[1:]
    output, repo = Path(output_arg), Path(repo_arg)
    report = {
        "scope": "Real native window startup and rendering at two supported sizes",
        "limitations": "Does not verify control input, transfer workflows, or other operating systems",
        "started_at_utc": utc_now(),
        "status": "failed",
        "source_commit": run("git", "-C", str(repo), "rev-parse", "HEAD").stdout.strip(),
        "source_changes": run("git", "-C", str(repo), "status", "--porcelain").stdout.splitlines(),
        "native_binary": str(Path(binary).resolve()),
        "native_binary_sha256": sha256(Path(binary)),
        "platform": platform.platform(),
        "locale": locale,
        "theme": theme,
        "profile": "Fresh ALTER_SENDMER_PROFILE_DIR and XDG directories; removed after exit",
        "environment": {key: os.environ.get(key) for key in (
            "DISPLAY", "XDG_SESSION_TYPE", "VK_ICD_FILENAMES", "LIBGL_ALWAYS_SOFTWARE",
            "GALLIUM_DRIVER", "GPUI_X11_SCALE_FACTOR", "GDK_SCALE", "GDK_DPI_SCALE",
        )},
        "screenshots": [],
    }
    app = None
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    try:
        vulkan = run("vulkaninfo", "--summary", timeout=15, check=False)
        (output / "vulkan-summary.log").write_text(vulkan.stdout + vulkan.stderr, encoding="utf-8")
        if vulkan.returncode != 0 or "llvmpipe" not in vulkan.stdout.lower():
            raise RuntimeError("Vulkan llvmpipe was not available; inspect vulkan-summary.log")
        with (output / "native-app.log").open("wb") as app_log:
            app = subprocess.Popen([binary], cwd=repo, stdout=app_log, stderr=subprocess.STDOUT)
            report["native_pid"] = app.pid
            window = find_window(app)
            report["native_window_id"] = window
            for width, height in ((1024, 720), (760, 560)):
                report["screenshots"].append(capture_size(app, window, output, width, height))
            ensure_alive(app)
        report["status"] = "passed"
    except Exception as error:
        report["error"] = f"{type(error).__name__}: {error}"
        print(report["error"], file=sys.stderr, flush=True)
    finally:
        stop_app(app)
        report["finished_at_utc"] = utc_now()
        (output / "capture-report.json").write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8",
        )
    print(json.dumps({"status": report["status"], "output": str(output)}, ensure_ascii=False), flush=True)
    return 0 if report["status"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())

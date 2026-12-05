#!/usr/bin/env python3
"""Collect real macOS AX/window/display evidence; this is not a functional pass."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import queue
import signal
import subprocess
import sys
import threading
import time


def write_json(path: Path, value) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def sha256(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


class MacOSDriver:
    """Bounded JSON-pipe shape for eventual shared-runner integration.

    Only read-only probe/tree/find/value and normal close are supported now.
    The standalone probe must run before enabling full macOS functional cases.
    """

    evidence_metadata = {
        "scope": "AX/window/display probe only; no functional or visual pass",
        "accessibility": "Public AXUIElement attributes and actions, recorded without permission prompts",
        "input": "not_executed",
        "clipboard": "not_executed",
        "display_modes": "enumerated_only; no display settings changed",
    }

    def __init__(self, output: Path):
        if sys.platform != "darwin":
            raise RuntimeError("MacOSDriver requires a real macOS desktop")
        self.log = None
        self.process = None
        helper = output / "native-ui-macos-probe"
        with (output / "macos-helper-build.log").open("wb") as build_log:
            compilation = subprocess.run(
                ["swiftc", str(Path(__file__).with_name("native-ui-macos-probe.swift")), "-o", str(helper)],
                stdout=build_log, stderr=subprocess.STDOUT, timeout=60,
            )
        if compilation.returncode:
            raise RuntimeError("The macOS AX probe helper did not compile; inspect macos-helper-build.log")
        self.log = (output / "macos-driver.log").open("wb")
        try:
            self.process = subprocess.Popen(
                [str(helper)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
                text=True, encoding="utf-8", bufsize=1,
            )
        except BaseException:
            self.log.close()
            raise
        self.responses = queue.Queue()
        self.reader = threading.Thread(target=self._read_responses, daemon=True)
        self.reader.start()

    def _read_responses(self) -> None:
        try:
            for line in self.process.stdout:
                self.responses.put(line)
        finally:
            self.responses.put(None)

    def request(self, request: dict):
        if self.process.poll() is not None:
            raise RuntimeError("The macOS AX probe helper is no longer running")
        self.process.stdin.write(json.dumps(request, ensure_ascii=False) + "\n")
        self.process.stdin.flush()
        try:
            line = self.responses.get(timeout=25)
        except queue.Empty as error:
            self.process.terminate()
            try:
                self.process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=3)
            raise RuntimeError("macOS AX probe exceeded its bounded request deadline") from error
        if line is None:
            raise RuntimeError("macOS AX probe exited; inspect macos-driver.log")
        response = json.loads(line)
        if not response.get("ok"):
            raise RuntimeError(response.get("error", "macOS AX probe rejected the request"))
        return response.get("value")

    def close(self) -> None:
        try:
            if self.process is not None:
                try:
                    self.process.stdin.close()
                except BrokenPipeError:
                    pass
                try:
                    code = self.process.wait(timeout=5)
                except subprocess.TimeoutExpired as error:
                    self.process.kill()
                    self.process.wait(timeout=3)
                    raise RuntimeError("The macOS probe helper needed forced termination") from error
                if code:
                    raise RuntimeError(f"The macOS probe helper exited with {code}")
        finally:
            if self.log is not None:
                self.log.close()


def same_bounds(left: dict, right: dict) -> bool:
    return all(abs(float(left[key]) - float(right[key])) <= 1 for key in ("x", "y", "width", "height"))


def inside(inner: dict, outer: dict) -> bool:
    return (inner["width"] > 0 and inner["height"] > 0
            and inner["x"] >= outer["x"] - 1 and inner["y"] >= outer["y"] - 1
            and inner["x"] + inner["width"] <= outer["x"] + outer["width"] + 1
            and inner["y"] + inner["height"] <= outer["y"] + outer["height"] + 1)


def window_geometry(tree: dict, inspection: dict, requested: dict) -> dict:
    """Never infer the content rectangle from frame size or a fixed title-bar inset."""
    nodes = tree["nodes"]
    result = {
        "status": "unavailable", "client_geometry_verified": False,
        "requested_logical_bounds": requested, "requested_size_matches_observed_client": None,
        "coordinate_units": "AX/CG screen points; screenshot pixels are not measured by this probe",
        "ax_windows": [row for row in nodes if row.get("role") == "AXWindow"],
        "cg_windows": inspection["windows"], "app_shell_candidates": [],
        "mechanism": "none; a missing semantic root is not replaced with a guessed frame inset",
    }
    windows = [row for row in result["ax_windows"] if row.get("title") == "AlterSendmer"]
    if tree["truncated"]:
        result["reason"] = tree["truncation_reason"]
        return result
    if len(windows) != 1 or not windows[0].get("bounds"):
        result["reason"] = f"Expected one bounded AXWindow titled AlterSendmer; observed {len(windows)}"
        return result
    window = windows[0]
    by_index = {row["index"]: row for row in nodes}
    result["window_direct_children_and_contents"] = [
        {"edge": edge, "node": by_index.get(edge.get("index"))}
        for edge in window.get("edges", []) if edge["attribute"] in ("AXChildren", "AXContents")
    ]
    cg = [row for row in inspection["windows"] if row.get("bounds") and same_bounds(row["bounds"], window["bounds"])]
    if len(cg) != 1:
        result["reason"] = "AXWindow does not uniquely match a live same-process CGWindow by actual frame bounds"
        return result
    result["matched_cg_window"] = cg[0]
    descendants, pending = set(), [window["index"]]
    while pending:
        index = pending.pop()
        if index in descendants:
            continue
        descendants.add(index)
        pending.extend(edge["index"] for edge in by_index[index].get("edges", []) if "index" in edge)
    shells = [row for row in nodes if row.get("identifier") == "app-shell" and row["index"] in descendants]
    result["app_shell_candidates"] = shells
    if len(shells) != 1 or not shells[0].get("bounds"):
        result["reason"] = "A unique bounded app-shell AX descendant is unavailable; raw content candidates are retained"
        return result
    client = shells[0]["bounds"]
    if not inside(client, cg[0]["bounds"]):
        result.update(status="failed", reason="Observed app-shell bounds are not contained by the matched native frame")
        return result
    match = all(abs(client[key] - requested[key]) <= 1 for key in ("width", "height"))
    result.update(
        status="measured" if match else "mismatch", client_geometry_verified=True,
        client_bounds=client, requested_size_matches_observed_client=match,
        mechanism="AXIdentifier app-shell bounds, descendant of title-matched AXWindow, independently frame-matched to same-PID CGWindow",
    )
    return result


def command(*arguments: str) -> str:
    return subprocess.run(arguments, check=True, capture_output=True, text=True, timeout=15).stdout.strip()


def wait_for_workspace(driver: MacOSDriver, app: subprocess.Popen, record: dict) -> tuple[dict, dict]:
    """等待原生工作区达到请求尺寸。超时时保留最后一次原生观测。"""
    deadline = time.monotonic() + 30
    evidence = None
    record["geometry_attempts"] = 0
    while time.monotonic() < deadline:
        if app.poll() is not None:
            raise RuntimeError(f"Native application exited before AX inspection: {app.returncode}")
        inspection = driver.request({"op": "probe", "pid": app.pid})
        record["last_inspection"] = inspection
        if inspection["application_registered"] and inspection["windows"]:
            if not inspection["accessibility_trusted"]:
                raise RuntimeError("AX is not currently trusted; no permission request was made")
            if inspection["ax_window_count"] > 0:
                # 窗框可能先出现。读取无障碍树后重新读取同一进程的窗口边界，避开启动动画中的旧边界。
                tree = driver.request({"op": "tree", "pid": app.pid})
                inspection = driver.request({"op": "probe", "pid": app.pid})
                record["last_inspection"] = inspection
                geometry = window_geometry(tree, inspection, record["requested_logical_bounds"])
                evidence = tree, geometry
                record["geometry_attempts"] += 1
                if geometry["status"] == "measured":
                    return evidence
        time.sleep(0.2)
    if evidence is None:
        raise RuntimeError("No registered application with visible CG and native AX windows appeared within 30 seconds")
    return evidence


def collect_size(driver: MacOSDriver, output: Path, binary: Path, repo: Path,
                 width: int, height: int, report: dict) -> None:
    label = f"{width}x{height}"
    profile = output / f"profile-{label}"
    (profile / "config").mkdir(parents=True)
    (profile / "config/locale").write_text("en", encoding="utf-8")
    (profile / "config/theme").write_text("dark", encoding="utf-8")
    environment = os.environ.copy()
    environment.update(ALTER_SENDMER_PROFILE_DIR=str(profile), ALTER_SENDMER_WINDOW_SIZE=label,
                       GPUI_A11Y_ACTIVE="1", RUST_BACKTRACE="1")
    with (output / f"app-{label}.log").open("wb") as log:
        app = subprocess.Popen([str(binary)], cwd=repo, env=environment, stdout=log, stderr=subprocess.STDOUT)
    record = {"pid": app.pid, "requested_logical_bounds": {"width": width, "height": height},
              "status": "failed", "normal_quit": False, "forced_cleanup": False}
    report["processes"].append(record)
    try:
        tree, geometry = wait_for_workspace(driver, app, record)
        tree_path = output / f"ax-tree-{label}.json"
        write_json(tree_path, tree)
        record["ax_tree"] = {"file": tree_path.name, "sha256": sha256(tree_path),
                             "node_count": len(tree["nodes"]), "truncated": tree["truncated"],
                             "semantic_id_count": sum(bool(row.get("identifier")) for row in tree["nodes"])}
        geometry_path = output / f"window-geometry-{label}.json"
        write_json(geometry_path, geometry)
        record["geometry"] = {"file": geometry_path.name, "sha256": sha256(geometry_path),
                              "status": geometry["status"], "client_geometry_verified": geometry["client_geometry_verified"]}
        if tree["truncated"]:
            raise RuntimeError(tree["truncation_reason"])
        if not geometry["ax_windows"]:
            raise RuntimeError("No native AXWindow was returned; the raw tree was retained")
        close = driver.request({"op": "close", "pid": app.pid})
        record["close_request"] = close
        if not close["normal_quit_requested"]:
            raise RuntimeError("macOS rejected normal application quit")
        record["exit_code"] = app.wait(timeout=12)
        record["normal_quit"] = record["exit_code"] == 0
        if record["exit_code"]:
            raise RuntimeError(f"Native application exited with {record['exit_code']}")
        record["status"] = "collected"
    finally:
        if app.poll() is None:
            try:
                close = driver.request({"op": "close", "pid": app.pid})
                record["cleanup_close_request"] = close
                if not close["normal_quit_requested"]:
                    raise RuntimeError("Normal cleanup quit was rejected")
                record["exit_code"] = app.wait(timeout=5)
                record["normal_quit"] = record["exit_code"] == 0
            except Exception as error:
                record["cleanup_error"] = f"{type(error).__name__}: {error}"
                record["forced_cleanup"] = True
                app.terminate()
                try:
                    app.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=3)
                record["exit_code"] = app.returncode


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("This probe requires a real macOS desktop")
    repo = Path(__file__).resolve().parent.parent
    binary = (args.binary or repo / "target/debug/alter-sendmer").resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = {
        "status": "failed", "started_at_utc": utc_now(), "platform": platform.platform(),
        "scope": "Read-only native AX/window/display evidence plus normal process quit",
        "functional_acceptance": "not_executed", "visual_acceptance": "not_executed",
        "requested_sizes": [{"width": 1024, "height": 720}, {"width": 760, "height": 560}],
        "limitations": [
            "Collected evidence is not a functional, geometry, or visual pass",
            "Missing app-shell is reported unavailable; no fixed frame inset is used",
            "No keys, picker, clipboard, transfer, screenshot crop, or display mode change is exercised",
            "AX geometry uses native screen points; this probe does not assert screenshot pixel correspondence",
        ], "driver": MacOSDriver.evidence_metadata, "processes": [],
    }
    driver = None
    try:
        report["source_revision"] = command("git", "-C", str(repo), "rev-parse", "HEAD")
        report["source_changes"] = command("git", "-C", str(repo), "status", "--porcelain").splitlines()
        report["binary_sha256"] = sha256(binary)
        driver = MacOSDriver(output)
        displays = driver.request({"op": "display_inventory"})
        write_json(output / "display-inventory.json", displays)
        report["display_inventory_sha256"] = sha256(output / "display-inventory.json")
        for size in report["requested_sizes"]:
            collect_size(driver, output, binary, repo, size["width"], size["height"], report)
        if len(report["processes"]) != 2 or any(
            item["status"] != "collected" or not item["normal_quit"] or item["forced_cleanup"]
            for item in report["processes"]
        ):
            raise RuntimeError("The two-size native probe did not complete with normal process exits")
        report["status"] = "collected"
    except BaseException as error:
        report["status"] = "failed"
        report["error"] = f"{type(error).__name__}: {error}"
        print(report["error"], file=sys.stderr, flush=True)
    finally:
        if driver is not None:
            try:
                driver.close()
            except Exception as error:
                report.update(status="failed", helper_cleanup_error=f"{type(error).__name__}: {error}")
        report["finished_at_utc"] = utc_now()
        write_json(output / "probe-report.json", report)
    print(json.dumps({"status": report["status"], "output": str(output)}), flush=True)
    return 0 if report["status"] == "collected" else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"macOS AX probe interrupted by signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    raise SystemExit(main())

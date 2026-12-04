#!/usr/bin/env python3
"""Capture same-platform prototype references and pair unscaled native images.

Run after capture-native-pages.py in a disposable CI runner. Browser packages live
outside the evidence directory. Missing native captures remain an explicit failure;
reference screenshots alone never establish native or visual acceptance.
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
import tempfile
import venv


REFERENCE_SHA256 = {
    "index.html": "76a29f744c91df0d7d0420dba44e95c4cca8b009f69c43e0b1959370ecd6750a",
    "styles.css": "8a682cd1f181a6e39c626ea0b64ceace665021b56aaee0085a72a3cec372ac83",
    "app.js": "57dca42a556cab5e55a6a554727c3547ce00ec8b9860f2221ecac6eb044186b9",
}


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def picture(root: Path, capture: dict) -> Path:
    relative = Path(capture["file"])
    if relative.is_absolute() or ".." in relative.parts:
        raise ValueError("Capture inventory contains a non-relative image path")
    path = root / relative
    if not path.is_file() or digest(path) != capture["sha256"]:
        raise ValueError(f"Captured image does not match its recorded SHA-256: {relative}")
    return path


def key(capture: dict, reference: bool) -> tuple:
    geometry = capture["measurements"] if reference else capture["client"]
    return (capture["view"], capture["theme"], capture["locale"], geometry["width"], geometry["height"])


def verify_functional_state(view: str, reference: dict, native: dict) -> None:
    ref = reference.get("assertions", {})
    real = native.get("assertions", {})
    if view == "settings-save-footer":
        if not (ref.get("auto_copy_ticket") is False and ref.get("save_acknowledged") is True
                and ref.get("toast_visible") is True and real.get("auto_copy_ticket") is False
                and real.get("persisted") is True and real.get("save_footer_visible") is True):
            raise RuntimeError("Settings screenshot lacks matching change, save, or persistence evidence")
    elif view == "workspace-invalid-ticket":
        if not (ref.get("input") == real.get("input") == "bad" and ref.get("form_error_visible") is True
                and real.get("native_value_confirmed") is True and real.get("error") == "票据无效或已过期"):
            raise RuntimeError("Short-ticket screenshot lacks matching input and rejection evidence")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path, help="Existing platform's native evidence directory")
    args = parser.parse_args()
    root = args.evidence.resolve()
    root.mkdir(parents=True, exist_ok=True)
    reference = root / "prototype-reference"
    if reference.exists():
        parser.error("A fresh prototype-reference directory is required")
    scripts = Path(__file__).resolve().parent
    checkout = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=scripts.parent, text=True, timeout=5).strip()
    report = {
        "status": "failed", "visual_acceptance": "requires_manual_review",
        "platform": platform.platform(), "source_checkout": checkout,
        "started_at_utc": datetime.now(timezone.utc).isoformat(),
        "packages": {"playwright": "1.62.0", "Pillow": "13.0.0"},
        "rescaled": False, "masked_pixels": 0, "pairs": [], "missing_native": [],
    }
    try:
        # The temporary runtime is not under root, so it cannot enter the artifact.
        with tempfile.TemporaryDirectory(prefix="alter-sendmer-visual-runtime-") as temporary:
            runtime = Path(temporary)
            venv.EnvBuilder(with_pip=True).create(runtime)
            python = runtime / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
            environment = os.environ.copy()
            environment["PLAYWRIGHT_BROWSERS_PATH"] = str(runtime / "browsers")
            with (root / "visual-reference-runtime.log").open("wb") as log:
                for command in (
                    [str(python), "-m", "pip", "--disable-pip-version-check", "install", "playwright==1.62.0", "Pillow==13.0.0"],
                    [str(python), "-m", "playwright", "install", "chromium", "--only-shell"],
                ):
                    subprocess.run(command, env=environment, stdout=log, stderr=subprocess.STDOUT, timeout=240, check=True)
                subprocess.run(
                    [str(python), str(scripts / "capture-prototype-reference.py"), "--output", str(reference)],
                    env=environment, stdout=log, stderr=subprocess.STDOUT, timeout=120, check=True,
                )
            baseline = read_json(reference / "reference-index.json")
            if baseline["source_sha256"] != REFERENCE_SHA256:
                raise RuntimeError("The prototype source changed from the agreed visual reference")
            report["reference_index_sha256"] = digest(reference / "reference-index.json")
            report["reference_source_sha256"] = baseline["source_sha256"]
            report["reference_browser"] = baseline["browser"]
            inventories = [path for path in (
                root / "comparison/native-index.json",
                root / "comparison/results/native-index.json",
            ) if path.is_file()]
            if len(inventories) != 1:
                raise RuntimeError("Exactly one native comparison inventory is required")
            native_path = inventories[0]
            native = read_json(native_path)
            if native["source_commit"] != checkout or native.get("source_changes"):
                raise RuntimeError("Native captures do not belong to this clean CI checkout")
            report["native_index"] = str(native_path.relative_to(root))
            report["native_index_sha256"] = digest(native_path)
            report["native_source_commit"] = native["source_commit"]
            report["native_binary_sha256"] = native["binary_sha256"]
            report["native_capture_status"] = native["status"]
            candidates = {key(item, False): item for item in native["captures"]}
            if len(candidates) != len(native["captures"]):
                raise RuntimeError("The native inventory repeats a page/theme/locale/client size")
            expected = {
                (view, theme, "zh-CN", width, height)
                for view in ("workspace", "activity", "settings")
                for theme in ("dark", "light")
                for width, height in ((1024, 720), (760, 560), (1440, 1024))
            }
            functional = {
                "settings-save-footer": ("settings_saved_after_change", 760, 560),
                "workspace-invalid-ticket": ("short_ticket_rejected", 1024, 720),
            }
            expected.update(
                (view, theme, "zh-CN", width, height)
                for view, (_, width, height) in functional.items()
                for theme in ("dark", "light")
            )
            if len(baseline["captures"]) != len(expected) or {key(item, True) for item in baseline["captures"]} != expected:
                raise RuntimeError("The original prototype capture must contain all 22 static and functional reference states")
            if not set(candidates).issubset(expected):
                raise RuntimeError("The native inventory contains an unexpected comparison state")
            for item in baseline["captures"]:
                identity = key(item, True)
                captured = candidates.get(identity)
                if captured is None:
                    report["missing_native"].append(list(identity))
                    continue
                source = picture(reference, item)
                actual = picture(native_path.parent, captured)
                view, theme, locale, width, height = identity
                destination = root / "visual-comparison" / f"{view}-{theme}-{width}x{height}"
                expected_state = functional[view][0] if view in functional else "idle"
                if item.get("asserted_state") != expected_state or captured.get("asserted_state") != expected_state:
                    raise RuntimeError(f"Reference/native state mismatch: {identity}")
                verify_functional_state(view, item, captured)
                state_notes = {
                    "settings-save-footer": "Actual changed setting, scrolled save footer and persisted native configuration; original prototype toast versus native footer acknowledgement are reviewed, not hidden.",
                    "workspace-invalid-ticket": "Same harmless short input and actual rejected submit; prototype field error versus native preflight feedback are reviewed, not treated as identical text.",
                }
                note = (
                    f"Same runner; {view}, {theme}, {locale}, {width}x{height} client pixels. "
                    + state_notes.get(view, "Original prototype demo data compared with real idle native state. Native settings are configured through the real UI; active/history demo rows are not fabricated.")
                )
                subprocess.run(
                    [str(python), str(scripts / "compare-ui-screenshots.py"), str(source), str(actual),
                     "--output", str(destination), "--state-note", note],
                    env=environment, stdout=subprocess.DEVNULL, timeout=30, check=True,
                )
                metrics = read_json(destination / "comparison.json")
                report["pairs"].append({
                    "view": view, "theme": theme, "locale": locale, "width": width, "height": height,
                    "directory": str(destination.relative_to(root)),
                    "asserted_state": expected_state, "reference_assertions": item["assertions"], "native_assertions": captured["assertions"],
                    "reference_sha256": metrics["reference_sha256"],
                    "implementation_sha256": metrics["implementation_sha256"],
                    "mean_absolute_rgb_difference": metrics["mean_absolute_rgb_difference"],
                    "pixels_different_by_more_than_16_fraction": metrics["pixels_different_by_more_than_16_fraction"],
                })
            if native["status"] != "passed" or report["missing_native"] or len(report["pairs"]) != len(expected):
                raise RuntimeError("The native capture did not provide all 22 verified static and functional prototype comparison states")
            report["status"] = "captured_and_compared"
    except BaseException as error:
        report["status"] = "failed"
        report["error"] = f"{type(error).__name__}: {error}"
        print(report["error"], file=sys.stderr, flush=True)
    finally:
        report["finished_at_utc"] = datetime.now(timezone.utc).isoformat()
        (root / "visual-comparison-index.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": report["status"], "pairs": len(report["pairs"]), "visual_acceptance": report["visual_acceptance"]}), flush=True)
    return 0 if report["status"] == "captured_and_compared" else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"Visual evidence capture interrupted by signal {signum}")

    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    raise SystemExit(main())

"""Real filesystem fixtures and byte-level verification for native GUI acceptance.

The desktop runner uses these files through the operating system's file picker.
This module has no application bridge, ticket parser, or synthetic transfer state.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path


FIXTURE_MTIME = 1_700_000_000


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write_payload(path: Path, size: int, seed: str) -> None:
    """Write reproducible, nonzero data without relying on a downloaded fixture."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as stream:
        for offset in range(0, size, 64 * 1024):
            block = hashlib.shake_256(f"{seed}:{offset}".encode()).digest(min(size - offset, 64 * 1024))
            stream.write(block)
    os.utime(path, (FIXTURE_MTIME, FIXTURE_MTIME))


def inventory(path: Path) -> dict:
    if path.is_symlink():
        raise AssertionError("The native fixture/output root must not be a symbolic link")
    if path.is_file():
        return {"kind": "file", "name": path.name, "size": path.stat().st_size, "sha256": digest(path)}
    if not path.is_dir():
        raise AssertionError("The native fixture/output is neither a regular file nor a directory")
    files = {}
    directories = []
    for entry in sorted(path.rglob("*")):
        relative = entry.relative_to(path).as_posix()
        if entry.is_symlink():
            raise AssertionError(f"Unexpected symlink in native fixture: {relative}")
        if entry.is_dir():
            directories.append(relative)
        elif entry.is_file():
            files[relative] = {
                "size": entry.stat().st_size,
                "sha256": digest(entry),
                "mtime": int(entry.stat().st_mtime),
            }
    return {"kind": "directory", "name": path.name, "directories": directories, "files": files}


def create(root: Path) -> dict[str, Path]:
    root.mkdir(parents=True, exist_ok=False)
    small = root / "native file 中文.txt"
    large = root / "cancel-and-retry.bin"
    folder = root / "native folder 中文"
    write_payload(small, 1024 * 1024 + 137, "native-file")
    write_payload(large, 32 * 1024 * 1024 + 37, "native-cancel")
    write_payload(folder / "read me.txt", 19_713, "native-directory-text")
    write_payload(folder / "子目录" / "payload.bin", 2 * 1024 * 1024 + 29, "native-directory-binary")
    write_payload(folder / "empty-file.txt", 0, "native-empty-file")
    (folder / "子目录" / "empty child").mkdir(parents=True)
    (folder / "another empty").mkdir()
    result = {"file": small, "large": large, "folder": folder}
    (root / "expected.json").write_text(
        json.dumps({key: inventory(path) for key, path in result.items()}, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    return result


def verify(expected: dict, source: Path, received: Path, *, timestamps: bool = False) -> dict:
    """Fail on missing, additional, or corrupted output; preserve empty directories."""
    if not received.exists():
        raise AssertionError(f"The native receiver did not export {source.name!r}")
    if inventory(source) != expected:
        raise AssertionError("The sender fixture changed after its original inventory was frozen")
    actual = inventory(received)
    if os.path.samefile(source, received):
        raise AssertionError("The receiver output aliases the source instead of containing a separate export")
    if expected["kind"] != actual["kind"]:
        raise AssertionError("Received output has the wrong filesystem type")
    if expected["kind"] == "file":
        for key in ("size", "sha256"):
            if expected[key] != actual[key]:
                raise AssertionError(f"Received file {key} does not match")
    else:
        if expected["directories"] != actual["directories"]:
            raise AssertionError("Received directory structure differs, including empty directories")
        if set(expected["files"]) != set(actual["files"]):
            raise AssertionError("Received directory contains missing or additional files")
        for relative, metadata in expected["files"].items():
            if os.path.samefile(source / relative, received / relative):
                raise AssertionError(f"Received {relative!r} aliases the sender fixture")
            for key in ("size", "sha256"):
                if metadata[key] != actual["files"][relative][key]:
                    raise AssertionError(f"Received {relative!r} has a different {key}")
            if timestamps and abs(metadata["mtime"] - actual["files"][relative]["mtime"]) > 1:
                raise AssertionError(f"Received {relative!r} did not preserve its TM1 timestamp")
    return {"verified": actual, "timestamps_checked": timestamps}

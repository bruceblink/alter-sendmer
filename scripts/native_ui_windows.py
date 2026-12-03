"""Bounded local JSON-pipe client for the Windows UI Automation driver."""

import json
from pathlib import Path
import queue
import subprocess
import threading


class WindowsDriver:
    evidence_metadata = {
        "accessibility": "Windows UI Automation; real native window and modal handles",
        "input": "set_text requires native focus and exact ValuePattern/TextPattern readback; attempt_text only dispatches a bounded real edit and delegates result verification to the case",
        "clipboard": "Edit operations restore the original data object and verify UnicodeText content or absence; other formats are not independently compared",
        "empty_edit": "Read-only ValuePattern/TextPattern inspection; input Undo and clipboard-copy restoration are not exercised by this inspection",
    }

    def __init__(self, output: Path):
        self.log = (output / "windows-driver.log").open("wb")
        self.process = subprocess.Popen(
            ["powershell.exe", "-NoLogo", "-NoProfile", "-Sta", "-File",
             str(Path(__file__).with_name("native-ui-windows-driver.ps1")), "-EvidenceDirectory", str(output)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
            text=True, encoding="utf-8", bufsize=1,
        )
        self.responses = queue.Queue()
        self.reader = threading.Thread(target=self.read_responses, daemon=True)
        self.reader.start()

    def read_responses(self) -> None:
        for line in self.process.stdout:
            self.responses.put(line)
        self.responses.put(None)

    def request(self, request: dict):
        if self.process.poll() is not None:
            raise RuntimeError("The Windows accessibility driver is no longer running")
        self.process.stdin.write(json.dumps(request, ensure_ascii=False) + "\n")
        self.process.stdin.flush()
        try:
            line = self.responses.get(timeout=25)
        except queue.Empty as error:
            # A timed-out response cannot be matched safely to a later request.
            # End only this owned pipe process and report unconfirmed restoration.
            self.process.terminate()
            self.process.wait(timeout=3)
            raise RuntimeError("Windows accessibility driver exceeded its bounded request deadline") from error
        if line is None:
            raise RuntimeError("Windows accessibility driver exited; inspect windows-driver.log")
        response = json.loads(line.lstrip("\ufeff"))
        if not response["ok"]:
            raise RuntimeError(response["error"])
        return response.get("value")

    def close(self) -> None:
        try:
            try:
                self.process.stdin.close()
            except BrokenPipeError:
                pass
            code = self.process.wait(timeout=5)
            if code != 0:
                raise RuntimeError(f"Windows native driver exited with {code}; clipboard/display restoration is unconfirmed")
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=3)
            raise RuntimeError("The Windows driver needed forced termination; clipboard/display restoration is unconfirmed")
        finally:
            self.log.close()

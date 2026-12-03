"""Additional real desktop boundary cases for the native acceptance runner.

All application changes use the runner's OS accessibility, keyboard, clipboard,
and file-picker operations. Files created here are ordinary transfer fixtures;
no application preferences, history, cache schema, or bridge state is injected.
"""

from __future__ import annotations

import hashlib
import json
import time

from native_acceptance_fixtures import digest


def _assert_absent(acceptance, app, identifiers) -> None:
    """Search the whole scroll area; a viewport-only tree cannot prove absence."""
    remaining = [identifier for identifier in identifiers if acceptance.find(app, identifier=identifier, scroll=True)]
    if remaining:
        raise AssertionError(f"Unexpected previous state remains in the native UI: {remaining}")


def _assert_no_previous_result(acceptance, app) -> None:
    _assert_absent(acceptance, app, ("completed-name", "completion-status", "active-transfer-progress"))


def _inspect_empty_input(acceptance, app, wait_for) -> dict:
    a = acceptance
    primary = a.match(app, "receiver.startReceiving", "receive-primary", role="Button")
    wait_for(
        "the disabled native receive action with an empty ticket",
        lambda: (control := a.ui(app, "find", match=primary, scroll=True)) is not None and not control["enabled"],
    )
    result = a.ui(
        app, "inspect_empty_edit",
        match=a.match(app, "receiver.ticketLabel", "receive-ticket", role="Edit"),
        disabled_match=primary,
    )
    if not result.get("empty") or result.get("original_utf8_bytes") != 0:
        raise AssertionError("Native inspection found a nonempty receiver ticket")
    return result


def target_conflict_and_terminal_edit(acceptance, wait_for) -> dict:
    """Protect a pre-existing export, recover through a picker, then edit 100%."""
    a = acceptance
    for app in a.instances:
        a.reset(app)
    source = a.fixtures["file"]
    a.choose_source(source)
    ticket = a.start_sender()
    output = a.choose_output("same-name-conflict")
    original = output / source.name
    sentinel = b"Existing user file: native acceptance must preserve these bytes.\n"
    with original.open("xb") as stream:
        stream.write(sentinel)
    original_sha = digest(original)
    original_size = original.stat().st_size
    history_path = a.receiver.profile / "data/history.json"
    history_before = json.loads(history_path.read_text(encoding="utf-8"))
    a.paste_ticket(ticket)
    a.press(a.receiver, "receiver.startReceiving", "receive-primary", role="Button")
    wait_for(
        "the native destination-conflict error",
        lambda: a.find(a.receiver, identifier="workspace-error", contains=a.text(a.receiver, "errors.targetConflict"), scroll=True),
        timeout=60,
    )
    # Wait for real cleanup to release resource changes, not only the error event.
    wait_for(
        "the native output picker after the failed transfer cleanup",
        lambda: (a.find(a.receiver, "browse", "choose_save", scroll=True) or {}).get("enabled"),
        timeout=20,
    )
    if digest(original) != original_sha or original.stat().st_size != original_size:
        raise AssertionError("A conflicting receive changed the existing destination file")
    def conflict_record():
        history = json.loads(history_path.read_text(encoding="utf-8"))
        if history[:len(history_before)] != history_before:
            raise AssertionError("The conflict changed earlier persisted history")
        added = history[len(history_before):]
        if not added:
            return None
        if len(added) != 1 or added[0].get("role") != "receiver" or added[0].get("outcome") != "failed" or added[0].get("error_code") != "target_conflict":
            raise AssertionError("The new receive did not produce exactly one failed target_conflict record")
        return added[0]

    conflict = wait_for("the new persisted target-conflict outcome", conflict_record)
    a.find(a.receiver, identifier="workspace-error", contains=a.text(a.receiver, "errors.targetConflict"), scroll=True)
    a.capture(a.receiver, "target-conflict-preserved")

    recovered = a.choose_output("conflict-recovered")
    wait_for(
        "the receive action after choosing a new destination",
        lambda: (a.find(a.receiver, "receiver.startReceiving", "receive-primary", scroll=True) or {}).get("enabled"),
    )
    a.press(a.receiver, "receiver.startReceiving", "receive-primary", role="Button")
    recovered_result = a.complete(source, recovered)
    a.capture(a.receiver, "conflict-recovered-completed")

    # Exercise the reviewed regression from an actual completed native transfer.
    # A malformed next ticket must not keep the previous 100% or completed item.
    invalid_ticket = "native-acceptance-invalid-next-ticket"
    match = a.match(a.receiver, "receiver.ticketLabel", "receive-ticket", role="Edit")
    a.ui(a.receiver, "set_text", match=match, value=invalid_ticket)
    wait_for("the edited native ticket", lambda: a.value(a.receiver, "receiver.ticketLabel", "receive-ticket") == invalid_ticket)
    _assert_no_previous_result(a, a.receiver)
    a.press(a.receiver, "receiver.startReceiving", "receive-primary", role="Button")
    wait_for(
        "the native invalid-ticket preflight error",
        lambda: a.find(a.receiver, identifier="workspace-error", contains=a.text(a.receiver, "receiver.invalidTicket"), scroll=True),
    )
    progress = a.find(a.receiver, identifier="active-transfer-progress", scroll=True)
    percentages = [progress["name"]] if progress else []
    if any(not value.startswith("0%") for value in percentages):
        raise AssertionError("The new invalid attempt reused the previous transfer's nonzero progress")
    _assert_absent(a, a.receiver, ("completed-name", "completion-status"))
    a.find(a.receiver, identifier="workspace-error", contains=a.text(a.receiver, "receiver.invalidTicket"), scroll=True)
    a.capture(a.receiver, "edited-terminal-ticket-reset")

    # Failed/Idle do not render an activity card. Observe a real Connecting card
    # with a valid but no-longer-shared ticket instead of calling absence '0%'.
    a.stop_sender()
    a.ui(a.receiver, "set_text", match=match, value=ticket)
    a.press(a.receiver, "receiver.startReceiving", "receive-primary", role="Button")
    connecting = wait_for(
        "a real active progress label for the stopped sender ticket",
        lambda: a.find(a.receiver, identifier="active-transfer-progress", scroll=True),
        timeout=30,
    )
    if connecting["name"] != "0%":
        raise AssertionError("A new connection to the stopped sender reused the previous nonzero progress")
    a.capture(a.receiver, "new-connection-zero-progress")
    a.press(a.receiver, "receiver.stopReceiving", "stop-active-transfer", role="Button")
    wait_for(
        "receiver cleanup after the stopped-sender connection",
        lambda: (a.find(a.receiver, "transfer.newTransfer", "new_transfer", scroll=True) or {}).get("enabled"),
        timeout=20,
    )
    for app in a.instances:
        a.reset(app)
    a.choose_source(source)
    a.start_sender()
    final_output = a.choose_output("after-terminal-edit")
    a.paste_ticket(a.tickets[-1])
    a.press(a.receiver, "receiver.startReceiving", "receive-primary", role="Button")
    final_result = a.complete(source, final_output)
    a.stop_sender()
    if digest(original) != original_sha or original.stat().st_size != original_size:
        raise AssertionError("Recovery unexpectedly changed the original conflicting destination")
    return {
        "existing_file": {"size": original_size, "sha256_before": original_sha, "sha256_after": digest(original)},
        "conflict_history_entry": conflict,
        "recovered_export": recovered_result,
        "terminal_edit_cleared_completion": True,
        "invalid_next_attempt_percentages": percentages,
        "new_connection_observed_progress": connecting["name"],
        "new_connection_used_stopped_sender_ticket": True,
        "post_edit_export": final_result,
    }


def new_transfer_reset(acceptance, wait_for) -> dict:
    """Reset actual completed sender/receiver states and inspect empty controls."""
    a = acceptance
    evidence = {}
    for app in a.instances:
        a.navigate(app, "workspace")
        if not a.find(app, "transfer.newTransfer", "new_transfer", scroll=True):
            raise AssertionError(f"The completed {app.name} has no native New Transfer action")
        a.reset(app)
        a.ui(app, "scroll_top")
        # Establish the reset before Linux's explicit reversible edit probe can
        # trigger onChange. The probe must never mask stale completion or errors.
        _assert_no_previous_result(a, app)
        _assert_absent(a, app, ("selected-name", "sender-ticket", "workspace-error"))
        primary = a.find(app, "receiver.startReceiving", "receive-primary", scroll=True)
        if not primary or primary.get("enabled"):
            raise AssertionError("The receive action must be present and disabled with no ticket")
        if not (a.find(app, "workspace.chooseSource", "choose-source", scroll=True) or {}).get("enabled"):
            raise AssertionError("New Transfer did not restore the source picker")
        empty_inspection = _inspect_empty_input(a, app, wait_for)
        # Observe settled controls without repeating the input mutation probe.
        samples = 0
        for _ in range(3):
            control = a.find(app, "receiver.startReceiving", "receive-primary", scroll=True)
            if not control or control.get("enabled"):
                raise AssertionError("The settled empty transfer unexpectedly enables receiving")
            samples += 1
            time.sleep(0.2)
        _assert_no_previous_result(a, app)
        a.ui(app, "scroll_top")
        a.capture(app, f"new-transfer-reset-{app.name}")
        evidence[app.name] = {"empty_ticket_inspection": empty_inspection, "source_cleared": True, "completion_cleared": True, "settled_control_samples": samples}
    return evidence


def unicode_ticket_byte_boundaries(acceptance, wait_for) -> dict:
    """Use real edit and clipboard paths at the UTF-8 byte boundary."""
    a, app = acceptance, acceptance.receiver
    a.navigate(app, "workspace")
    accepted = "界" * 5460 + "🙂"
    rejected = accepted + "x"
    if len(accepted.encode("utf-8")) != 16_384 or len(rejected.encode("utf-8")) != 16_385:
        raise AssertionError("The multibyte fixture does not reach the intended byte boundary")
    match = a.match(app, "receiver.ticketLabel", "receive-ticket", role="Edit")
    a.ui(app, "set_text", match=match, value=accepted)
    wait_for("the exact 16,384-byte native edit", lambda: a.value(app, "receiver.ticketLabel", "receive-ticket") == accepted)
    # A fresh error must follow this rejected edit. An unchanged old error
    # cannot turn ignored keyboard events into a successful rejection test.
    _assert_absent(a, app, ("workspace-error",))
    rejected_edit = a.ui(app, "attempt_text", match=match, value=rejected)
    if not rejected_edit.get("dispatched") or rejected_edit.get("accepted") is not None or not rejected_edit.get("verification_delegated"):
        raise AssertionError("The rejected edit must be reported as an attempt, not an accepted input")
    error_text = a.text(app, "receiver.ticketTooLong").replace("{{max}}", "16384")
    wait_for("the native byte-limit error", lambda: a.find(app, identifier="workspace-error", contains=error_text, scroll=True))
    if a.value(app, "receiver.ticketLabel", "receive-ticket") != accepted:
        raise AssertionError("The rejected 16,385-byte edit did not preserve the full accepted value")

    # Verify the explicit paste action separately from an accessibility SetValue.
    a.ui(app, "set_text", match=match, value="short-value-before-paste")
    wait_for("the replacement native input", lambda: a.value(app, "receiver.ticketLabel", "receive-ticket") == "short-value-before-paste")
    a.driver.request({"op": "clipboard_write", "value": accepted})
    a.paste_ticket(accepted)
    _assert_absent(a, app, ("workspace-error",))
    a.driver.request({"op": "clipboard_write", "value": rejected})
    a.press(app, "receiver.pasteFromClipboard", "paste_ticket", role="Button")
    wait_for("the native paste byte-limit error", lambda: a.find(app, identifier="workspace-error", contains=error_text, scroll=True))
    if a.value(app, "receiver.ticketLabel", "receive-ticket") != accepted:
        raise AssertionError("The rejected clipboard paste truncated or replaced the last accepted ticket")
    a.find(app, identifier="workspace-error", contains=error_text, scroll=True)
    a.capture(app, "unicode-ticket-byte-limit")
    clear_edit = a.ui(app, "attempt_text", match=match, value="")
    if not clear_edit.get("dispatched") or clear_edit.get("accepted") is not None or not clear_edit.get("verification_delegated"):
        raise AssertionError("Clearing must remain unconfirmed until the native empty-input inspection")
    cleared = _inspect_empty_input(a, app, wait_for)
    return {
        "accepted_utf8_bytes": 16_384, "rejected_utf8_bytes": 16_385,
        "accepted_unicode_scalars": len(accepted), "includes_non_bmp_character": True,
        "accepted_sha256": hashlib.sha256(accepted.encode("utf-8")).hexdigest(),
        "native_edit_checked": True, "explicit_clipboard_paste_checked": True,
        "rejected_value_preserved_previous_input": True,
        "rejected_edit_attempt": rejected_edit, "clear_edit_attempt": clear_edit,
        "fresh_error_checked_before_each_rejection": True,
        "cleared_input_inspection": cleared,
    }

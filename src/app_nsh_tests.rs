//! NSH host boundary tests use the same policies as the command dispatcher.

use super::*;

#[test]
fn either_active_role_and_pending_cleanup_lock_resource_changes() {
    for phase in [
        TransferPhase::Preparing,
        TransferPhase::Sharing,
        TransferPhase::Connecting,
        TransferPhase::Metadata,
        TransferPhase::Transporting,
        TransferPhase::Exporting,
        TransferPhase::Finalizing,
        TransferPhase::Stopping,
    ] {
        assert!(transfer_resources_busy(
            phase,
            TransferPhase::Idle,
            false,
            false
        ));
        assert!(transfer_resources_busy(
            TransferPhase::Idle,
            phase,
            false,
            false
        ));
    }
    assert!(transfer_resources_busy(
        TransferPhase::Failed,
        TransferPhase::Idle,
        false,
        true
    ));
    assert!(transfer_resources_busy(
        TransferPhase::Idle,
        TransferPhase::Completed,
        true,
        false
    ));
    assert!(!transfer_resources_busy(
        TransferPhase::Failed,
        TransferPhase::Completed,
        false,
        false
    ));
}

#[test]
fn resource_commands_require_idle_but_stopping_and_readonly_actions_remain_available() {
    for action in [
        "choose_send",
        "choose_folder",
        "choose_save",
        "set_ticket",
        "paste_ticket",
        "import_ticket",
        "start_send",
        "retry_send",
        "start_receive",
        "retry_receive",
        "new_transfer",
        "set_relay",
        "set_auto_copy",
        "save_preferences",
        "set_retry",
        "set_chunk",
        "set_max_receivers",
        "set_session_lifetime",
        "set_manifest",
        "set_recovery",
        "set_cache_ttl",
        "set_upload_rate",
        "clear_upload_rate",
        "prune_cache",
        "install_update",
    ] {
        assert!(
            command_requires_idle(action),
            "{action} must not change active transfer semantics"
        );
    }
    for action in [
        "stop_send",
        "stop_receive",
        "request_state",
        "copy_ticket",
        "diagnostics",
        "save_diagnostics",
        "set_theme",
        "set_locale",
    ] {
        assert!(
            !command_requires_idle(action),
            "{action} must remain available while transferring"
        );
    }
}

#[test]
fn interrupted_history_never_claims_success_or_verified_contents() {
    for locale in Locale::all() {
        for outcome in ["cancelled", "stopped", "failed", "expired"] {
            let entry = HistoryEntry {
                role: "receiver".into(),
                path: "report.txt".into(),
                size: 8,
                duration_ms: 1000,
                speed: 8,
                date: "42".into(),
                outcome: outcome.into(),
                ticket: None,
                session_id: None,
                error_code: None,
                error_phase: None,
            };
            let detail = history_detail(&entry, *locale);
            assert!(detail.starts_with(&history_outcome_label(outcome, *locale)));
            assert_ne!(
                history_outcome_label(outcome, *locale),
                history_outcome_label("completed", *locale)
            );
            assert!(!detail.contains("已完成校验"));
            assert!(!detail.contains("verified"));
        }
    }
}

#[test]
fn settings_theme_roundtrips_without_accepting_unknown_values() {
    for theme in [Theme::System, Theme::Light, Theme::Dark] {
        assert_eq!(parse_theme(theme_name(theme)), Some(theme));
    }
    assert_eq!(parse_theme("automatic-but-unsupported"), None);
}

#[test]
fn command_ack_roundtrip_preserves_rejected_edit_sequence() {
    let action: NshAction = serde_json::from_value(serde_json::json!({
        "action": "set_ticket", "value": "x".repeat(MAX_TICKET_LEN + 1), "request_id": 42
    }))
    .unwrap();
    assert_eq!(action.request_id, Some(42));
    assert!(!ticket_replacement_fits_limit(
        0,
        0,
        action.value.as_ref().unwrap().len()
    ));
    let snapshot = NshSnapshot {
        receive_ticket: "previous-value".into(),
        last_request_id: 42,
        error: "too long".into(),
        ..Default::default()
    };
    let encoded = serde_json::to_value(snapshot).unwrap();
    assert_eq!(encoded["last_request_id"], 42);
    assert_eq!(encoded["receive_ticket"], "previous-value");
}

#[test]
fn history_timestamps_are_readable_utc_and_preserve_unparseable_legacy_values() {
    assert_eq!(format_history_timestamp("0"), "1970-01-01 00:00:00 UTC");
    assert_eq!(
        format_history_timestamp("1796169600"),
        "2026-12-02 00:00:00 UTC"
    );
    assert_eq!(format_history_timestamp("-1"), "1969-12-31 23:59:59 UTC");
    for value in [
        "2020-01-02",
        "not-a-timestamp",
        "9223372036854775807",
        "18446744073709551615",
    ] {
        assert_eq!(format_history_timestamp(value), value);
    }
}

fn previous_receive_progress() -> Progress {
    Progress {
        processed: 750_000,
        total: 1_000_000,
        speed: 500_000.0,
        current_name: Some("previous-download.bin".into()),
        completed_files: 2,
        total_files: 3,
    }
}

fn assert_empty_receive_snapshot(progress: &Progress, files: &[String]) {
    let snapshot = nsh_progress_snapshot(progress, Locale::English);
    assert_eq!(snapshot.percentage, 0);
    assert_eq!(snapshot.size, "0 B");
    assert_eq!(snapshot.detail, "0 B / 0 B · 0 B/s");
    assert_eq!(progress.processed, 0);
    assert_eq!(progress.total, 0);
    assert!(progress.files_label("files").is_empty());
    assert!(progress.current_name.is_none());
    assert!(files.is_empty());
}

#[test]
fn editing_a_finished_receive_clears_the_next_attempts_visible_progress() {
    for mut phase in [TransferPhase::Completed, TransferPhase::Failed] {
        let mut progress = previous_receive_progress();
        let mut files = vec!["previous-download.bin".to_owned()];
        assert!(reset_receive_edit_state(
            &mut phase,
            &mut progress,
            &mut files
        ));
        assert_eq!(phase, TransferPhase::Idle);
        assert!(receive_start_allowed(phase, false, "new-ticket"));
        assert!(!receive_start_allowed(phase, true, "new-ticket"));
        assert_empty_receive_snapshot(&progress, &files);
    }
    assert!(!receive_start_allowed(TransferPhase::Idle, false, "  "));
}

#[test]
fn a_new_attempt_clears_stale_progress_before_preflight_can_fail() {
    // An idle phase alone is not evidence that another input path cleared the old counters.
    let mut progress = previous_receive_progress();
    let mut files = vec!["previous-download.bin".to_owned()];
    clear_receive_progress(&mut progress, &mut files);
    assert!(!ticket_is_valid("not-a-ticket"));
    assert_empty_receive_snapshot(&progress, &files);
}

#[test]
fn an_edit_does_not_clear_an_active_receives_visible_progress() {
    for mut phase in [TransferPhase::Transporting, TransferPhase::Stopping] {
        let original_phase = phase;
        let mut progress = previous_receive_progress();
        let before = nsh_progress_snapshot(&progress, Locale::English);
        let mut files = vec!["previous-download.bin".to_owned()];
        assert!(!reset_receive_edit_state(
            &mut phase,
            &mut progress,
            &mut files
        ));
        assert_eq!(phase, original_phase);
        assert_eq!(nsh_progress_snapshot(&progress, Locale::English), before);
        assert_eq!(files, vec!["previous-download.bin".to_owned()]);
    }
}

#[test]
fn active_progress_snapshot_includes_existing_file_counts_in_every_locale() {
    let progress = Progress {
        completed_files: 0,
        total_files: 3,
        ..previous_receive_progress()
    };
    for locale in Locale::all() {
        let snapshot = nsh_progress_snapshot(&progress, *locale);
        let unit = locale
            .lookup("transfer.files")
            .expect("translated file unit");
        assert!(snapshot.detail.ends_with(&format!(" · 0/3 {unit}")));
        assert!(
            snapshot
                .detail
                .starts_with(&progress.transfer_stats_label())
        );
        assert_eq!(snapshot.percentage, 75);
    }
}

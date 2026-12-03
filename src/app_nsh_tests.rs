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
        "start_send",
        "retry_send",
        "start_receive",
        "retry_receive",
        "new_transfer",
        "set_relay",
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
        processed: 4096,
        total: 8192,
        speed: 512.0,
        current_name: Some("previous.bin".into()),
        completed_files: 1,
        total_files: 2,
    }
}

#[test]
fn editing_a_completed_or_failed_receive_clears_all_progress_fields() {
    for mut phase in [TransferPhase::Completed, TransferPhase::Failed] {
        let mut progress = previous_receive_progress();
        assert!(reset_receive_edit_state(&mut phase, &mut progress));
        assert_eq!(phase, TransferPhase::Idle);
        assert_eq!(progress.processed, 0);
        assert_eq!(progress.total, 0);
        assert_eq!(progress.speed, 0.0);
        assert!(progress.current_name.is_none());
        assert_eq!(progress.completed_files, 0);
        assert_eq!(progress.total_files, 0);
        assert_eq!(progress.percentage(), 0.0);
        assert_eq!(progress.transfer_stats_label(), "0 B / 0 B · 0 B/s");
        assert!(progress.files_label("files").is_empty());
        assert!(receive_start_allowed(phase, false, "new-ticket"));
        assert!(!receive_start_allowed(phase, true, "new-ticket"));
    }
    assert!(!receive_start_allowed(TransferPhase::Idle, false, "  "));
}

#[test]
fn receive_edit_reset_preserves_nonterminal_progress() {
    for mut phase in [
        TransferPhase::Idle,
        TransferPhase::Preparing,
        TransferPhase::Sharing,
        TransferPhase::Connecting,
        TransferPhase::Metadata,
        TransferPhase::Transporting,
        TransferPhase::Exporting,
        TransferPhase::Finalizing,
        TransferPhase::Stopping,
    ] {
        let original_phase = phase;
        let mut progress = previous_receive_progress();
        assert!(!reset_receive_edit_state(&mut phase, &mut progress));
        assert_eq!(phase, original_phase);
        assert_eq!(progress.processed, 4096);
        assert_eq!(progress.total, 8192);
        assert_eq!(progress.speed, 512.0);
        assert_eq!(progress.current_name.as_deref(), Some("previous.bin"));
        assert_eq!(progress.completed_files, 1);
        assert_eq!(progress.total_files, 2);
    }
}

//! Resolves ordering between control-task results and the independent event channel.

use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum EventProjection {
    Full,
    MetadataOnly,
    ReadyStarted,
}

/// A reaped receiver task and a ready sender handle are stronger evidence than queued events.
pub(super) fn event_projection(
    role: Role,
    receiver_has_owner: bool,
    sender_preparing: bool,
    sender_ready: bool,
    event: &TransferEventData,
) -> EventProjection {
    match role {
        Role::Receiver if !receiver_has_owner => EventProjection::MetadataOnly,
        Role::Sender if !sender_preparing && !sender_ready => EventProjection::MetadataOnly,
        Role::Sender if sender_ready && matches!(event, TransferEventData::Started) => {
            EventProjection::ReadyStarted
        }
        _ => EventProjection::Full,
    }
}

/// Late structured failures fill the recorded failure without replacing its actual outcome.
pub(super) fn enrich_history_metadata(
    entry: &mut HistoryEntry,
    state: &EventSessionState,
    event: &TransferEvent,
) -> bool {
    let role = if event.role == Role::Sender {
        "sender"
    } else {
        "receiver"
    };
    if entry.role != role
        || entry
            .session_id
            .as_deref()
            .is_some_and(|id| id != event.session_id.as_str())
    {
        return false;
    }
    let previous = (
        entry.session_id.clone(),
        entry.error_code.clone(),
        entry.error_phase.clone(),
    );
    entry.session_id = Some(event.session_id.as_str().to_owned());
    if entry.outcome == "failed" && matches!(event.event, TransferEventData::Failed { .. }) {
        entry.error_code = state.error_code.clone();
        entry.error_phase = state.error_phase.clone();
    }
    previous
        != (
            entry.session_id.clone(),
            entry.error_code.clone(),
            entry.error_phase.clone(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sendmer::{TransferErrorCode, TransferSessionId};

    fn event(sequence: u64, phase: CoreTransferPhase, event: TransferEventData) -> TransferEvent {
        TransferEvent::new(
            TransferSessionId::new(),
            sequence,
            1,
            Role::Receiver,
            phase,
            event,
        )
    }

    #[test]
    fn receive_result_before_queued_events_keeps_the_settled_phase() {
        for settled in [TransferPhase::Completed, TransferPhase::Failed] {
            let mut phase = settled;
            for event in [
                TransferEventData::Started,
                TransferEventData::Progress {
                    processed: 8,
                    total: 8,
                    speed_bytes_per_sec: 1.0,
                },
                TransferEventData::Completed,
            ] {
                let policy = event_projection(Role::Receiver, false, false, false, &event);
                if policy == EventProjection::Full {
                    phase = ui_phase_for_core(Role::Receiver, CoreTransferPhase::Finalizing);
                }
                assert_eq!(policy, EventProjection::MetadataOnly);
                assert_eq!(
                    phase, settled,
                    "queued event must not revive a reaped receive task"
                );
            }
        }
    }

    #[test]
    fn sender_ready_before_started_keeps_the_ready_control_state() {
        assert_eq!(
            event_projection(
                Role::Sender,
                false,
                false,
                true,
                &TransferEventData::Started
            ),
            EventProjection::ReadyStarted
        );
        assert_eq!(
            event_projection(
                Role::Sender,
                false,
                true,
                false,
                &TransferEventData::Started
            ),
            EventProjection::Full
        );
        assert_eq!(
            event_projection(
                Role::Receiver,
                true,
                false,
                false,
                &TransferEventData::Started
            ),
            EventProjection::Full
        );
        assert_eq!(
            event_projection(
                Role::Sender,
                false,
                false,
                false,
                &TransferEventData::Started
            ),
            EventProjection::MetadataOnly
        );
        assert_eq!(
            event_projection(
                Role::Sender,
                false,
                false,
                false,
                &TransferEventData::Progress {
                    processed: 1,
                    total: 2,
                    speed_bytes_per_sec: 1.0
                }
            ),
            EventProjection::MetadataOnly
        );
    }

    #[test]
    fn late_failure_metadata_enriches_history_without_overwriting_success() {
        let error = TransferError::new(
            TransferErrorCode::TargetConflict,
            CoreTransferPhase::Exporting,
            false,
            "target exists",
        );
        let event = event(
            2,
            CoreTransferPhase::Exporting,
            TransferEventData::Failed { error },
        );
        let state = EventSessionState {
            error_code: Some("target_conflict".into()),
            error_phase: Some("exporting".into()),
            retryable: Some(false),
            ..Default::default()
        };
        let mut entry = HistoryEntry {
            role: "receiver".into(),
            path: "report.txt".into(),
            size: 8,
            duration_ms: 1,
            speed: 8,
            date: "42".into(),
            outcome: "failed".into(),
            ticket: None,
            session_id: None,
            error_code: None,
            error_phase: None,
        };
        assert!(enrich_history_metadata(&mut entry, &state, &event));
        assert_eq!(entry.error_code.as_deref(), Some("target_conflict"));
        assert_eq!(entry.error_phase.as_deref(), Some("exporting"));
        assert_eq!(entry.outcome, "failed");
        entry.outcome = "completed".into();
        entry.error_code = None;
        entry.error_phase = None;
        assert!(!enrich_history_metadata(&mut entry, &state, &event));
        assert_eq!(entry.outcome, "completed");
        assert_eq!(entry.error_code, None);
    }
}

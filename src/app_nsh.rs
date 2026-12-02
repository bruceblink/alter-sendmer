//! AlterSendmer 宿主与 NSH 页面之间的权威状态和受控动作。

use super::*;
use crate::nsh_bridge::{NshAction, NshHistorySnapshot, NshSnapshot, NshTransferSnapshot};

#[path = "app_nsh_preferences.rs"]
mod preferences;

impl AlterSendmeApp {
    /// Publish only changed state; request_state explicitly invalidates this cache after mounting.
    pub(crate) fn publish_nsh_state(&self) {
        let Ok(value) = serde_json::to_value(self.nsh_snapshot()) else {
            return;
        };
        if self.nsh_last_snapshot.borrow().as_ref() == Some(&value) {
            return;
        }
        *self.nsh_last_snapshot.borrow_mut() = Some(value.clone());
        (self.nsh_events)("nsh.state", value);
    }

    pub(crate) fn is_transfer_busy(&self) -> bool {
        transfer_resources_busy(
            self.send_phase,
            self.receive_phase,
            self.receive_done.is_some(),
            self.send_cleanup_done.is_some(),
        ) || self.send_abort.is_some()
    }

    fn nsh_snapshot(&self) -> NshSnapshot {
        let busy = self.is_transfer_busy() || self.update_installing;
        let has_input = !self.ticket_input.trim().is_empty();
        let progress = if self.receive_phase != TransferPhase::Idle {
            &self.receive_progress
        } else {
            &self.send_progress
        };
        let history_entries = self.nsh_history_entries();
        NshSnapshot {
            last_request_id: self.nsh_last_request_id,
            selected_name: self
                .selected_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
            ticket: self.ticket.clone().unwrap_or_default(),
            receive_ticket: self.ticket_input.clone(),
            save_path: self.save_path.to_string_lossy().to_string(),
            locale: self.locale.code().to_owned(),
            theme: theme_name(self.theme).to_owned(),
            status: self.status.clone(),
            error: self.error.clone().unwrap_or_default(),
            send_phase: diagnostic_phase_name(self.send_phase).to_owned(),
            receive_phase: diagnostic_phase_name(self.receive_phase).to_owned(),
            processed: progress.processed,
            total: progress.total,
            busy,
            can_start_send: !busy
                && self.selected_path.is_some()
                && self.send_phase == TransferPhase::Idle,
            can_start_receive: receive_start_allowed(self.receive_phase, busy, &self.ticket_input),
            can_retry_send: !busy
                && self.selected_path.is_some()
                && self.send_phase == TransferPhase::Failed
                && self.sender_event_state.retryable != Some(false),
            can_retry_receive: !busy && has_input && self.receive_can_retry(),
            can_reset: !busy,
            can_reveal: !busy && !self.completed_stopped && self.completed_path.is_some(),
            cache_enabled: self.preferences.receive_cache_enabled,
            relay_enabled: self.preferences.relay != "disabled",
            cache_maintenance_running: self.cache_maintenance_running,
            upload_rate_input: self.upload_rate_input.clone(),
            settings: self.nsh_settings(),
            completed_name: self.completed_name.clone().unwrap_or_default(),
            completed_size: format_bytes(self.completed_size),
            completed_detail: self.nsh_completion_detail(),
            completed_stopped: self.completed_stopped,
            update_status: self.update_status.clone().unwrap_or_default(),
            update_busy: self.update_checking || self.update_installing,
            update_available: self.update_info.is_some(),
            recent_history: history_entries
                .iter()
                .take(5)
                .map(|entry| format!("{} · {} · {}", entry.name, entry.outcome, entry.size))
                .collect(),
            diagnostics: self.diagnostics.clone().unwrap_or_default(),
            latest_history_detail: history_entries
                .first()
                .map(|entry| entry.detail.clone())
                .unwrap_or_default(),
            active_transfers: self.nsh_active_transfers(),
            history_entries,
        }
    }

    pub(crate) fn receive_can_retry(&self) -> bool {
        (self.receive_phase == TransferPhase::Failed
            && self.receiver_event_state.retryable != Some(false))
            || (self.receive_phase == TransferPhase::Completed && self.completed_stopped)
    }

    fn nsh_completion_detail(&self) -> String {
        if self.completed_name.is_none() {
            return String::new();
        }
        format!(
            "{} · {}: {:.1} s",
            self.text(if self.completed_stopped {
                "transfer.stopped"
            } else {
                "transfer.complete"
            }),
            self.text("transfer.duration"),
            self.completed_duration.as_secs_f64()
        )
    }

    fn nsh_active_transfers(&self) -> Vec<NshTransferSnapshot> {
        [Role::Sender, Role::Receiver]
            .into_iter()
            .filter_map(|role| self.nsh_transfer_snapshot(role))
            .collect()
    }

    fn nsh_transfer_snapshot(&self, role: Role) -> Option<NshTransferSnapshot> {
        let (phase, progress, name, direction, action) = match role {
            Role::Sender => (
                self.send_phase,
                &self.send_progress,
                self.selected_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|name| name.to_string_lossy().to_string()),
                "send",
                "stop_send",
            ),
            Role::Receiver => (
                self.receive_phase,
                &self.receive_progress,
                self.receive_files.first().cloned(),
                "receive",
                "stop_receive",
            ),
        };
        let cleaning = match role {
            Role::Sender => self.send_cleanup_done.is_some() && self.send_abort.is_none(),
            Role::Receiver => self.receive_done.is_some() && !phase.is_active(),
        };
        (phase.is_active() || cleaning).then(|| NshTransferSnapshot {
            name: name.unwrap_or_else(|| self.text("state.preparing")),
            direction: self.text(direction),
            status: state_label(
                if cleaning {
                    TransferPhase::Stopping
                } else {
                    phase
                },
                self.locale,
            ),
            phase: diagnostic_phase_name(phase).to_owned(),
            action: action.to_owned(),
            can_stop: phase.is_active() && phase != TransferPhase::Stopping && !cleaning,
            ..nsh_progress_snapshot(progress, self.locale)
        })
    }

    fn nsh_history_entries(&self) -> Vec<NshHistorySnapshot> {
        self.history
            .iter()
            .rev()
            .map(|entry| NshHistorySnapshot {
                name: history_display_name(&entry.path),
                size: format_bytes(entry.size),
                direction: self.text(if entry.role == "sender" {
                    "send"
                } else {
                    "receive"
                }),
                outcome: history_outcome_label(&entry.outcome, self.locale),
                outcome_code: entry.outcome.clone(),
                timestamp: format_history_timestamp(&entry.date),
                detail: history_detail(entry, self.locale),
            })
            .collect()
    }

    /// Commands are serialized here. UI disabled states never replace the host-side guard.
    pub(crate) fn handle_nsh_action(&mut self, action: NshAction, cx: &mut Context<Self>) {
        if let Some(request_id) = action.request_id {
            self.nsh_last_request_id = self.nsh_last_request_id.max(request_id);
        }
        if action.action == "request_state" {
            *self.nsh_last_snapshot.borrow_mut() = None;
        } else if command_requires_idle(&action.action)
            && (self.is_transfer_busy() || self.update_installing)
        {
            self.publish_nsh_state();
            return;
        } else {
            self.dispatch_nsh_action(action, cx);
        }
        self.publish_nsh_state();
    }

    fn dispatch_nsh_action(&mut self, action: NshAction, cx: &mut Context<Self>) {
        match action.action.as_str() {
            "choose_send" => self.choose_send_path(cx),
            "choose_folder" => self.choose_send_folder(cx),
            "start_send" => self.start_sharing(cx),
            "retry_send" => self.retry_send(cx),
            "set_ticket" => self.set_nsh_ticket(action.value.unwrap_or_default(), cx),
            "paste_ticket" => self.paste_ticket(cx),
            "import_ticket" => self.import_ticket(cx),
            "start_receive" => self.begin_or_retry_receiving(cx),
            "retry_receive" => self.retry_receive(cx),
            "choose_save" => self.choose_save_path(cx),
            "copy_ticket" => self.copy_ticket(cx),
            "save_ticket" => self.save_ticket(cx),
            "reveal_completed" => self.reveal_completed_path(cx),
            "open_shared_folder" => self.open_shared_folder(cx),
            "clear_history" => self.clear_history(cx),
            "diagnostics" => self.run_diagnostics(cx),
            "save_diagnostics" => self.save_diagnostics(cx),
            "stop_send" => self.stop_sharing(cx),
            "stop_receive" => self.stop_receiving(cx),
            "stop" => {
                if self.send_phase.is_active() {
                    self.stop_sharing(cx);
                } else if self.receive_phase.is_active() {
                    self.stop_receiving(cx);
                }
            }
            "new_transfer" => self.new_transfer(cx),
            "check_updates" => self.check_for_updates(true, cx),
            "install_update" => {
                if self.update_info.is_some() {
                    self.open_update_or_check(cx);
                }
            }
            "sponsor" => self.open_sponsor_page(cx),
            "save_preferences" => self.save_preferences(cx),
            _ => self.dispatch_nsh_preference(action, cx),
        }
    }

    fn dispatch_nsh_preference(&mut self, action: NshAction, cx: &mut Context<Self>) {
        match action.action.as_str() {
            "toggle_recovery" => self.toggle_receive_cache(cx),
            "toggle_relay" => self.cycle_relay(cx),
            "cycle_retry" => self.cycle_retry_limit(cx),
            "cycle_chunk" => self.cycle_download_chunk(cx),
            "cycle_max_receivers" => self.cycle_max_receivers(cx),
            "cycle_session_lifetime" => self.cycle_session_lifetime(cx),
            "toggle_manifest" => self.toggle_manifest_mode(cx),
            "cycle_cache_ttl" => self.cycle_receive_cache_ttl(cx),
            "prune_cache" => self.prune_receive_cache(cx),
            "clear_upload_rate" => self.clear_upload_rate(cx),
            "set_upload_rate" => {
                let range = 0..self.upload_rate_input.encode_utf16().count();
                self.replace_upload_rate(Some(range), &action.value.unwrap_or_default());
                cx.notify();
            }
            "set_locale" => {
                if let Some(locale) = Locale::all()
                    .iter()
                    .copied()
                    .find(|locale| Some(locale.code()) == action.value.as_deref())
                {
                    self.select_locale(locale, cx);
                }
            }
            "set_theme" => {
                if let Some(theme) = parse_theme(action.value.as_deref().unwrap_or_default()) {
                    self.theme = theme;
                    persist_theme(theme);
                    cx.notify();
                }
            }
            _ => {
                if !self.set_nsh_preference(
                    &action.action,
                    action.value.as_deref().unwrap_or_default(),
                    cx,
                ) {
                    tracing::debug!("ignored invalid or unknown NSH action");
                }
            }
        }
    }

    pub(crate) fn set_nsh_ticket(&mut self, value: String, cx: &mut Context<Self>) {
        if !ticket_replacement_fits_limit(0, 0, value.len()) {
            self.error = Some(self.ticket_length_error());
        } else if self.ticket_input != value {
            self.ticket_input = value;
            self.ticket_selection = self.ticket_input.len()..self.ticket_input.len();
            self.error = None;
            self.reset_receive_after_edit();
        }
        cx.notify();
    }

    /// A changed receive input starts a fresh display, while core recovery remains untouched.
    pub(crate) fn reset_receive_after_edit(&mut self) {
        if reset_receive_edit_state(
            &mut self.receive_phase,
            &mut self.receive_progress,
            &mut self.receive_files,
        ) {
            self.generation += 1;
            self.receiver_event_state = EventSessionState::default();
            self.clear_completion();
            self.status = self.text("ready");
        }
    }

    pub(crate) fn clear_receive_progress(&mut self) {
        clear_receive_progress(&mut self.receive_progress, &mut self.receive_files);
    }

    pub(crate) fn start_nsh_command_pump(
        &self,
        receiver: async_channel::Receiver<NshAction>,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                while let Ok(action) = receiver.recv().await {
                    if entity
                        .update(&mut cx, |app, cx| app.handle_nsh_action(action, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        })
        .detach();
    }
}

fn receive_start_allowed(phase: TransferPhase, busy: bool, ticket: &str) -> bool {
    !busy
        && phase == TransferPhase::Idle
        && !ticket.trim().is_empty()
        && ticket.len() <= MAX_TICKET_LEN
}

fn reset_receive_edit_state(
    phase: &mut TransferPhase,
    progress: &mut Progress,
    files: &mut Vec<String>,
) -> bool {
    if !matches!(*phase, TransferPhase::Completed | TransferPhase::Failed) {
        return false;
    }
    *phase = TransferPhase::Idle;
    clear_receive_progress(progress, files);
    true
}

fn clear_receive_progress(progress: &mut Progress, files: &mut Vec<String>) {
    *progress = Progress::default();
    files.clear();
}

fn nsh_progress_snapshot(progress: &Progress, locale: Locale) -> NshTransferSnapshot {
    let unit = locale
        .lookup("transfer.files")
        .or_else(|| Locale::English.lookup("transfer.files"))
        .unwrap_or("files");
    let files = progress.files_label(unit);
    let mut detail = progress.transfer_stats_label();
    if !files.is_empty() {
        detail.push_str(" · ");
        detail.push_str(&files);
    }
    NshTransferSnapshot {
        size: format_bytes(progress.total),
        percentage: progress.percentage().round() as u8,
        detail,
        ..Default::default()
    }
}

fn transfer_resources_busy(
    send: TransferPhase,
    receive: TransferPhase,
    receive_pending: bool,
    send_cleanup_pending: bool,
) -> bool {
    send.is_active() || receive.is_active() || receive_pending || send_cleanup_pending
}

fn command_requires_idle(action: &str) -> bool {
    matches!(
        action,
        "choose_send"
            | "choose_folder"
            | "choose_save"
            | "set_ticket"
            | "paste_ticket"
            | "import_ticket"
            | "start_send"
            | "retry_send"
            | "start_receive"
            | "retry_receive"
            | "new_transfer"
            | "toggle_recovery"
            | "toggle_relay"
            | "cycle_retry"
            | "cycle_chunk"
            | "cycle_max_receivers"
            | "cycle_session_lifetime"
            | "toggle_manifest"
            | "cycle_cache_ttl"
            | "prune_cache"
            | "set_upload_rate"
            | "clear_upload_rate"
            | "install_update"
            | "set_relay"
            | "set_auto_copy"
            | "save_preferences"
            | "set_retry"
            | "set_chunk"
            | "set_max_receivers"
            | "set_session_lifetime"
            | "set_manifest"
            | "set_recovery"
            | "set_cache_ttl"
    )
}

fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "system",
        Theme::Dark => "dark",
        Theme::Light => "light",
    }
}

fn parse_theme(value: &str) -> Option<Theme> {
    match value {
        "system" => Some(Theme::System),
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    }
}

fn history_outcome_label(outcome: &str, locale: Locale) -> String {
    let key = match outcome {
        "completed" => "state.completed",
        "cancelled" | "stopped" => "transfer.stopped",
        "failed" => "state.failed",
        "expired" => "sender.sessionExpired",
        _ => return outcome.to_owned(),
    };
    locale
        .lookup(key)
        .or_else(|| Locale::English.lookup(key))
        .unwrap_or(key)
        .to_owned()
}

fn format_history_timestamp(value: &str) -> String {
    value
        .parse::<i64>()
        .ok()
        .and_then(|timestamp| chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0))
        .map(|timestamp| timestamp.format("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| value.to_owned())
}

fn history_detail(entry: &HistoryEntry, locale: Locale) -> String {
    let outcome = history_outcome_label(&entry.outcome, locale);
    let summary = format!(
        "{outcome} · {:.1} s · {}",
        entry.duration_ms as f64 / 1000.0,
        format_bytes_per_second(entry.speed as f64)
    );
    match entry.error_code.as_deref() {
        Some(code) => format!("{summary} · {code}"),
        None => summary,
    }
}

#[cfg(test)]
#[path = "app_nsh_tests.rs"]
mod tests;

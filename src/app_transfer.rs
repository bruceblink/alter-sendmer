//! AlterSendmer 的发送、接收和传输生命周期。

use super::*;

#[path = "app_send_lifecycle.rs"]
mod sender;

impl AlterSendmeApp {
    pub(crate) fn retry_receive(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing || !self.receive_can_retry() {
            return;
        }
        self.recovery.mark_retry();
        if let Err(error) = persist_recovery(&self.recovery) {
            tracing::warn!(error = %error, "failed to persist receive retry state");
        } else {
            self.recovery.mark_persisted();
        }
        self.receive_phase = TransferPhase::Idle;
        self.clear_completion();
        self.error = None;
        self.start_receiving(cx);
    }

    /// Replaces the receive ticket from the clipboard, keeping the current value when the
    /// trimmed clipboard content exceeds the byte limit so an invalid ticket is never staged.
    pub(crate) fn paste_ticket(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing {
            return;
        }
        if let Some(item) = cx.read_from_clipboard()
            && let Some(text) = item.text()
        {
            self.set_nsh_ticket(text.trim().to_owned(), cx);
        }
    }

    /// Routes a keyboard paste to the focused text field instead of always replacing the ticket.
    pub(crate) fn paste_focused_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.upload_rate_focus.is_focused(window) {
            self.paste_ticket(cx);
            return;
        }
        if let Some(item) = cx.read_from_clipboard()
            && let Some(text) = item.text()
        {
            self.replace_upload_rate(None, text.trim());
            cx.notify();
        }
    }

    pub(crate) fn start_receiving(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy()
            || self.update_installing
            || self.receive_phase != TransferPhase::Idle
        {
            return;
        }
        // Clear the previous attempt before validation, including failures before any core event.
        self.clear_receive_progress();
        self.generation += 1;
        let generation = self.generation;
        self.reset_event_state(Role::Receiver);
        let ticket = self.ticket_input.trim().to_owned();
        if ticket.is_empty() {
            self.error = Some(self.text("receiver.ticketPlaceholder"));
            cx.notify();
            return;
        }
        if !ticket_replacement_fits_limit(0, 0, ticket.len()) {
            self.error = Some(self.ticket_length_error());
            cx.notify();
            return;
        }
        if !ticket_is_valid(&ticket) {
            self.error = Some(self.text("receiver.invalidTicket"));
            self.receive_phase = TransferPhase::Failed;
            cx.notify();
            return;
        }
        if self.receive_phase != TransferPhase::Idle || self.receive_done.is_some() {
            return;
        }
        let receive_cache = match transfer::receive_cache_options(
            self.preferences.receive_cache_enabled,
            receive_cache_path(),
            self.preferences.receive_cache_ttl_days,
        ) {
            Ok(options) => options,
            Err(error) => {
                self.error = Some(error.to_string());
                self.receive_phase = TransferPhase::Failed;
                cx.notify();
                return;
            }
        };
        self.clear_completion();
        self.send_phase = TransferPhase::Idle;
        self.send_progress = Progress::default();
        self.receive_phase = TransferPhase::Connecting;
        self.receiver_help_open = false;
        self.transfer_started_at = Some(Instant::now());
        self.status = self.status_text("connecting", "Connecting to sender...");
        self.error = None;
        let output_dir = self.save_path.clone();
        let relay_mode = if self.preferences.relay == "disabled" {
            sendmer::RelayModeOption::Disabled
        } else {
            sendmer::RelayModeOption::Default
        };
        // The published 0.13.0 crate exposes ReceiveOptions at its root,
        // but not the name of its retry policy type. Configure it through the
        // public field rather than importing an implementation module.
        let mut options = sendmer::ReceiveOptions {
            output_dir: Some(output_dir),
            relay_mode,
            receive_cache,
            ..Default::default()
        };
        options.retry_policy.download_retry_limit = self.preferences.retry_limit;
        options.retry_policy.size_fetch_retry_limit = self.preferences.retry_limit;
        options.retry_policy.size_fetch_chunk_size =
            self.preferences.download_limit_mb as u64 * 1024 * 1024;
        self.launch_receive_task(ticket, options, generation, cx);
        self.publish_nsh_state();
        cx.notify();
    }

    fn launch_receive_task(
        &mut self,
        ticket: String,
        options: sendmer::ReceiveOptions,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        let (cancel_sender, cancel_receiver) = tokio::sync::watch::channel(false);
        let (done_sender, done_receiver) = tokio::sync::oneshot::channel();
        let events = self.event_sender.clone();
        let task = tokio::spawn(async move {
            let result =
                transfer::start_receive(ticket, events, generation, options, cancel_receiver).await;
            let _ = done_sender.send(());
            result
        });
        self.receive_cancel = Some(cancel_sender);
        self.receive_done = Some(done_receiver);
        self.receive_task_generation = Some(generation);
        let app = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = match task.await {
                    Ok(Ok(result)) => Ok(result),
                    Ok(Err(error)) => Err(error.to_string()),
                    Err(error) => Err(error.to_string()),
                };
                let _ = app.update(&mut cx, |app, cx| {
                    let owns_task = app.receive_task_generation == Some(generation);
                    let current_generation = app.generation == generation;
                    if owns_task {
                        app.receive_cancel = None;
                        app.receive_done = None;
                        app.receive_task_generation = None;
                    }
                    if current_generation {
                        app.apply_receive_finished(result, cx);
                    } else if owns_task && app.receive_phase == TransferPhase::Stopping {
                        if result.is_ok() {
                            // A successful atomic export wins a late cancellation request.
                            app.apply_receive_finished(result, cx);
                        } else {
                            app.finish_cancelled_receive(cx);
                        }
                    }
                });
            }
        })
        .detach();
    }

    /// Starts a new receive attempt, resetting a failed attempt while preserving edited inputs.
    pub(crate) fn begin_or_retry_receiving(&mut self, cx: &mut Context<Self>) {
        if self.receive_can_retry() {
            self.retry_receive(cx);
        } else {
            self.start_receiving(cx);
        }
    }

    pub(crate) fn apply_receive_finished(
        &mut self,
        result: Result<sendmer::ReceiveResult, String>,
        cx: &mut Context<Self>,
    ) {
        if result.is_err()
            && self.completed_stopped
            && self.receive_phase == TransferPhase::Completed
        {
            // A terminal cancellation event already recorded this outcome.
            self.publish_nsh_state();
            cx.notify();
            return;
        }
        let completed_duration = self.capture_transfer_duration(Role::Receiver);
        match result {
            Ok(result) => {
                self.completed_stopped = false;
                self.receive_phase = TransferPhase::Completed;
                self.completed_name = result
                    .file_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string());
                self.completed_path = Some(result.file_path.clone());
                self.completed_size = path_size(&result.file_path);
                self.completed_duration = completed_duration;
                self.recovery.total_bytes = self.recovery.total_bytes.max(self.completed_size);
                self.recovery.complete();
                let path = Some(result.file_path.clone());
                // 完成历史显示已导出的文件大小。传输进度还可能计入协议数据。
                self.record_history(
                    "receiver",
                    path.as_ref(),
                    "completed",
                    Some(self.completed_size),
                );
                self.transfer_started_at = None;
                self.status = self.status_text("download_completed", "Download completed");
            }
            Err(error) => {
                self.receive_phase = TransferPhase::Failed;
                self.recovery.fail(
                    self.receiver_event_state
                        .error_code
                        .clone()
                        .unwrap_or_else(|| "receive_failed".to_owned()),
                );
                let path = self.receive_files.first().map(PathBuf::from);
                self.record_history(
                    "receiver",
                    path.as_ref(),
                    "failed",
                    Some(self.receive_progress.processed),
                );
                self.transfer_started_at = None;
                if self.error.is_none() {
                    self.error = Some(error);
                }
                self.status = self.status_text("receive_failed", "Receive failed");
            }
        }
        if let Err(error) = persist_recovery(&self.recovery) {
            tracing::warn!(error = %error, "failed to persist receive result summary");
        }
        self.publish_nsh_state();
        cx.notify();
    }

    pub(crate) fn stop_receiving(&mut self, cx: &mut Context<Self>) {
        if !self.receive_phase.is_active()
            || self.receive_phase == TransferPhase::Stopping
            || self.receive_done.is_none()
        {
            return;
        }
        self.completed_duration = self.capture_transfer_duration(Role::Receiver);
        self.completed_name = Some(
            self.receive_files
                .first()
                .cloned()
                .unwrap_or_else(|| self.text("receiver.title")),
        );
        self.completed_path = None;
        self.completed_size = self.receive_progress.processed;
        self.completed_stopped = true;
        self.transfer_started_at = None;
        self.generation += 1;
        if let Some(cancel) = self.receive_cancel.take() {
            let _ = cancel.send(true);
        }
        self.receive_phase = TransferPhase::Stopping;
        self.status = self.text("state.stopping");
        self.publish_nsh_state();
        cx.notify();
    }

    /// Cancellation completes only after the receive task has released its resources.
    fn finish_cancelled_receive(&mut self, cx: &mut Context<Self>) {
        self.receive_phase = TransferPhase::Completed;
        self.completed_stopped = true;
        self.recovery.cancel();
        let path = self.receive_files.first().map(PathBuf::from);
        self.record_history(
            "receiver",
            path.as_ref(),
            "cancelled",
            Some(self.completed_size),
        );
        self.transfer_started_at = None;
        self.status = self.text("transfer.stopped");
        if let Err(error) = persist_recovery(&self.recovery) {
            tracing::warn!(error = %error, "failed to persist cancelled recovery summary");
        }
        self.publish_nsh_state();
        cx.notify();
    }

    /// Takes ownership of active transfer resources for the app-quit hook.
    ///
    /// The receive task receives a graceful cancellation request, while both transfer cleanup
    /// handles are returned so the caller can await their ordered resource release on exit.
    pub(crate) fn take_shutdown_resources(
        &mut self,
    ) -> (
        Option<SendHandle>,
        Option<tokio::sync::oneshot::Receiver<()>>,
        Option<tokio::sync::oneshot::Receiver<()>>,
    ) {
        if let Some(abort) = self.send_abort.take() {
            abort.abort();
        }
        if let Some(cancel) = self.receive_cancel.take() {
            let _ = cancel.send(true);
        }
        (
            self.send_result.take(),
            self.receive_done.take(),
            self.send_cleanup_done.take(),
        )
    }

    pub(crate) fn new_transfer(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing {
            return;
        }
        if let Some(handle) = self.send_result.take() {
            self.send_phase = TransferPhase::Stopping;
            self.release_send_handle(handle, |app, cx| app.reset_transfer_state(cx), cx);
        } else {
            self.reset_transfer_state(cx);
        }
    }

    fn reset_transfer_state(&mut self, cx: &mut Context<Self>) {
        self.send_abort = None;
        self.generation += 1;
        self.send_phase = TransferPhase::Idle;
        self.receive_phase = TransferPhase::Idle;
        self.send_progress = Progress::default();
        self.clear_receive_progress();
        self.manifest_summary = None;
        self.recovery = RecoverySnapshot::default();
        self.selected_path = None;
        self.ticket = None;
        self.ticket_input.clear();
        self.ticket_selection = 0..0;
        self.completed_name = None;
        self.completed_path = None;
        self.completed_size = 0;
        self.completed_duration = Duration::ZERO;
        self.completed_stopped = false;
        self.receiver_help_open = false;
        self.transfer_started_at = None;
        self.history_open = false;
        self.preferences_open = false;
        self.locale_menu_open = false;
        self.diagnostics = None;
        self.error = None;
        if let Err(error) = clear_recovery() {
            tracing::warn!(error = %error, "failed to clear recovery snapshot for new transfer");
        }
        self.sender_event_state = EventSessionState::default();
        self.receiver_event_state = EventSessionState::default();
        self.sender_status = SenderTransferStatus::Idle;
        self.status = self.status_text("ready", "Ready");
        cx.notify();
    }

    pub(crate) fn done_transfer(&mut self, cx: &mut Context<Self>) {
        if self.send_phase == TransferPhase::Completed
            || self.receive_phase == TransferPhase::Completed
        {
            self.new_transfer(cx);
        }
    }

    pub(crate) fn on_drop(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing {
            return;
        }
        if let Some(path) = paths.paths().first() {
            self.select_path(path.clone(), cx);
        }
    }
}

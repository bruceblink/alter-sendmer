//! Sender ownership, shutdown and retry lifecycle shared by all UI entry points.

use super::*;

impl AlterSendmeApp {
    pub(crate) fn start_sharing(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy()
            || self.update_installing
            || self.send_phase != TransferPhase::Idle
        {
            return;
        }
        let Some(path) = self.selected_path.clone() else {
            self.error = Some(self.text("sender.dropFilesHere"));
            cx.notify();
            return;
        };
        self.clear_completion();
        self.receive_phase = TransferPhase::Idle;
        self.clear_receive_progress();
        self.manifest_summary = Some(ManifestSummary::from_path(
            &path,
            self.preferences.manifest_mode,
        ));
        self.generation += 1;
        let generation = self.generation;
        self.reset_event_state(Role::Sender);
        self.send_phase = TransferPhase::Preparing;
        self.transfer_started_at = Some(Instant::now());
        self.status = self.text("sender.preparingForTransport");
        self.error = None;
        let relay_mode = if self.preferences.relay == "disabled" {
            sendmer::RelayModeOption::Disabled
        } else {
            sendmer::RelayModeOption::Default
        };
        let events = self.event_sender.clone();
        let (done_sender, done_receiver) = tokio::sync::oneshot::channel();
        let options = transfer::SendTransferOptions {
            relay_mode,
            max_upload_rate_mib_per_sec: self.preferences.max_upload_rate_mib_per_sec,
            max_receivers: self.preferences.max_receivers,
            session_lifetime_seconds: self.preferences.session_lifetime_seconds,
            manifest_mode: self.preferences.manifest_mode,
        };
        let task = tokio::spawn(async move {
            // Dropping this sender also wakes shutdown when preparation is aborted.
            let _done = done_sender;
            transfer::start_send(path, events, generation, options).await
        });
        self.send_cleanup_done = Some(done_receiver);
        self.send_abort = Some(task.abort_handle());
        let app = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = task
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|result| result.map_err(|error| error.to_string()));
                let _ = app.update(&mut cx, |app, cx| {
                    if app.generation == generation {
                        app.apply_send_ready(result, cx);
                    } else if let Ok(handle) = result {
                        // Defensive cleanup of a stale readiness result; never leak its router.
                        tokio::spawn(async move {
                            let _ = handle.close().await;
                        });
                    }
                });
            }
        })
        .detach();
        self.publish_nsh_state();
        cx.notify();
    }

    pub(crate) fn apply_send_ready(
        &mut self,
        result: Result<SendHandle, String>,
        cx: &mut Context<Self>,
    ) {
        self.send_abort = None;
        self.send_cleanup_done = None;
        if self.send_phase == TransferPhase::Stopping {
            if let Ok(handle) = result {
                self.release_send_handle(handle, |app, cx| app.finish_stopped_send(cx), cx);
            } else {
                self.finish_stopped_send(cx);
            }
            return;
        }
        match result {
            Ok(result) => {
                let status_rx = result.subscribe_transfer_status();
                self.sender_status = SenderTransferStatus::Idle;
                let ticket = result.ticket().to_string();
                if self.preferences.auto_copy_ticket {
                    // Only this readiness result owns the clipboard side effect. Event replay
                    // and later progress snapshots never copy a bearer ticket again.
                    cx.write_to_clipboard(ticket.clone().into());
                }
                self.ticket = Some(ticket);
                self.send_progress.total = result.size();
                self.send_result = Some(result);
                self.send_phase = TransferPhase::Sharing;
                self.status = self.text("sender.listeningForConnection");
                self.watch_sender_status(status_rx, cx);
            }
            Err(error) => {
                let already_recorded = self.send_phase == TransferPhase::Failed;
                self.sender_status = SenderTransferStatus::Aborted;
                self.send_phase = TransferPhase::Failed;
                self.error.get_or_insert(error);
                self.status = self.text("errors.sharingFailed");
                if !already_recorded {
                    let path = self.selected_path.clone();
                    self.record_history(
                        "sender",
                        path.as_ref(),
                        "failed",
                        Some(self.send_progress.processed),
                    );
                }
                self.recovery.fail("send_failed".to_owned());
                self.transfer_started_at = None;
            }
        }
        self.publish_nsh_state();
        cx.notify();
    }

    fn watch_sender_status(
        &self,
        mut receiver: tokio::sync::watch::Receiver<SenderTransferStatus>,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let app = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let status = *receiver.borrow_and_update();
                    let active = app
                        .update(&mut cx, |app, cx| {
                            if app.generation != generation || app.send_result.is_none() {
                                return false;
                            }
                            if status == SenderTransferStatus::Completed {
                                app.mark_share_transfer_completed(cx);
                            } else {
                                app.sender_status = status;
                            }
                            true
                        })
                        .unwrap_or(false);
                    if !active
                        || status == SenderTransferStatus::Expired
                        || receiver.changed().await.is_err()
                    {
                        break;
                    }
                }
            }
        })
        .detach();
    }

    /// An individual download completes while the share capability remains available.
    pub(crate) fn mark_share_transfer_completed(&mut self, cx: &mut Context<Self>) {
        if self.sender_status == SenderTransferStatus::Completed {
            return;
        }
        self.sender_status = SenderTransferStatus::Completed;
        self.send_phase = TransferPhase::Sharing;
        self.send_progress.completed_files = self.send_progress.total_files;
        let path = self.selected_path.clone();
        let size = self
            .send_result
            .as_ref()
            .map_or(self.send_progress.total, SendHandle::size);
        self.completed_name = path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string());
        self.completed_path = path.clone();
        self.completed_size = size;
        self.completed_duration = self.capture_transfer_duration(Role::Sender);
        self.completed_stopped = false;
        self.record_history("sender", path.as_ref(), "completed", Some(size));
        self.transfer_started_at = None;
        self.status = self.text("sender.shareStillActive");
        self.publish_nsh_state();
        cx.notify();
    }

    pub(crate) fn stop_sharing(&mut self, cx: &mut Context<Self>) {
        if !self.send_phase.is_active()
            || self.send_phase == TransferPhase::Stopping
            || (self.send_cleanup_done.is_some() && self.send_abort.is_none())
        {
            return;
        }
        self.completed_stopped = matches!(
            self.send_phase,
            TransferPhase::Preparing
                | TransferPhase::Metadata
                | TransferPhase::Transporting
                | TransferPhase::Exporting
                | TransferPhase::Finalizing
        );
        if self.completed_stopped {
            self.completed_size = self.send_progress.processed;
            self.completed_name = self
                .selected_path
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string());
            self.completed_path = None;
            self.completed_duration = self.capture_transfer_duration(Role::Sender);
        }
        self.ticket = None;
        self.transfer_started_at = None;
        self.send_phase = TransferPhase::Stopping;
        self.status = self.text("sender.stoppingTransmission");
        if let Some(abort) = self.send_abort.as_ref() {
            // Keep ownership and the busy phase until the aborted preparation task is reaped.
            abort.abort();
        } else if let Some(handle) = self.send_result.take() {
            self.generation += 1;
            self.release_send_handle(handle, |app, cx| app.finish_stopped_send(cx), cx);
        } else {
            self.finish_stopped_send(cx);
        }
        self.publish_nsh_state();
        cx.notify();
    }

    fn finish_stopped_send(&mut self, cx: &mut Context<Self>) {
        // The aborted preparation may have queued events before its task was reaped.
        self.generation += 1;
        self.send_abort = None;
        self.ticket = None;
        if self.completed_stopped {
            self.sender_status = SenderTransferStatus::Aborted;
            self.send_phase = TransferPhase::Completed;
            let path = self.selected_path.clone();
            self.record_history(
                "sender",
                path.as_ref(),
                "stopped",
                Some(self.completed_size),
            );
            self.status = self.text("transfer.stopped");
        } else {
            self.sender_status = SenderTransferStatus::Idle;
            self.send_phase = TransferPhase::Idle;
            self.status = self.text("ready");
        }
        self.transfer_started_at = None;
        self.publish_nsh_state();
        cx.notify();
    }

    /// Tracks cleanup separately from terminal UI state, including application quit.
    pub(crate) fn release_send_handle<F>(
        &mut self,
        handle: SendHandle,
        completed: F,
        cx: &mut Context<Self>,
    ) where
        F: FnOnce(&mut Self, &mut Context<Self>) + Send + 'static,
    {
        let (done_sender, done_receiver) = tokio::sync::oneshot::channel();
        self.send_cleanup_done = Some(done_receiver);
        let generation = self.generation;
        let task = tokio::spawn(async move {
            let result = handle.close().await.map_err(|error| error.to_string());
            let _ = done_sender.send(());
            result
        });
        let app = cx.entity().downgrade();
        cx.spawn(move |_, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = task
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|value| value);
                let _ = app.update(&mut cx, |app, cx| {
                    if app.generation != generation {
                        return;
                    }
                    app.send_cleanup_done = None;
                    match result {
                        Ok(()) => completed(app, cx),
                        Err(error) => {
                            app.error = Some(error);
                            app.send_phase = TransferPhase::Failed;
                            app.transfer_started_at = None;
                            app.status = app.text("errors.stopSharingFailed");
                        }
                    }
                    app.publish_nsh_state();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn copy_ticket(&mut self, cx: &mut Context<Self>) {
        if let Some(ticket) = self.ticket.clone() {
            cx.write_to_clipboard(ticket.into());
            self.status = self.text("sender.ticketCopied");
            cx.notify();
        }
    }

    pub(crate) fn retry_send(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy()
            || self.update_installing
            || self.send_phase != TransferPhase::Failed
            || self.sender_event_state.retryable == Some(false)
        {
            return;
        }
        if let Some(handle) = self.send_result.take() {
            self.release_send_handle(handle, |app, cx| app.restart_sender(cx), cx);
        } else {
            self.restart_sender(cx);
        }
    }

    fn restart_sender(&mut self, cx: &mut Context<Self>) {
        self.send_phase = TransferPhase::Idle;
        self.sender_status = SenderTransferStatus::Idle;
        self.error = None;
        self.ticket = None;
        self.send_progress = Progress::default();
        self.recovery = RecoverySnapshot::default();
        if let Err(error) = clear_recovery() {
            tracing::warn!(error = %error, "failed to clear recovery snapshot before send retry");
        }
        self.start_sharing(cx);
    }

    pub(crate) fn clear_completion(&mut self) {
        self.completed_name = None;
        self.completed_path = None;
        self.completed_size = 0;
        self.completed_duration = Duration::ZERO;
        self.completed_stopped = false;
    }
}

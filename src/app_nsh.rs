//! AlterSendmer 宿主与 NSH 页面之间的状态同步和动作分发。

use super::*;
use crate::nsh_bridge::{NshAction, NshHistorySnapshot, NshSnapshot, NshTransferSnapshot};

impl AlterSendmeApp {
    /// Publishes the small state surface required by the NSH workspace.
    pub(crate) fn publish_nsh_state(&self) {
        let snapshot = NshSnapshot {
            selected_name: self
                .selected_path
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .or_else(|| self.receive_files.first().cloned())
                .unwrap_or_default(),
            ticket: self.ticket.clone().unwrap_or_default(),
            status: self.status.clone(),
            error: self.error.clone().unwrap_or_default(),
            send_phase: format!("{:?}", self.send_phase),
            receive_phase: format!("{:?}", self.receive_phase),
            processed: self
                .send_progress
                .processed
                .max(self.receive_progress.processed),
            total: self.send_progress.total.max(self.receive_progress.total),
            cache_enabled: self.preferences.receive_cache_enabled,
            relay_enabled: self.preferences.relay != "disabled",
            recent_history: self
                .history
                .iter()
                .rev()
                .take(5)
                .filter(|entry| !entry.path.is_empty())
                .map(|entry| format!("{} · {} · {} bytes", entry.path, entry.outcome, entry.size))
                .collect(),
            diagnostics: self.diagnostics.clone().unwrap_or_default(),
            latest_history_detail: self
                .history
                .last()
                .map(|entry| format!("{} · {} · {} bytes", entry.path, entry.outcome, entry.size))
                .unwrap_or_default(),
            active_transfers: self.nsh_active_transfers(),
            history_entries: self.nsh_history_entries(),
        };
        let Ok(value) = serde_json::to_value(snapshot) else {
            return;
        };
        (self.nsh_events)("nsh.state", value);
    }

    fn nsh_active_transfers(&self) -> Vec<NshTransferSnapshot> {
        [
            self.nsh_transfer_snapshot(Role::Sender),
            self.nsh_transfer_snapshot(Role::Receiver),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn nsh_transfer_snapshot(&self, role: Role) -> Option<NshTransferSnapshot> {
        let (phase, progress, name, direction, action) = match role {
            Role::Sender => (
                self.send_phase,
                &self.send_progress,
                self.selected_path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|value| value.to_string_lossy().to_string()),
                "发送",
                "stop_send",
            ),
            Role::Receiver => (
                self.receive_phase,
                &self.receive_progress,
                self.receive_files.first().cloned(),
                "接收",
                "stop_receive",
            ),
        };
        phase.is_active().then(|| NshTransferSnapshot {
            name: name.unwrap_or_else(|| "正在准备传输".to_owned()),
            direction: direction.to_owned(),
            size: format_bytes(progress.total),
            percentage: progress.percentage().round() as u8,
            detail: progress.transfer_stats_label(),
            status: self.status.clone(),
            action: action.to_owned(),
        })
    }

    fn nsh_history_entries(&self) -> Vec<NshHistorySnapshot> {
        self.history
            .iter()
            .rev()
            .take(5)
            .filter(|entry| !entry.path.is_empty())
            .map(|entry| NshHistorySnapshot {
                name: entry.path.clone(),
                size: format_bytes(entry.size),
                direction: if entry.role == "sender" {
                    "发送".to_owned()
                } else {
                    "接收".to_owned()
                },
                outcome: history_outcome_label(&entry.outcome).to_owned(),
                timestamp: entry.date.clone(),
                detail: history_detail(entry),
            })
            .collect()
    }

    /// Dispatches one NSH action through the existing transfer adapter.
    pub(crate) fn handle_nsh_action(&mut self, action: NshAction, cx: &mut Context<Self>) {
        match action.action.as_str() {
            "choose_send" => self.choose_send_path(cx),
            "start_send" => self.start_sharing(cx),
            "set_ticket" => {
                self.ticket_input = action.value.unwrap_or_default();
                self.error = None;
                cx.notify();
            }
            "start_receive" => self.begin_or_retry_receiving(cx),
            "choose_save" => self.choose_save_path(cx),
            "copy_ticket" => self.copy_ticket(cx),
            "toggle_recovery" => self.toggle_receive_cache(cx),
            "toggle_relay" => self.cycle_relay(cx),
            "clear_history" => self.clear_history(cx),
            "diagnostics" => self.run_diagnostics(cx),
            "stop" => {
                if self.send_phase.is_active() {
                    self.stop_sharing(cx);
                } else if self.receive_phase.is_active() {
                    self.stop_receiving(cx);
                }
            }
            "stop_send" => self.stop_sharing(cx),
            "stop_receive" => self.stop_receiving(cx),
            "new_transfer" => self.new_transfer(cx),
            _ => tracing::debug!(action = %action.action, "ignored unknown NSH action"),
        }
        self.publish_nsh_state();
    }

    /// Starts the command receiver that converts host posts into GPUI actions.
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

fn history_outcome_label(outcome: &str) -> &'static str {
    match outcome {
        "completed" => "完成",
        "cancelled" => "已取消",
        "failed" => "失败",
        _ => "已结束",
    }
}

fn history_detail(entry: &HistoryEntry) -> String {
    if let Some(code) = entry.error_code.as_deref() {
        format!("{} · {code}", history_outcome_label(&entry.outcome))
    } else {
        format!("{} · 已完成校验", history_outcome_label(&entry.outcome))
    }
}

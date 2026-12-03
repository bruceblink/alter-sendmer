//! NSH 与桌面传输宿主之间的动作和状态数据约定。

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// NSH 页面可以请求的宿主动作。宿主校验动作、值和当前生命周期。
#[derive(Debug, Deserialize)]
pub(crate) struct NshAction {
    pub action: String,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub request_id: Option<u64>,
}

/// 一份权威 UI 快照。票据和本地保存位置只在内存中用于当前窗口。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct NshSnapshot {
    pub last_request_id: u64,
    pub selected_name: String,
    /// Sender capability; never use this as the receiver's input value.
    pub ticket: String,
    pub receive_ticket: String,
    pub save_path: String,
    pub locale: String,
    pub theme: String,
    pub status: String,
    pub error: String,
    pub send_phase: String,
    pub receive_phase: String,
    pub processed: u64,
    pub total: u64,
    pub busy: bool,
    pub can_start_send: bool,
    pub can_start_receive: bool,
    pub can_retry_send: bool,
    pub can_retry_receive: bool,
    pub can_reset: bool,
    pub can_reveal: bool,
    pub cache_enabled: bool,
    pub relay_enabled: bool,
    pub cache_maintenance_running: bool,
    pub upload_rate_input: String,
    pub settings: Vec<NshSettingSnapshot>,
    pub completed_name: String,
    pub completed_size: String,
    pub completed_detail: String,
    pub completed_stopped: bool,
    pub update_status: String,
    pub update_busy: bool,
    pub update_available: bool,
    pub recent_history: Vec<String>,
    pub diagnostics: String,
    pub latest_history_detail: String,
    pub active_transfers: Vec<NshTransferSnapshot>,
    pub history_entries: Vec<NshHistorySnapshot>,
}

/// 活动传输的稳定显示字段，不携带票据或本地绝对路径。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct NshTransferSnapshot {
    pub name: String,
    pub direction: String,
    pub size: String,
    pub percentage: u8,
    pub detail: String,
    pub status: String,
    pub phase: String,
    pub action: String,
    pub can_stop: bool,
}

/// 历史记录的可视化字段，供工作区摘要和活动表格共同使用。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct NshHistorySnapshot {
    pub name: String,
    pub size: String,
    pub direction: String,
    pub outcome: String,
    /// Stable persisted result, separate from its localized display label.
    pub outcome_code: String,
    pub timestamp: String,
    pub detail: String,
}

/// 现有偏好动作与当前值。页面不能自己乐观翻转宿主的偏好。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct NshSettingSnapshot {
    pub label: String,
    pub value: String,
    pub action: String,
    pub enabled: bool,
    pub bool_value: Option<bool>,
    pub options: Vec<NshSettingOption>,
    pub selected: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct NshSettingOption {
    pub value: String,
    pub label: String,
}

/// 封装 AppView host.send，避免传输状态模块依赖 NSH 具体对象。
pub(crate) type NshEventSink = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_payload_preserves_host_command_and_value() {
        let action: NshAction = serde_json::from_value(serde_json::json!({
            "action": "set_ticket", "value": "receive-capability"
        }))
        .expect("host action parses");
        assert_eq!(action.action, "set_ticket");
        assert_eq!(action.value.as_deref(), Some("receive-capability"));
    }

    #[test]
    fn snapshot_keeps_sender_capability_separate_from_receiver_input() {
        let snapshot = NshSnapshot {
            ticket: "send-capability".into(),
            receive_ticket: "different-receive-capability".into(),
            locale: "zh-CN".into(),
            busy: true,
            ..Default::default()
        };
        let encoded = serde_json::to_value(&snapshot).expect("snapshot serializes");
        let decoded: NshSnapshot = serde_json::from_value(encoded).expect("snapshot parses");
        assert_eq!(decoded, snapshot);
        assert_ne!(decoded.ticket, decoded.receive_ticket);
    }

    #[test]
    fn older_snapshot_does_not_enable_uninitialized_controls() {
        let value: NshSnapshot = serde_json::from_value(serde_json::json!({"ticket":"sender"}))
            .expect("old snapshots remain readable");
        assert!(value.receive_ticket.is_empty());
        assert!(!value.can_start_receive);
        assert!(!value.can_start_send);
    }
}

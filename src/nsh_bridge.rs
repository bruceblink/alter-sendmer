//! NSH 与桌面传输宿主之间的动作和状态数据约定。

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// NSH 页面可以请求的宿主动作。
#[derive(Debug, Deserialize)]
pub(crate) struct NshAction {
    pub action: String,
    #[serde(default)]
    pub value: Option<String>,
}

/// 宿主向 NSH 发送状态时使用的最小快照。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct NshSnapshot {
    pub selected_name: String,
    pub ticket: String,
    pub status: String,
    pub error: String,
    pub send_phase: String,
    pub receive_phase: String,
    pub processed: u64,
    pub total: u64,
    pub cache_enabled: bool,
    pub relay_enabled: bool,
    pub recent_history: Vec<String>,
    pub diagnostics: String,
    pub latest_history_detail: String,
    pub active_transfers: Vec<NshTransferSnapshot>,
    pub history_entries: Vec<NshHistorySnapshot>,
}

/// 活动传输在页面上的稳定显示字段，不携带票据或本地绝对路径。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct NshTransferSnapshot {
    pub name: String,
    pub direction: String,
    pub size: String,
    pub percentage: u8,
    pub detail: String,
    pub status: String,
    pub action: String,
}

/// 历史记录的可视化字段，供工作区摘要和活动表格共同使用。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct NshHistorySnapshot {
    pub name: String,
    pub size: String,
    pub direction: String,
    pub outcome: String,
    pub timestamp: String,
    pub detail: String,
}

/// 封装 AppView host.send，避免传输状态模块依赖 NSH 具体对象。
pub(crate) type NshEventSink = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_payload_preserves_host_command_and_value() {
        let action: NshAction = serde_json::from_value(serde_json::json!({
            "action": "set_ticket",
            "value": "ticket-value"
        }))
        .expect("host action parses");
        assert_eq!(action.action, "set_ticket");
        assert_eq!(action.value.as_deref(), Some("ticket-value"));
    }

    #[test]
    fn snapshot_round_trips_the_transfer_surface() {
        let snapshot = NshSnapshot {
            selected_name: "archive.tar".to_owned(),
            ticket: "ticket-value".to_owned(),
            status: "传输中".to_owned(),
            error: String::new(),
            send_phase: "Transporting".to_owned(),
            receive_phase: "Idle".to_owned(),
            processed: 4,
            total: 8,
            cache_enabled: true,
            relay_enabled: false,
            recent_history: vec!["archive.tar".to_owned()],
            diagnostics: String::new(),
            latest_history_detail: String::new(),
            active_transfers: Vec::new(),
            history_entries: Vec::new(),
        };
        let encoded = serde_json::to_value(&snapshot).expect("snapshot serializes");
        let decoded: NshSnapshot = serde_json::from_value(encoded).expect("snapshot parses");
        assert_eq!(decoded, snapshot);
    }
}

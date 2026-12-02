//! Shared controls and the testable input acknowledgement model.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static REQUEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Command ids prevent stale progress events from rolling back newer typing.
pub(super) fn post(action: &str, value: Option<&str>) -> u64 {
    let request_id = REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    host_post(
        "nsh.action",
        serde_json::json!({
            "action": action, "value": value, "request_id": request_id,
        }),
    );
    request_id
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct InputDraft {
    pub value: String,
    latest_edit: u64,
}

impl InputDraft {
    pub fn edit(&mut self, value: &str, request_id: u64) {
        self.value = value.to_owned();
        self.latest_edit = request_id;
    }

    pub fn acknowledge(&mut self, value: &str, request_id: u64) {
        if request_id >= self.latest_edit {
            self.value = value.to_owned();
            self.latest_edit = request_id;
        }
    }
}

pub(super) fn locale_for(code: &str) -> Locale {
    Locale::all()
        .iter()
        .copied()
        .find(|locale| locale.code() == code)
        .unwrap_or_default()
}

pub(super) fn tr(snapshot: Signal<NshSnapshot>, key: &'static str) -> String {
    snapshot.with(|state| {
        locale_for(&state.locale)
            .lookup(key)
            .or_else(|| Locale::English.lookup(key))
            .unwrap_or(key)
            .to_owned()
    })
}

pub(super) fn section_title(snapshot: Signal<NshSnapshot>, key: &'static str) -> impl IntoElement {
    text(move || tr(snapshot, key))
        .text_2xl()
        .font_weight(FontWeight::SEMIBOLD)
}

pub(super) fn card() -> View {
    view()
        .w_full()
        .min_w(px(0.0))
        .gap_4()
        .p_5()
        .rounded_2xl()
        .border_1()
        .border_color(BORDER)
        .bg(CARD)
}

pub(super) fn action_button(
    snapshot: Signal<NshSnapshot>,
    key: &'static str,
    action: &'static str,
    disabled: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    button()
        .test_id(action)
        .accessibility_label(move || Some(tr(snapshot, key).into()))
        .disabled(disabled)
        .on_press(move || {
            if disabled() {
                return;
            }
            post(action, None);
        })
        .px_3()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(BORDER)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(ACCENT).bg(SELECTED))
        .child(text(move || tr(snapshot, key)).text_sm().text_color(ACCENT))
}

pub(super) fn can_stop(snapshot: &NshSnapshot, action: &str) -> bool {
    snapshot
        .active_transfers
        .iter()
        .any(|transfer| transfer.action == action && transfer.can_stop)
}

pub(super) fn show_completion(snapshot: &NshSnapshot) -> bool {
    !snapshot.completed_name.is_empty() || snapshot.completed_stopped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_progress_and_input_acknowledgements_do_not_erase_new_typing() {
        let mut draft = InputDraft::default();
        draft.edit("ticket-first", 3);
        draft.edit("ticket-second", 4);
        draft.acknowledge("ticket-first", 3);
        assert_eq!(draft.value, "ticket-second");
        draft.acknowledge("ticket-second", 4);
        assert_eq!(draft.value, "ticket-second");
    }

    #[test]
    fn rejected_input_restores_host_value_without_silently_truncating() {
        let mut draft = InputDraft::default();
        draft.edit(&"界".repeat(16_384), 5);
        draft.acknowledge("previous-valid-ticket", 5);
        assert_eq!(draft.value, "previous-valid-ticket");
        draft.acknowledge("来自剪贴板的完整票据", 6);
        assert_eq!(draft.value, "来自剪贴板的完整票据");
    }

    #[test]
    fn delayed_snapshot_cannot_undo_a_newer_clipboard_or_reset_action() {
        let mut draft = InputDraft::default();
        draft.acknowledge("clipboard-ticket", 8);
        draft.acknowledge("old-ticket", 7);
        assert_eq!(draft.value, "clipboard-ticket");
        draft.acknowledge("", 9);
        draft.acknowledge("clipboard-ticket", 8);
        assert!(draft.value.is_empty());
    }

    #[test]
    fn stop_action_requires_the_matching_live_role() {
        let mut snapshot = NshSnapshot::default();
        snapshot.active_transfers.push(NshTransferSnapshot {
            action: "stop_receive".into(),
            can_stop: true,
            ..Default::default()
        });
        assert!(!can_stop(&snapshot, "stop_send"));
        assert!(can_stop(&snapshot, "stop_receive"));
        snapshot.active_transfers[0].can_stop = false;
        assert!(!can_stop(&snapshot, "stop_receive"));
    }

    #[test]
    fn unknown_locale_has_a_defined_fallback() {
        assert_eq!(locale_for("unknown"), Locale::English);
        assert_eq!(locale_for("zh-CN"), Locale::SimplifiedChinese);
    }
}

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

pub(super) fn workspace_font(snapshot: Signal<NshSnapshot>) -> &'static str {
    if cfg!(windows) && snapshot.with(|state| state.locale == "zh-CN") {
        // The Windows reference resolves its sans-serif text to this real face.
        r#""Microsoft YaHei", Inter, "SF Pro Display", "PingFang SC", "Noto Sans CJK SC", sans-serif"#
    } else {
        UI_FONT
    }
}

#[cfg(windows)]
pub(super) fn windows_symbol_font(
    snapshot: Signal<NshSnapshot>,
    symbol: &'static str,
) -> &'static str {
    if snapshot.with(|state| state.locale == "zh-CN") {
        match symbol {
            "≋" => r#""Cambria Math", "Segoe UI Symbol", sans-serif"#,
            _ => r#""Microsoft YaHei", "Segoe UI Symbol", sans-serif"#,
        }
    } else {
        "Segoe UI Symbol"
    }
}

pub(super) fn section_title(snapshot: Signal<NshSnapshot>, key: &'static str) -> impl IntoElement {
    text(move || tr(snapshot, key))
        .text_size(px(16.32))
        .line_height(px(24.48))
        .letter_spacing(px(-0.2448))
        .font_weight(FontWeight::BOLD)
}

pub(super) fn workspace_background() -> nsh_core::element::Style {
    use nsh_core::{Color, Gradient, GradientKind, GradientSize, PropertyValue, StyleKey};

    let tint = if dark() {
        Color::rgba(30, 78, 69, 61)
    } else {
        Color::rgba(86, 191, 153, 41)
    };
    let gradient = Gradient {
        kind: GradientKind::Radial {
            circle: true,
            size: GradientSize::FarthestCorner,
            x: percentage(0.9),
            y: percentage(-0.1),
        },
        stops: vec![
            ColorStop {
                color: tint,
                position: Some(px(0.0).into()),
            },
            ColorStop {
                color: Color::TRANSPARENT,
                position: Some(px(608.0).into()),
            },
        ],
        repeating: false,
    };
    nsh_core::element::Style::default().with(
        StyleKey::BackgroundImage,
        PropertyValue::Gradients(vec![gradient].into()),
    )
}

pub(super) fn panel_shadow() -> BoxShadow {
    BoxShadow {
        offset_x: px(0.0),
        offset_y: px(24.0),
        blur: px(64.0),
        spread: px(0.0),
        color: if dark() {
            rgba(0x00000038).into()
        } else {
            rgba(0x1e50411f).into()
        },
        inset: false,
    }
}

pub(super) fn card() -> View {
    view()
        .w_full()
        .min_w(px(0.0))
        .gap_4()
        .p(px(25.6))
        .rounded(px(16.0))
        .border_1()
        .border_color(BORDER)
        .bg(CARD)
}

pub(super) fn navigate(screen: Signal<Screen>, target: Screen, scroll: ElementRef) {
    screen.set(target);
    scroll.scroll_to_offset(px(0.0), false);
}

pub(super) fn eyebrow(
    snapshot: Signal<NshSnapshot>,
    key: &'static str,
    accent: bool,
) -> impl IntoElement {
    text(move || tr(snapshot, key))
        .text_size(px(10.72))
        .line_height(px(12.864))
        .h(move || px(12.864 * font_scale()))
        .number_of_lines(1)
        .font_weight(FontWeight(750))
        .letter_spacing(px(1.5))
        .text_color(if accent { ACCENT } else { QUIET })
}

pub(super) fn status_dot() -> View {
    view()
        .size(px(7.2))
        .flex_shrink_0()
        .relative()
        .pointer_events(PointerEvents::None)
        .child(
            view()
                .absolute()
                .left(px(-3.84))
                .top(px(-3.84))
                .size(px(14.88))
                .rounded_full()
                .bg(AdaptiveColor::rgb(0x37c893, 0x37c893).opacity(0.12)),
        )
        .child(view().size(px(7.2)).rounded_full().bg(ACCENT_STRONG))
}

pub(super) fn transport_badge(
    snapshot: Signal<NshSnapshot>,
    key: &'static str,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(8.8))
        .rounded_full()
        .border_1()
        .border_color(BORDER)
        .child(status_dot())
        .child(
            text(move || tr(snapshot, key))
                .text_size(px(11.68))
                .line_height(px(17.52))
                .text_color(MUTED),
        )
}

pub(super) fn page_heading(
    snapshot: Signal<NshSnapshot>,
    viewport: Memo<f32>,
    brow: &'static str,
    title: &'static str,
    description: &'static str,
) -> View {
    view()
        .test_id("page-heading")
        .flex_1()
        .min_w(px(0.0))
        .child(eyebrow(snapshot, brow, true))
        .child(
            text(move || tr(snapshot, title))
                .test_id("page-title")
                .mt(px(12.8))
                .max_w(move || heading_width(snapshot, viewport.get()))
                .text_size(move || px(heading_size(viewport.get())))
                .line_height(move || px(heading_size(viewport.get()) * 0.98))
                .letter_spacing(move || px(heading_size(viewport.get()) * -0.055))
                .font_weight(FontWeight::BOLD),
        )
        .child(
            text(move || tr(snapshot, description))
                .max_w(px(672.0))
                .mt(px(19.2))
                .text_size(px(15.68))
                .line_height(px(23.52))
                .text_color(MUTED),
        )
}

fn heading_size(width: f32) -> f32 {
    (23.2 + 0.024 * width).clamp(35.2, 58.4)
}

fn heading_width(snapshot: Signal<NshSnapshot>, width: f32) -> Points {
    let size = heading_size(width) * font_scale();
    let font = format!("700 {size}px {}", workspace_font(snapshot));
    px(measure_text(&font, "0").0 * 12.0)
}

pub(super) fn panel_heading(
    snapshot: Signal<NshSnapshot>,
    symbol: &'static str,
    title: &'static str,
    description: &'static str,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_start()
        .gap(px(13.6))
        .child(
            view()
                .size(px(39.2))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(12.0))
                .border_1()
                .border_color(DECORATIVE_ACCENT.opacity(0.55))
                .child(text(symbol).text_size(px(19.2)).text_color(ACCENT)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    text(move || tr(snapshot, title))
                        .text_size(px(20.8))
                        .line_height(px(31.2))
                        .letter_spacing(px(-0.312))
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(move || tr(snapshot, description))
                        .mt(px(5.6))
                        .text_size(px(13.12))
                        .line_height(px(19.68))
                        .text_color(MUTED),
                ),
        )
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
        .min_h(px(44.0))
        .items_center()
        .justify_center()
        .px(px(14.4))
        .rounded(px(10.4))
        .border_1()
        .border_color(BORDER)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(ACCENT).bg(SELECTED))
        .child(
            text(move || tr(snapshot, key))
                .text_size(px(13.12))
                .line_height(px(19.68))
                .font_weight(FontWeight::BOLD)
                .text_color(ACCENT),
        )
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

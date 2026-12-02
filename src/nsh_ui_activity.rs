//! Activity rows and support diagnostics projected from the host snapshot.

use super::*;

#[derive(Clone, PartialEq)]
struct HistoryRow {
    key: String,
    entry: NshHistorySnapshot,
}

pub(super) fn activity(
    snapshot: Signal<NshSnapshot>,
    viewport: Memo<f32>,
    selected: Signal<Option<String>>,
) -> impl IntoElement {
    let confirming = signal(false);
    view()
        .child(
            view()
                .flex_row()
                .items_end()
                .gap(px(32.0))
                .mb(px(48.0))
                .child(page_heading(
                    snapshot,
                    viewport,
                    "workspace.activityEyebrow",
                    "history.title",
                    "workspace.activityIntro",
                ))
                .child(clear_control(snapshot, confirming)),
        )
        .child(when(
            move || confirming.get(),
            move || clear_confirmation(snapshot, confirming, selected),
        ))
        .child(
            view()
                .test_id("history-table")
                .pr(px(15.0))
                .border_t_1()
                .border_b_1()
                .border_color(BORDER)
                .child(history_header(snapshot))
                .child(when(
                    move || snapshot.with(|s| s.history_entries.is_empty()),
                    move || {
                        view().min_h(px(74.0)).justify_center().px_4().child(
                            text(move || tr(snapshot, "history.empty"))
                                .text_size(px(12.0))
                                .text_color(QUIET),
                        )
                    },
                ))
                .child(each(
                    move || snapshot.with(|s| history_rows(&s.history_entries)),
                    |row| row.key.clone(),
                    move |row, _| history_record(row, snapshot, selected),
                )),
        )
        .child(when(
            move || selected_entry(snapshot, selected).is_some(),
            move || history_detail(snapshot, selected),
        ))
        .child(view().mt(px(40.0)).child(diagnostics(snapshot)))
}

fn clear_control(snapshot: Signal<NshSnapshot>, confirming: Signal<bool>) -> impl IntoElement {
    button()
        .test_id("clear-history-confirm")
        .accessibility_label(move || Some(tr(snapshot, "history.clear").into()))
        .disabled(move || snapshot.with(|s| s.busy || s.history_entries.is_empty()))
        .on_press(move || {
            if !snapshot.with(|s| s.busy || s.history_entries.is_empty()) {
                confirming.set(true);
            }
        })
        .min_h(px(44.0))
        .items_center()
        .justify_center()
        .px(px(14.4))
        .rounded(px(10.4))
        .border_1()
        .border_color(ACCENT_STRONG)
        .disabled_style(|s| s.opacity(0.45))
        .focus_visible(|s| s.bg(SELECTED))
        .child(
            text(move || tr(snapshot, "history.clear"))
                .text_size(px(13.12))
                .font_weight(FontWeight::BOLD)
                .text_color(ACCENT),
        )
}

fn clear_confirmation(
    snapshot: Signal<NshSnapshot>,
    confirming: Signal<bool>,
    selected: Signal<Option<String>>,
) -> impl IntoElement {
    card()
        .mb_5()
        .child(text(move || tr(snapshot, "workspace.clearHistoryPrompt")).text_sm())
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .child(
                    button()
                        .test_id("clear_history")
                        .accessibility_label(move || Some(tr(snapshot, "history.clear").into()))
                        .disabled(move || snapshot.with(|s| s.busy))
                        .on_press(move || {
                            if snapshot.with(|s| s.busy) {
                                return;
                            }
                            post("clear_history", None);
                            selected.set(None);
                            confirming.set(false);
                        })
                        .min_h(px(44.0))
                        .items_center()
                        .justify_center()
                        .px_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(ERROR)
                        .child(
                            text(move || tr(snapshot, "history.clear"))
                                .text_sm()
                                .text_color(ERROR),
                        ),
                )
                .child(
                    button()
                        .test_id("keep-history")
                        .accessibility_label(move || {
                            Some(tr(snapshot, "workspace.keepHistory").into())
                        })
                        .on_press(move || confirming.set(false))
                        .min_h(px(44.0))
                        .items_center()
                        .justify_center()
                        .px_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(BORDER)
                        .child(text(move || tr(snapshot, "workspace.keepHistory")).text_sm()),
                ),
        )
}

pub(super) fn history_key(index: usize, entry: &NshHistorySnapshot) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        entry.timestamp, entry.direction, entry.name, entry.outcome, index
    )
}

fn history_rows(entries: &[NshHistorySnapshot]) -> Vec<HistoryRow> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| HistoryRow {
            key: history_key(index, entry),
            entry: entry.clone(),
        })
        .collect()
}

fn history_header(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_4()
        .min_h(px(42.0))
        .px_4()
        .border_b_1()
        .border_color(BORDER)
        .text_size(px(10.4))
        .font_weight(FontWeight::BOLD)
        .text_color(QUIET)
        .child(
            text(move || tr(snapshot, "workspace.historyItem"))
                .basis(px(0.0))
                .flex_grow(1.7)
                .min_w(px(192.0)),
        )
        .child(
            text(move || tr(snapshot, "workspace.historyDirection"))
                .basis(px(0.0))
                .flex_grow(0.7)
                .min_w(px(0.0)),
        )
        .child(
            text(move || tr(snapshot, "workspace.historyState"))
                .basis(px(0.0))
                .flex_grow(0.8)
                .min_w(px(0.0)),
        )
        .child(
            text(move || tr(snapshot, "workspace.historyTime"))
                .basis(px(0.0))
                .flex_grow(1.0)
                .min_w(px(0.0)),
        )
        .child(view().w(px(32.0)))
}

fn history_record(
    row: ReadSignal<HistoryRow>,
    snapshot: Signal<NshSnapshot>,
    selected: Signal<Option<String>>,
) -> impl IntoElement {
    view().test_id("history-entry").child(
        button()
            .test_id("history-details")
            .accessibility_label(move || Some(tr(snapshot, "workspace.details").into()))
            .selected(move || {
                selected.with(|key| key.as_deref() == Some(row.with(|r| r.key.clone()).as_str()))
            })
            .on_press(move || {
                let key = row.with(|r| r.key.clone());
                selected.update(|value| {
                    if value.as_ref() == Some(&key) {
                        *value = None;
                    } else {
                        *value = Some(key);
                    }
                });
            })
            .w_full()
            .flex_row()
            .items_center()
            .gap_4()
            .min_h(px(74.0))
            .px_4()
            .border_b_1()
            .border_color(BORDER)
            .text_size(px(12.0))
            .text_color(MUTED)
            .hover(|s| s.bg(CARD).text_color(FOREGROUND))
            .focus_visible(|s| s.bg(SELECTED))
            .child(
                view()
                    .basis(px(0.0))
                    .flex_grow(1.7)
                    .min_w(px(192.0))
                    .child(
                        text(move || row.with(|r| r.entry.name.clone()))
                            .test_id("history-name")
                            .number_of_lines(1)
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(
                        text(move || row.with(|r| r.entry.size.clone()))
                            .mt(px(2.4))
                            .text_size(px(11.2))
                            .text_color(QUIET),
                    ),
            )
            .child(
                text(move || row.with(|r| r.entry.direction.clone()))
                    .basis(px(0.0))
                    .flex_grow(0.7)
                    .min_w(px(0.0)),
            )
            .child(
                text(move || row.with(|r| r.entry.outcome.clone()))
                    .test_id("history-status")
                    .basis(px(0.0))
                    .flex_grow(0.8)
                    .min_w(px(0.0))
                    .text_size(px(10.72))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || row.with(|r| history_status_color(&r.entry.outcome_code))),
            )
            .child(
                text(move || row.with(|r| r.entry.timestamp.clone()))
                    .test_id("history-timestamp")
                    .basis(px(0.0))
                    .flex_grow(1.0)
                    .min_w(px(0.0))
                    .number_of_lines(2),
            )
            .child(text("→").w(px(32.0))),
    )
}

fn history_status_color(outcome: &str) -> AdaptiveColor {
    match outcome {
        "completed" => ACCENT,
        "cancelled" | "stopped" | "failed" | "expired" => ERROR,
        _ => MUTED,
    }
}

fn selected_entry(
    snapshot: Signal<NshSnapshot>,
    selected: Signal<Option<String>>,
) -> Option<NshHistorySnapshot> {
    let key = selected.get()?;
    snapshot.with(|s| {
        s.history_entries
            .iter()
            .enumerate()
            .find(|(index, entry)| history_key(*index, entry) == key)
            .map(|(_, entry)| entry.clone())
    })
}

fn history_detail(
    snapshot: Signal<NshSnapshot>,
    selected: Signal<Option<String>>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .mt(px(20.0))
        .py(px(18.4))
        .px(px(19.2))
        .border_l(px(2.0))
        .border_color(ACCENT)
        .bg(CARD)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(eyebrow(snapshot, "workspace.details", false))
                .child(
                    text(move || {
                        selected_entry(snapshot, selected)
                            .map(|entry| entry.name)
                            .unwrap_or_default()
                    })
                    .mt(px(5.6))
                    .text_size(px(17.6))
                    .letter_spacing(px(-0.264))
                    .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(move || {
                        selected_entry(snapshot, selected)
                            .map(|entry| format!("{} · {}", entry.timestamp, entry.detail))
                            .unwrap_or_default()
                    })
                    .test_id("history-detail")
                    .mt(px(4.0))
                    .text_size(px(12.48))
                    .text_color(MUTED)
                    .selectable(true),
                ),
        )
        .child(
            button()
                .test_id("history-collapse")
                .accessibility_label(move || Some(tr(snapshot, "workspace.collapse").into()))
                .on_press(move || selected.set(None))
                .py_1()
                .focus_visible(|s| s.bg(SELECTED))
                .child(
                    text(move || format!("{} ×", tr(snapshot, "workspace.collapse")))
                        .text_size(px(12.0))
                        .text_color(ACCENT),
                ),
        )
}

pub(super) fn diagnostics(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(section_title(snapshot, "diagnostics.action"))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .child(action_button(
                    snapshot,
                    "diagnostics.action",
                    "diagnostics",
                    || false,
                ))
                .child(action_button(
                    snapshot,
                    "diagnostics.save",
                    "save_diagnostics",
                    move || snapshot.with(|s| s.diagnostics.is_empty()),
                )),
        )
        .child(when(
            move || snapshot.with(|s| !s.diagnostics.is_empty()),
            move || {
                input()
                    .test_id("diagnostics-report")
                    .label(move || tr(snapshot, "diagnostics.action"))
                    .value(move || snapshot.with(|s| s.diagnostics.clone()))
                    .readonly(true)
                    .multiline(true)
                    .scrollbar(true)
                    .w_full()
                    .h(px(140.0))
                    .p_3()
                    .rounded_lg()
                    .bg(INPUT)
                    .text_xs()
                    .text_color(FOREGROUND)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_history_entries_remain_independently_addressable() {
        let entry = NshHistorySnapshot {
            name: "same-name.txt".into(),
            timestamp: "same-second".into(),
            ..Default::default()
        };
        let rows = history_rows(&[entry.clone(), entry]);
        assert_ne!(rows[0].key, rows[1].key);
        assert_eq!(rows[0].entry, rows[1].entry);
    }
}

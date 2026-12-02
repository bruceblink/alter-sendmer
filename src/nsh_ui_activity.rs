//! History, result details and support diagnostics from the host snapshot.

use super::*;

#[derive(Clone, PartialEq)]
struct HistoryRow {
    key: String,
    entry: NshHistorySnapshot,
}

pub(super) fn activity(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    let confirming_clear = signal(false);
    view()
        .gap_5()
        .child(section_title(snapshot, "history.title"))
        .child(
            button()
                .test_id("clear-history-confirm")
                .disabled(move || snapshot.with(|s| s.busy || s.history_entries.is_empty()))
                .on_press(move || {
                    if !snapshot.with(|s| s.busy || s.history_entries.is_empty()) {
                        confirming_clear.set(true);
                    }
                })
                .accessibility_label(move || Some(tr(snapshot, "history.clear").into()))
                .py_2()
                .px_3()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .disabled_style(|style| style.opacity(0.45))
                .focus_visible(|style| style.border_color(ACCENT))
                .child(
                    text(move || tr(snapshot, "history.clear"))
                        .text_sm()
                        .text_color(MUTED),
                ),
        )
        .child(when(
            move || confirming_clear.get(),
            move || {
                card()
                    .child(text(move || tr(snapshot, "workspace.clearHistoryPrompt")).text_sm())
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                button()
                                    .test_id("clear_history")
                                    .disabled(move || snapshot.with(|s| s.busy))
                                    .on_press(move || {
                                        if snapshot.with(|s| s.busy) {
                                            return;
                                        }
                                        post("clear_history", None);
                                        confirming_clear.set(false);
                                    })
                                    .px_3()
                                    .py_3()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(ERROR)
                                    .child(
                                        text(move || tr(snapshot, "history.clear"))
                                            .text_color(ERROR),
                                    ),
                            )
                            .child(
                                button()
                                    .on_press(move || confirming_clear.set(false))
                                    .px_3()
                                    .py_3()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(BORDER)
                                    .child(text(move || tr(snapshot, "workspace.keepHistory"))),
                            ),
                    )
            },
        ))
        .child(when(
            move || snapshot.with(|s| s.history_entries.is_empty()),
            move || {
                text(move || tr(snapshot, "history.empty"))
                    .text_base()
                    .text_color(MUTED)
            },
        ))
        .child(each(
            move || snapshot.with(|s| history_rows(&s.history_entries)),
            |row| row.key.clone(),
            move |row, _| history_card(row, snapshot),
        ))
        .child(diagnostics(snapshot))
}

fn history_rows(entries: &[NshHistorySnapshot]) -> Vec<HistoryRow> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| HistoryRow {
            key: format!(
                "{}:{}:{}:{}:{}",
                entry.timestamp, entry.direction, entry.name, entry.outcome, index
            ),
            entry: entry.clone(),
        })
        .collect()
}

fn history_card(row: ReadSignal<HistoryRow>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    let expanded = signal(false);
    card()
        .child(
            text(move || row.with(|r| r.entry.name.clone()))
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .selectable(true),
        )
        .child(
            text(move || {
                row.with(|r| {
                    format!(
                        "{} · {} · {}",
                        r.entry.direction, r.entry.outcome, r.entry.size
                    )
                })
            })
            .text_sm()
            .text_color(ACCENT),
        )
        .child(
            text(move || row.with(|r| r.entry.timestamp.clone()))
                .text_xs()
                .text_color(MUTED),
        )
        .child(
            button()
                .selected(expanded)
                .on_press(move || expanded.update(|value| *value = !*value))
                .accessibility_label(move || Some(tr(snapshot, "workspace.details").into()))
                .py_2()
                .focus_visible(|style| style.bg(SELECTED))
                .child(
                    text(move || tr(snapshot, "workspace.details"))
                        .text_sm()
                        .text_color(ACCENT),
                ),
        )
        .child(when(
            move || expanded.get(),
            move || {
                text(move || row.with(|r| r.entry.detail.clone()))
                    .text_sm()
                    .text_color(MUTED)
                    .selectable(true)
            },
        ))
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

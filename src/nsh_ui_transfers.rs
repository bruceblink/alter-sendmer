//! Prototype transfer rows and history summaries, projected from real host data.

use super::*;

pub(super) fn active_transfers(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .mt(px(51.2))
        .child(section_heading(
            snapshot,
            screen,
            workspace_scroll,
            "workspace.activeEyebrow",
            "workspace.activeTitle",
            "workspace.viewAll",
        ))
        .child(
            view()
                .border_t_1()
                .border_b_1()
                .border_color(BORDER)
                .child(when(
                    move || snapshot.with(|s| s.active_transfers.is_empty()),
                    move || {
                        view().min_h(px(112.0)).justify_center().child(
                            text(move || tr(snapshot, "workspace.emptyActive"))
                                .text_size(px(13.12))
                                .text_color(QUIET),
                        )
                    },
                ))
                .child(each(
                    move || snapshot.with(|s| s.active_transfers.clone()),
                    |transfer| transfer.action.clone(),
                    move |transfer, _| transfer_row(transfer, snapshot),
                )),
        )
}

fn section_heading(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    workspace_scroll: ElementRef,
    brow: &'static str,
    title: &'static str,
    link: &'static str,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .mb(px(14.4))
        .child(
            view()
                .child(eyebrow(snapshot, brow, false))
                .child(view().mt(px(5.6)).child(section_title(snapshot, title))),
        )
        .child(
            button()
                .accessibility_label(move || Some(tr(snapshot, link).into()))
                .on_press(move || navigate(screen, Screen::Activity, workspace_scroll))
                .py_1()
                .focus_visible(|s| s.bg(SELECTED))
                .child(
                    text(move || format!("{} →", tr(snapshot, link)))
                        .text_size(px(12.0))
                        .text_color(ACCENT),
                ),
        )
}

fn transfer_row(
    transfer: ReadSignal<NshTransferSnapshot>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .test_id("active-transfer-row")
        .flex_row()
        .items_center()
        .gap(px(14.4))
        .min_h(px(112.0))
        .py(px(16.0))
        .child(transfer_icon(transfer))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(
                                    text(move || transfer.with(|t| t.name.clone()))
                                        .test_id("active-transfer-name")
                                        .text_size(px(15.2))
                                        .line_height(px(22.8))
                                        .font_weight(FontWeight::BOLD)
                                        .number_of_lines(1),
                                )
                                .child(
                                    text(move || {
                                        transfer.with(|t| format!("{} · {}", t.direction, t.size))
                                    })
                                    .mt(px(2.88))
                                    .text_size(px(11.52))
                                    .line_height(px(17.28))
                                    .text_color(QUIET),
                                ),
                        )
                        .child(
                            text(move || transfer.with(|t| format!("{}%", t.percentage.min(100))))
                                .test_id("active-transfer-progress")
                                .font_family(MONO_FONT)
                                .text_size(px(12.48))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ACCENT),
                        ),
                )
                .child(
                    view()
                        .h(px(5.44))
                        .w_full()
                        .mt(px(11.2))
                        .mb(px(7.2))
                        .rounded_full()
                        .bg(SOFT)
                        .child(
                            view()
                                .h_full()
                                .w(move || {
                                    relative(
                                        transfer.with(|t| t.percentage.min(100)) as f32 / 100.0,
                                    )
                                })
                                .rounded_full()
                                .bg(ACCENT_STRONG),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            text(move || transfer.with(|t| t.detail.clone()))
                                .test_id("active-transfer-detail")
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(10.88))
                                .line_height(px(16.32))
                                .text_color(QUIET),
                        )
                        .child(
                            text(move || transfer.with(|t| t.status.clone()))
                                .test_id("active-transfer-status")
                                .text_size(px(10.72))
                                .font_weight(FontWeight::BOLD)
                                .text_color(ACCENT),
                        ),
                ),
        )
        .child(stop_control(transfer, snapshot))
}

fn transfer_icon(transfer: ReadSignal<NshTransferSnapshot>) -> impl IntoElement {
    view()
        .size(px(42.4))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(11.2))
        .bg(DECORATIVE_ACCENT.opacity(0.14))
        .child(
            text(move || {
                transfer.with(|t| {
                    if t.action == "stop_send" {
                        "↑"
                    } else {
                        "↓"
                    }
                })
            })
            .text_size(px(17.6))
            .font_weight(FontWeight::BOLD)
            .text_color(ACCENT),
        )
}

fn stop_control(
    transfer: ReadSignal<NshTransferSnapshot>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    let label = move || {
        if transfer.with(|t| t.action == "stop_send") {
            "sender.stopSharing"
        } else {
            "receiver.stopReceiving"
        }
    };
    button()
        .test_id("stop-active-transfer")
        .disabled(move || !transfer.with(|t| t.can_stop))
        .accessibility_label(move || Some(tr(snapshot, label()).into()))
        .on_press(move || {
            if transfer.with(|t| t.can_stop) {
                post(&transfer.with(|t| t.action.clone()), None);
            }
        })
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .min_w(px(57.6))
        .min_h(px(32.0))
        .px(px(7.2))
        .rounded(px(8.8))
        .border_1()
        .border_color(BORDER)
        .bg(CARD)
        .disabled_style(|s| s.opacity(0.45))
        .focus_visible(|s| s.border_color(ACCENT))
        .child(
            text(move || tr(snapshot, label()))
                .text_size(px(10.56))
                .line_height(px(15.84))
                .text_color(MUTED),
        )
}

pub(super) fn completion(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .test_id("completion-panel")
        .gap_3()
        .mt(px(20.0))
        .py(px(18.4))
        .px(px(19.2))
        .border_l(px(2.0))
        .border_color(ACCENT)
        .bg(CARD)
        .child(eyebrow(snapshot, "workspace.result", false))
        .child(
            text(move || snapshot.with(|s| s.completed_name.clone()))
                .test_id("completed-name")
                .text_size(px(17.6))
                .font_weight(FontWeight::BOLD)
                .selectable(true),
        )
        .child(
            text(move || {
                snapshot.with(|s| format!("{} · {}", s.completed_size, s.completed_detail))
            })
            .test_id("completion-status")
            .text_size(px(12.48))
            .text_color(MUTED),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .child(action_button(
                    snapshot,
                    "receiver.openFolder",
                    "reveal_completed",
                    move || snapshot.with(|s| !s.can_reveal),
                ))
                .child(action_button(
                    snapshot,
                    "transfer.newTransfer",
                    "new_transfer",
                    move || snapshot.with(|s| !s.can_reset),
                )),
        )
}

pub(super) fn recent_history(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    selected: Signal<Option<String>>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    let entries = move || {
        let completed = tr(snapshot, "state.completed");
        snapshot.with(|s| {
            s.history_entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.outcome == completed)
                .take(2)
                .map(|(index, entry)| (super::activity::history_key(index, entry), entry.clone()))
                .collect::<Vec<_>>()
        })
    };
    view()
        .mt(px(40.0))
        .child(section_heading(
            snapshot,
            screen,
            workspace_scroll,
            "workspace.recentEyebrow",
            "workspace.recentTitle",
            "workspace.openHistory",
        ))
        .child(
            view()
                .flex_row()
                .gap_4()
                .border_t_1()
                .border_b_1()
                .border_color(BORDER)
                .child(when(
                    move || entries().is_empty(),
                    move || {
                        view().min_h(px(72.0)).justify_center().child(
                            text(move || tr(snapshot, "history.empty"))
                                .text_size(px(12.0))
                                .text_color(QUIET),
                        )
                    },
                ))
                .child(each(
                    entries,
                    |row| row.0.clone(),
                    move |row, _| {
                        button()
                            .test_id("recent-history-entry")
                            .flex_1()
                            .min_w(px(0.0))
                            .accessibility_label(move || {
                                Some(row.with(|r| r.1.name.clone()).into())
                            })
                            .on_press(move || {
                                selected.set(Some(row.with(|r| r.0.clone())));
                                navigate(screen, Screen::Activity, workspace_scroll);
                            })
                            .flex_row()
                            .items_center()
                            .gap(px(11.2))
                            .min_h(px(72.0))
                            .py(px(12.8))
                            .focus_visible(|s| s.bg(SELECTED))
                            .child(
                                view()
                                    .size(px(32.0))
                                    .flex_shrink_0()
                                    .rounded(px(8.8))
                                    .bg(DECORATIVE_ACCENT.opacity(0.14))
                                    .items_center()
                                    .justify_center()
                                    .child(text("✓").text_size(px(12.0)).text_color(ACCENT)),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(
                                        text(move || row.with(|r| r.1.name.clone()))
                                            .number_of_lines(1)
                                            .text_size(px(15.2))
                                            .font_weight(FontWeight::BOLD),
                                    )
                                    .child(
                                        text(move || {
                                            row.with(|r| {
                                                format!("{} · {}", r.1.direction, r.1.timestamp)
                                            })
                                        })
                                        .text_size(px(11.52))
                                        .text_color(QUIET),
                                    ),
                            )
                            .child(
                                text(move || row.with(|r| r.1.outcome.clone()))
                                    .text_size(px(10.88))
                                    .text_color(ACCENT),
                            )
                    },
                )),
        )
}

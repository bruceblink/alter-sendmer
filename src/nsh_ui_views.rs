//! Send and receive composers with separate capabilities and live transfer cards.

use super::*;

pub(super) fn workspace(
    ticket: Signal<InputDraft>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .gap_5()
        .child(section_title(snapshot, "workspace.title"))
        .child(
            text(move || tr(snapshot, "appSubtitle"))
                .text_sm()
                .text_color(MUTED),
        )
        .child(active_transfers(snapshot))
        .child(when(
            move || snapshot.with(show_completion),
            move || completion(snapshot),
        ))
        .child(send_panel(snapshot))
        .child(receive_panel(ticket, snapshot))
}

fn send_panel(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(section_title(snapshot, "sender.title"))
        .child(
            text(move || tr(snapshot, "sender.subtitle"))
                .text_sm()
                .text_color(MUTED),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .child(action_button(
                    snapshot,
                    "sender.browseFile",
                    "choose_send",
                    move || snapshot.with(|s| s.busy),
                ))
                .child(action_button(
                    snapshot,
                    "sender.browseFolder",
                    "choose_folder",
                    move || snapshot.with(|s| s.busy),
                )),
        )
        .child(
            text(move || snapshot.with(|state| state.selected_name.clone()))
                .test_id("selected-name")
                .text_base()
                .selectable(true),
        )
        .child(send_control(snapshot))
        .child(when(
            move || snapshot.with(|s| !s.ticket.is_empty()),
            move || sender_ticket(snapshot),
        ))
}

fn send_control(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    button()
        .test_id("send-primary")
        .disabled(move || {
            snapshot.with(|s| !(s.can_start_send || s.can_retry_send || can_stop(s, "stop_send")))
        })
        .accessibility_label(move || Some(tr(snapshot, send_button_key(&snapshot.get())).into()))
        .on_press(move || {
            if snapshot
                .with(|s| !(s.can_start_send || s.can_retry_send || can_stop(s, "stop_send")))
            {
                return;
            }
            let action = snapshot.with(|s| {
                if can_stop(s, "stop_send") {
                    "stop_send"
                } else if s.can_retry_send {
                    "retry_send"
                } else {
                    "start_send"
                }
            });
            post(action, None);
        })
        .w_full()
        .py_3()
        .px_3()
        .rounded_lg()
        .bg(ACCENT)
        .border_2()
        .border_color(ACCENT)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(FOREGROUND))
        .child(
            text(move || tr(snapshot, send_button_key(&snapshot.get())))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ACCENT_FOREGROUND),
        )
}

fn send_button_key(snapshot: &NshSnapshot) -> &'static str {
    if snapshot.send_phase == "stopping" {
        "sender.stoppingTransmission"
    } else if can_stop(snapshot, "stop_send") {
        "sender.stopSharing"
    } else if snapshot.can_retry_send {
        "transfer.tryAgain"
    } else {
        "sender.startSharing"
    }
}

fn sender_ticket(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_3()
        .child(text(move || tr(snapshot, "sender.shareThisTicket")).text_sm())
        .child(
            input()
                .test_id("sender-ticket")
                .label(move || tr(snapshot, "sender.shareThisTicket"))
                .value(move || snapshot.with(|s| s.ticket.clone()))
                .readonly(true)
                .multiline(true)
                .scrollbar(true)
                .h(px(76.0))
                .w_full()
                .p_3()
                .rounded_lg()
                .bg(INPUT)
                .text_sm()
                .text_color(FOREGROUND),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .child(action_button(
                    snapshot,
                    "sender.copyToClipboard",
                    "copy_ticket",
                    move || snapshot.with(|s| s.ticket.is_empty()),
                ))
                .child(action_button(
                    snapshot,
                    "sender.saveTicket",
                    "save_ticket",
                    move || snapshot.with(|s| s.ticket.is_empty()),
                ))
                .child(action_button(
                    snapshot,
                    "sender.openSharedFolder",
                    "open_shared_folder",
                    || false,
                )),
        )
        .child(
            text(move || tr(snapshot, "sender.keepAppOpen"))
                .text_xs()
                .text_color(MUTED),
        )
}

fn receive_panel(ticket: Signal<InputDraft>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(section_title(snapshot, "receiver.title"))
        .child(
            text(move || tr(snapshot, "receiver.subtitle"))
                .text_sm()
                .text_color(MUTED),
        )
        .child(
            text(move || format!("1. {}", tr(snapshot, "receiver.ticketLabel")))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(ticket_input(ticket, snapshot))
        .child(action_button(
            snapshot,
            "receiver.pasteFromClipboard",
            "paste_ticket",
            move || snapshot.with(|s| s.busy),
        ))
        .child(
            text(move || format!("2. {}", tr(snapshot, "receiver.saveToFolder")))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            input()
                .test_id("save-path")
                .label(move || tr(snapshot, "receiver.saveToFolder"))
                .value(move || snapshot.with(|s| s.save_path.clone()))
                .readonly(true)
                .w_full()
                .h(px(42.0))
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(INPUT)
                .text_sm()
                .text_color(FOREGROUND),
        )
        .child(action_button(
            snapshot,
            "browse",
            "choose_save",
            move || snapshot.with(|s| s.busy),
        ))
        .child(
            text(move || format!("3. {}", tr(snapshot, "receiver.startReceiving")))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(receive_control(snapshot))
        .child(receiver_help(snapshot))
}

fn ticket_input(ticket: Signal<InputDraft>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    input()
        .test_id("receive-ticket")
        .label(move || tr(snapshot, "receiver.ticketLabel"))
        .value(move || ticket.with(|draft| draft.value.clone()))
        .on_change(move |value: &str| {
            let request_id = post("set_ticket", Some(value));
            ticket.update(|draft| draft.edit(value, request_id));
        })
        .readonly(move || snapshot.with(|s| s.busy))
        .placeholder(move || tr(snapshot, "receiver.pasteTicket"))
        .auto_correct(false)
        .auto_capitalize(AutoCapitalize::None)
        .multiline(true)
        .scrollbar(true)
        .w_full()
        .h(px(88.0))
        .p_3()
        .border_1()
        .border_color(BORDER)
        .rounded_lg()
        .bg(INPUT)
        .text_color(FOREGROUND)
        .focus_visible(|style| style.border_color(ACCENT))
}

fn receive_control(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    button()
        .test_id("receive-primary")
        .accessibility_label(move || Some(tr(snapshot, receive_button_key(&snapshot.get())).into()))
        .disabled(move || {
            snapshot.with(|s| {
                !(s.can_start_receive || s.can_retry_receive || can_stop(s, "stop_receive"))
            })
        })
        .on_press(move || {
            if snapshot.with(|s| {
                !(s.can_start_receive || s.can_retry_receive || can_stop(s, "stop_receive"))
            }) {
                return;
            }
            let action = snapshot.with(|s| {
                if can_stop(s, "stop_receive") {
                    "stop_receive"
                } else if s.can_retry_receive {
                    "retry_receive"
                } else {
                    "start_receive"
                }
            });
            post(action, None);
        })
        .w_full()
        .py_3()
        .px_3()
        .rounded_lg()
        .bg(ACCENT)
        .border_2()
        .border_color(ACCENT)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(FOREGROUND))
        .child(
            text(move || tr(snapshot, receive_button_key(&snapshot.get())))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ACCENT_FOREGROUND),
        )
}

fn receive_button_key(snapshot: &NshSnapshot) -> &'static str {
    if snapshot.receive_phase == "stopping" {
        "state.stopping"
    } else if can_stop(snapshot, "stop_receive") {
        "receiver.stopReceiving"
    } else if snapshot.can_retry_receive {
        "transfer.tryAgain"
    } else {
        "receiver.startReceiving"
    }
}

fn receiver_help(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    let open = signal(false);
    view()
        .gap_3()
        .child(
            button()
                .test_id("receiver-help")
                .accessibility_label(move || Some(tr(snapshot, "receiver.howToReceive").into()))
                .selected(open)
                .on_press(move || open.update(|value| *value = !*value))
                .py_2()
                .focus_visible(|style| style.bg(SELECTED))
                .child(
                    text(move || tr(snapshot, "receiver.howToReceive"))
                        .text_sm()
                        .text_color(MUTED),
                ),
        )
        .child(when(
            move || open.get(),
            move || {
                view().gap_2().children(
                    [
                        "receiver.instruction1",
                        "receiver.instruction2",
                        "receiver.instruction3",
                        "receiver.instruction4",
                        "receiver.instruction5",
                    ]
                    .map(|key| text(move || tr(snapshot, key)).text_sm().text_color(MUTED)),
                )
            },
        ))
}

fn active_transfers(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_3()
        .child(
            text(move || tr(snapshot, "transfer.progress"))
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(when(
            move || snapshot.with(|s| s.active_transfers.is_empty()),
            move || {
                text(move || tr(snapshot, "workspace.emptyActive"))
                    .text_sm()
                    .text_color(MUTED)
            },
        ))
        .child(each(
            move || snapshot.with(|s| s.active_transfers.clone()),
            |transfer| transfer.action.clone(),
            move |transfer, _| transfer_card(transfer, snapshot),
        ))
}

fn transfer_card(
    transfer: ReadSignal<NshTransferSnapshot>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    card()
        .child(
            text(move || transfer.with(|t| format!("{} · {}", t.direction, t.name)))
                .test_id("active-transfer-name")
                .text_base()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text(move || transfer.with(|t| t.status.clone()))
                .text_sm()
                .text_color(ACCENT),
        )
        .child(
            view().h(px(6.0)).w_full().rounded_full().bg(INPUT).child(
                view()
                    .h_full()
                    .w(move || relative(transfer.with(|t| t.percentage.min(100)) as f32 / 100.0))
                    .rounded_full()
                    .bg(ACCENT),
            ),
        )
        .child(
            text(move || transfer.with(|t| format!("{}% · {}", t.percentage.min(100), t.size)))
                .text_sm()
                .text_color(FOREGROUND),
        )
        .child(
            text(move || transfer.with(|t| t.detail.clone()))
                .text_xs()
                .text_color(MUTED),
        )
        .child(
            button()
                .test_id("stop-active-transfer")
                .disabled(move || !transfer.with(|t| t.can_stop))
                .accessibility_label(move || {
                    Some(
                        tr(
                            snapshot,
                            if transfer.with(|t| t.action == "stop_send") {
                                "sender.stopSharing"
                            } else {
                                "receiver.stopReceiving"
                            },
                        )
                        .into(),
                    )
                })
                .on_press(move || {
                    if !transfer.with(|t| t.can_stop) {
                        return;
                    }
                    post(&transfer.with(|t| t.action.clone()), None);
                })
                .py_2()
                .px_3()
                .border_1()
                .border_color(BORDER)
                .rounded_lg()
                .disabled_style(|style| style.opacity(0.45))
                .focus_visible(|style| style.border_color(ACCENT))
                .child(
                    text(move || {
                        tr(
                            snapshot,
                            if transfer.with(|t| t.action == "stop_send") {
                                "sender.stopSharing"
                            } else {
                                "receiver.stopReceiving"
                            },
                        )
                    })
                    .text_sm(),
                ),
        )
}

fn completion(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(section_title(snapshot, "workspace.result"))
        .child(
            text(move || snapshot.with(|s| s.completed_name.clone()))
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .selectable(true),
        )
        .child(
            text(move || {
                snapshot.with(|s| format!("{} · {}", s.completed_size, s.completed_detail))
            })
            .text_sm()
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

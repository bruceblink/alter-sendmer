//! Prototype composers backed by native inputs and real transfer actions.

use super::*;

pub(super) fn workspace(
    ticket: Signal<InputDraft>,
    snapshot: Signal<NshSnapshot>,
    viewport: Memo<f32>,
    screen: Signal<Screen>,
    selected_history: Signal<Option<String>>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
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
                    "workspace.instant",
                    "workspace.headline",
                    "workspace.intro",
                ))
                .child(transport_badge(snapshot, "workspace.peerEnabled")),
        )
        .child(
            view()
                .test_id("action-grid")
                .flex_row()
                .items_stretch()
                .gap(px(16.0))
                .child(view().flex_1().min_w(px(0.0)).child(send_panel(snapshot)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(receive_panel(ticket, snapshot)),
                ),
        )
        .child(super::transfers::active_transfers(
            snapshot,
            screen,
            workspace_scroll,
        ))
        .child(when(
            move || snapshot.with(show_completion),
            move || super::transfers::completion(snapshot),
        ))
        .child(super::transfers::recent_history(
            snapshot,
            screen,
            selected_history,
            workspace_scroll,
        ))
}

fn send_panel(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    let choosing = signal(false);
    card()
        .test_id("send-panel")
        .gap_0()
        .min_h(px(245.0))
        .flex_auto()
        .border_color(DECORATIVE_ACCENT.opacity(0.4))
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear(deg(145.0))
        .gradient_from(AdaptiveColor::new(rgba(0x1d453c94), rgba(0x1d453c94)))
        .gradient_to(CARD)
        .gradient_to_position(percentage(0.65))
        .style_with(|s| s.shadow([panel_shadow()]))
        .child(panel_heading(
            snapshot,
            "↑",
            "workspace.sendTitle",
            "workspace.sendIntro",
        ))
        .child(
            view()
                .mt(px(43.2))
                .child(source_chooser(snapshot, choosing)),
        )
        .child(when(
            move || choosing.get(),
            move || {
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .mt_2()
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
                    ))
            },
        ))
        .child(when(
            move || snapshot.with(has_send_source),
            move || {
                view()
                    .gap_3()
                    .mt_3()
                    .child(
                        text(move || snapshot.with(|s| s.selected_name.clone()))
                            .test_id("selected-name")
                            .text_sm()
                            .selectable(true),
                    )
                    .child(send_control(snapshot))
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .mt(px(13.6))
                .child(status_dot())
                .child(
                    text(move || tr(snapshot, "workspace.sendFootnote"))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.2))
                        .line_height(px(16.8))
                        .text_color(QUIET),
                ),
        )
        .child(when(
            move || snapshot.with(|s| !s.ticket.is_empty()),
            move || view().mt_4().child(sender_ticket(snapshot)),
        ))
}

fn has_send_source(snapshot: &NshSnapshot) -> bool {
    !snapshot.selected_name.is_empty()
        || !snapshot.ticket.is_empty()
        || (snapshot.send_phase != "idle" && !snapshot.send_phase.is_empty())
}

fn source_chooser(snapshot: Signal<NshSnapshot>, choosing: Signal<bool>) -> impl IntoElement {
    #[cfg(windows)]
    let label = text(move || format!("{} ", tr(snapshot, "workspace.chooseSource")))
        .child(text("↗").font_family(move || windows_symbol_font(snapshot, "↗")));
    #[cfg(not(windows))]
    let label = text(move || format!("{} ↗", tr(snapshot, "workspace.chooseSource")));
    button()
        .test_id("choose-source")
        .accessibility_label(move || Some(tr(snapshot, "workspace.chooseSource").into()))
        .selected(choosing)
        .disabled(move || snapshot.with(|s| s.busy))
        .on_press(move || {
            if !snapshot.with(|s| s.busy) {
                choosing.update(|value| *value = !*value);
            }
        })
        .w_full()
        .min_h(px(44.0))
        .px(px(16.0))
        .rounded(px(10.4))
        .border_1()
        .border_color(ACCENT)
        .bg(ACCENT)
        .disabled_style(|s| s.opacity(0.45))
        .focus_visible(|s| s.border_color(FOREGROUND))
        .flex_row()
        .items_center()
        .justify_center()
        .child(
            label
                .text_size(px(13.12))
                .line_height(px(19.68))
                .font_weight(FontWeight::BOLD)
                .text_color(ACCENT_FOREGROUND),
        )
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
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px(px(16.0))
        .rounded(px(10.4))
        .bg(ACCENT)
        .border_1()
        .border_color(ACCENT)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(FOREGROUND))
        .child(
            text(move || tr(snapshot, send_button_key(&snapshot.get())))
                .text_size(px(13.12))
                .line_height(px(19.68))
                .font_weight(FontWeight::BOLD)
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
    let expanded = signal(false);
    card()
        .test_id("receive-panel")
        .gap_0()
        .min_h(px(245.0))
        .flex_auto()
        .style_with(|s| s.shadow([panel_shadow()]))
        .child(panel_heading(
            snapshot,
            "↓",
            "workspace.receiveTitle",
            "workspace.receiveIntro",
        ))
        .child(
            view()
                .mt(px(31.2))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .mb(px(7.2))
                        .child(
                            text(move || tr(snapshot, "receiver.ticketLabel"))
                                .text_size(px(11.68))
                                .line_height(px(17.52))
                                .h(move || px(17.52 * font_scale()))
                                .number_of_lines(1)
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(
                            button()
                                .test_id("receive-options")
                                .accessibility_label(move || {
                                    Some(tr(snapshot, "workspace.receiveOptions").into())
                                })
                                .selected(expanded)
                                .on_press(move || expanded.update(|value| *value = !*value))
                                .w(px(28.0))
                                .h(move || px(17.52 * font_scale()))
                                .rounded(px(4.0))
                                .focus_visible(|s| s.bg(SELECTED).border_1().border_color(ACCENT))
                                .child(text("⋯").text_size(px(16.0)).text_color(ACCENT)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.8))
                        .child(ticket_input(ticket, snapshot))
                        .child(receive_control(snapshot)),
                )
                .child(
                    text(move || tr(snapshot, "workspace.ticketHint"))
                        .mt(px(8.0))
                        .text_size(px(11.2))
                        .line_height(px(16.8))
                        .text_color(QUIET),
                ),
        )
        .child(when(
            move || expanded.get(),
            move || receive_options(snapshot),
        ))
}

fn receive_options(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .test_id("receive-options-panel")
        .gap_3()
        .mt_4()
        .pt_3()
        .border_t_1()
        .border_color(BORDER)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(action_button(
                    snapshot,
                    "receiver.pasteFromClipboard",
                    "paste_ticket",
                    move || snapshot.with(|s| s.busy),
                ))
                .child(action_button(
                    snapshot,
                    "receiver.importTicket",
                    "import_ticket",
                    move || snapshot.with(|s| s.busy),
                )),
        )
        .child(
            text(move || tr(snapshot, "receiver.saveToFolder"))
                .text_size(px(11.68))
                .font_weight(FontWeight::BOLD),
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
                .rounded(px(9.6))
                .bg(INPUT)
                .text_size(px(13.12))
                .text_color(FOREGROUND),
        )
        .child(action_button(
            snapshot,
            "browse",
            "choose_save",
            move || snapshot.with(|s| s.busy),
        ))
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
        .multiline(false)
        .scrollbar(true)
        .flex_grow(1.0)
        .flex_shrink(1.0)
        .basis(move || ticket_preferred_width(snapshot))
        .min_w(px(0.0))
        .h(px(44.0))
        .px(px(12.8))
        .border_1()
        .border_color(BORDER)
        .rounded(px(9.6))
        .bg(INPUT)
        .text_size(px(16.0))
        .text_color(FOREGROUND)
        .focus_visible(|s| s.border_color(ACCENT))
}

fn ticket_preferred_width(snapshot: Signal<NshSnapshot>) -> Points {
    // A twenty-character basis mirrors the prototype's text input. The long
    // draft must never determine the row's intrinsic width.
    let font = format!("400 {}px {}", 16.0 * font_scale(), workspace_font(snapshot));
    px(measure_text(&font, "0").0 * 20.0 + 2.0 * 12.8 + 2.0)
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
        .flex_row()
        .flex_shrink(1.0)
        .items_center()
        .justify_center()
        .min_w(px(44.0))
        .min_h(px(44.0))
        .px(px(14.4))
        .rounded(px(10.4))
        .bg(AdaptiveColor::TRANSPARENT)
        .border_1()
        .border_color(ACCENT_STRONG)
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.border_color(FOREGROUND))
        .child(
            text(move || tr(snapshot, receive_button_key(&snapshot.get())))
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .text_center()
                .text_size(px(13.12))
                .line_height(px(19.68))
                .font_weight(FontWeight::BOLD)
                .text_color(ACCENT),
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

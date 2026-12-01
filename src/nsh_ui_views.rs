//! NSH 传输工作区的页面视图。

use super::*;

pub(super) fn workspace(ticket: Signal<String>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_8()
        .child(
            view()
                .gap_2()
                .child(text("即时传输").text_sm().text_color(ACCENT))
                .child(
                    text("把文件交给可信的人")
                        .text_4xl()
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    text("选择一个动作，所有传输状态都会在当前工作区中保持可见。")
                        .text_base()
                        .text_color(MUTED),
                ),
        )
        .child(
            view()
                .flex_row()
                .gap_4()
                .child(send_panel(snapshot))
                .child(receive_panel(ticket, snapshot)),
        )
        .child(active_transfers(snapshot))
}

fn send_panel(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_1()
        .gap_4()
        .p_6()
        .rounded_2xl()
        .border_1()
        .border_color(ACCENT)
        .bg(CARD)
        .child(
            text("发送文件")
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text("生成一次性票据，让对方直接接收。")
                .text_sm()
                .text_color(MUTED),
        )
        .child(
            button()
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "choose_send"})))
                .mt_8()
                .py_4()
                .rounded_lg()
                .bg(ACCENT)
                .child(
                    text(move || {
                        if snapshot.with(|value| value.selected_name.is_empty()) {
                            "选择文件或目录"
                        } else {
                            "重新选择文件或目录"
                        }
                    })
                    .text_color(ACCENT_FOREGROUND)
                    .font_weight(FontWeight::SEMIBOLD),
                ),
        )
        .child(
            text(move || {
                let name = snapshot.with(|value| value.selected_name.clone());
                if name.is_empty() {
                    "尚未选择内容".to_owned()
                } else {
                    format!("已选择：{name}")
                }
            })
            .text_xs()
            .text_color(MUTED),
        )
        .child(
            button()
                .disabled(move || snapshot.with(|value| value.selected_name.is_empty()))
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "start_send"})))
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(ACCENT)
                .child(text("开始发送").text_color(ACCENT)),
        )
        .child(
            text(move || {
                let ticket = snapshot.with(|value| value.ticket.clone());
                if ticket.is_empty() {
                    "选择内容后生成接收票据".to_owned()
                } else {
                    format!("接收票据：{ticket}")
                }
            })
            .text_xs()
            .text_color(MUTED),
        )
        .child(
            button()
                .disabled(move || snapshot.with(|value| value.ticket.is_empty()))
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "copy_ticket"})))
                .py_2()
                .child(text("复制票据").text_color(ACCENT)),
        )
        .child(
            text("支持拖放，文件不会经过云端存储")
                .text_xs()
                .text_color(MUTED),
        )
}

fn receive_panel(ticket: Signal<String>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_1()
        .gap_4()
        .p_6()
        .rounded_2xl()
        .border_1()
        .border_color(BORDER)
        .bg(CARD)
        .child(
            text("接收传输")
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text("粘贴票据，确认后选择保存位置。")
                .text_sm()
                .text_color(MUTED),
        )
        .child(text("传输票据").text_sm().font_weight(FontWeight::SEMIBOLD))
        .child(
            input()
                .value(ticket)
                .on_change(move |value: &str| {
                    ticket.set(value.to_owned());
                    host_post(
                        "nsh.action",
                        serde_json::json!({"action": "set_ticket", "value": value}),
                    );
                })
                .placeholder("例如 7g4m-2q8k-…")
                .auto_correct(false)
                .auto_capitalize(AutoCapitalize::None)
                .px_3()
                .py_3()
                .border_1()
                .border_color(INPUT)
                .rounded_lg()
                .text_color(FOREGROUND),
        )
        .child(
            button()
                .disabled(move || ticket.with(|value| value.trim().len() < 8))
                .on_press(|| {
                    host_post("nsh.action", serde_json::json!({"action": "start_receive"}))
                })
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(ACCENT)
                .child(text("开始接收").text_color(ACCENT)),
        )
        .child(
            button()
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "choose_save"})))
                .py_2()
                .child(text("选择保存目录").text_color(ACCENT)),
        )
        .child(
            text(move || {
                let error = snapshot.with(|value| value.error.clone());
                if !error.is_empty() {
                    error
                } else {
                    snapshot.with(|value| value.status.clone())
                }
            })
            .text_xs()
            .text_color(MUTED),
        )
}

fn active_transfers(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_4()
        .child(
            text("活动传输")
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(live_transfer_row(snapshot))
}

fn live_transfer_row(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_4()
        .py_4()
        .border_t_1()
        .border_color(BORDER)
        .child(
            view()
                .w(px(56.0))
                .h(px(56.0))
                .items_center()
                .justify_center()
                .rounded_lg()
                .bg(SELECTED)
                .child(text("LIVE").text_xs()),
        )
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(text(move || {
                    let selected = snapshot.with(|value| value.selected_name.clone());
                    if selected.is_empty() {
                        "等待新的传输".to_owned()
                    } else {
                        selected
                    }
                }))
                .child(
                    text(move || snapshot.with(|value| value.status.clone()))
                        .text_sm()
                        .text_color(MUTED),
                )
                .child(
                    text(move || {
                        let (processed, total) =
                            snapshot.with(|value| (value.processed, value.total));
                        processed
                            .saturating_mul(100)
                            .checked_div(total)
                            .map_or_else(|| "0%".to_owned(), |percentage| format!("{percentage}%"))
                    })
                    .text_xs()
                    .text_color(ACCENT),
                ),
        )
        .child(
            text(move || {
                snapshot.with(|value| {
                    if !value.send_phase.is_empty() {
                        value.send_phase.clone()
                    } else {
                        value.receive_phase.clone()
                    }
                })
            })
            .text_sm()
            .text_color(ACCENT),
        )
        .child(
            button()
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "stop"})))
                .py_2()
                .border_1()
                .border_color(BORDER)
                .child(text("停止").text_color(MUTED)),
        )
}

pub(super) fn activity(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_6()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("活动记录")
                        .text_4xl()
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    button()
                        .on_press(|| {
                            host_post("nsh.action", serde_json::json!({"action": "clear_history"}))
                        })
                        .py_2()
                        .child(text("清除已完成").text_color(ACCENT)),
                ),
        )
        .child(text("最近的传输结果").text_base().text_color(MUTED))
        .child(
            text(move || {
                let entries = snapshot.with(|value| value.recent_history.clone());
                if entries.is_empty() {
                    "暂无已完成传输".to_owned()
                } else {
                    entries.join("\n")
                }
            })
            .text_base()
            .text_color(FOREGROUND),
        )
        .child(
            button()
                .on_press(|| host_post("nsh.action", serde_json::json!({"action": "diagnostics"})))
                .py_2()
                .child(text("查看诊断").text_color(ACCENT)),
        )
        .child(
            text(move || snapshot.with(|value| value.diagnostics.clone()))
                .text_xs()
                .text_color(MUTED),
        )
        .child(
            text(move || snapshot.with(|value| value.latest_history_detail.clone()))
                .text_sm()
                .text_color(MUTED),
        )
}

pub(super) fn settings(
    clipboard: Signal<bool>,
    recovery: Signal<bool>,
    relay: Signal<bool>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .max_w(px(720.0))
        .gap_5()
        .child(
            text("传输设置")
                .text_4xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(setting_row(
            "复制票据到剪贴板",
            clipboard,
            "copy_ticket",
            false,
        ))
        .child(setting_row(
            "保留可恢复缓存",
            recovery,
            "toggle_recovery",
            true,
        ))
        .child(setting_row("允许 Relay 回退", relay, "toggle_relay", true))
        .child(
            text(move || snapshot.with(|value| value.status.clone()))
                .text_sm()
                .text_color(MUTED),
        )
}

fn setting_row(
    label: &'static str,
    value: Signal<bool>,
    action: &'static str,
    toggle: bool,
) -> impl IntoElement {
    button()
        .on_press(move || {
            host_post("nsh.action", serde_json::json!({"action": action}));
            if toggle {
                value.update(|current| *current = !*current);
            }
        })
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .py_4()
        .border_b_1()
        .border_color(BORDER)
        .child(text(label))
        .child(
            text(move || {
                if value.get() {
                    "已启用"
                } else {
                    "已停用"
                }
            })
            .text_sm()
            .text_color(ACCENT),
        )
}

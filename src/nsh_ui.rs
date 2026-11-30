//! NSH 原生传输工作区的首个生产切片。

use nsh_base::{button, input};
use nsh_core::prelude::*;

// 统一工作区颜色，确保 NSH 的明暗外观都沿用产品的深色蓝绿基线。
const BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xf5f8f7, 0x0a1114);
const FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0x14231e, 0xf1f5f6);
const MUTED: AdaptiveColor = AdaptiveColor::rgb(0x60756d, 0x93a4b5);
const BORDER: AdaptiveColor = AdaptiveColor::rgb(0xcddbd5, 0x263a4c);
const CARD: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x101b24);
const INPUT: AdaptiveColor = AdaptiveColor::rgb(0xeaf1ee, 0x172534);
const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x25b98b, 0x7fe3c2);
const ACCENT_FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x0a1114);
const SELECTED: AdaptiveColor = AdaptiveColor::rgb(0xdbece5, 0x182636);

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Workspace,
    Activity,
    Settings,
}

/// 原生工作区根组件。传输引擎仍由 AlterSendmeApp 宿主管理，后续切片通过 host channel 接入事件。
#[component]
pub fn AlterSendmerShell() -> impl IntoElement {
    let screen = signal(Screen::Workspace);
    let appearance = signal(Appearance::Dark);
    let ticket = signal(String::new());
    let message = signal(String::new());
    let selected_count = signal(0_u32);
    let clipboard = signal(true);
    let recovery = signal(true);
    let relay = signal(false);

    view()
        .flex_1()
        .bg(BACKGROUND)
        .text_color(FOREGROUND)
        .child(header(appearance))
        .child(
            view()
                .flex_1()
                .flex_row()
                .min_h(px(0.0))
                .child(sidebar(screen))
                .child(
                    scroll().flex_1().scrollbar(true).child(
                        view()
                            .max_w(px(1120.0))
                            .w_full()
                            .self_center()
                            .p_8()
                            .gap_8()
                            .child(when(
                                move || screen.get() == Screen::Workspace,
                                move || workspace(ticket, message, selected_count),
                            ))
                            .child(when(move || screen.get() == Screen::Activity, activity))
                            .child(when(
                                move || screen.get() == Screen::Settings,
                                move || settings(clipboard, recovery, relay),
                            )),
                    ),
                ),
        )
}

fn header(appearance: Signal<Appearance>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .px_8()
        .py_5()
        .border_b_1()
        .border_color(BORDER)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .size(px(38.0))
                        .items_center()
                        .justify_center()
                        .rounded_lg()
                        .bg(ACCENT)
                        .child(text("A").text_color(ACCENT_FOREGROUND).text_xl()),
                )
                .child(
                    view()
                        .gap_1()
                        .child(
                            text("AlterSendmer")
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_lg(),
                        )
                        .child(text("原生传输工作区").text_sm().text_color(MUTED)),
                ),
        )
        .child(
            button()
                .accessibility_label("切换外观")
                .on_press(move || {
                    let next = match appearance.get() {
                        Appearance::Dark => Appearance::Light,
                        Appearance::Light | Appearance::System => Appearance::Dark,
                    };
                    set_color_scheme(next);
                    appearance.set(next);
                })
                .px_3()
                .py_2()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .child(
                    text(move || match appearance.get() {
                        Appearance::Dark => "☾",
                        Appearance::Light | Appearance::System => "☀",
                    })
                    .text_color(ACCENT),
                ),
        )
}

fn sidebar(screen: Signal<Screen>) -> impl IntoElement {
    view()
        .w(px(230.0))
        .flex_shrink_0()
        .flex_col()
        .gap_6()
        .p_5()
        .border_r_1()
        .border_color(BORDER)
        .child(text("工作区").text_sm().text_color(MUTED))
        .child(
            view()
                .gap_2()
                .child(nav_button("传输工作区", Screen::Workspace, screen))
                .child(nav_button("活动记录", Screen::Activity, screen)),
        )
        .child(
            view()
                .flex_1()
                .flex_col()
                .justify_end()
                .gap_2()
                .child(text("配置").text_sm().text_color(MUTED))
                .child(nav_button("传输设置", Screen::Settings, screen))
                .child(
                    view()
                        .mt_4()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(BORDER)
                        .child(
                            text("票据只在可信渠道中分享。拿到票据的人可以请求文件。")
                                .text_xs()
                                .text_color(MUTED),
                        ),
                ),
        )
}

fn nav_button(label: &'static str, target: Screen, screen: Signal<Screen>) -> impl IntoElement {
    button()
        .selected(move || screen.get() == target)
        .selected_style(|s| s.bg(SELECTED))
        .on_press(move || screen.set(target))
        .items_center()
        .justify_start()
        .w_full()
        .px_3()
        .py_3()
        .rounded_lg()
        .child(text(label).text_color(FOREGROUND))
}

fn workspace(
    ticket: Signal<String>,
    message: Signal<String>,
    selected_count: Signal<u32>,
) -> impl IntoElement {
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
                .child(send_panel(selected_count))
                .child(receive_panel(ticket, message)),
        )
        .child(active_transfers())
}

fn send_panel(selected_count: Signal<u32>) -> impl IntoElement {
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
                .on_press(move || selected_count.update(|count| *count += 1))
                .mt_8()
                .py_4()
                .rounded_lg()
                .bg(ACCENT)
                .child(
                    text(move || format!("选择文件或目录 · {} 个项目", selected_count.get()))
                        .text_color(ACCENT_FOREGROUND)
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        )
        .child(
            text("支持拖放，文件不会经过云端存储")
                .text_xs()
                .text_color(MUTED),
        )
}

fn receive_panel(ticket: Signal<String>, message: Signal<String>) -> impl IntoElement {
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
                .on_change(move |value: &str| ticket.set(value.to_owned()))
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
                .on_press(move || message.set("票据已校验，接收任务已加入活动列表。".to_owned()))
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(ACCENT)
                .child(text("开始接收").text_color(ACCENT)),
        )
        .child(text(move || message.get()).text_xs().text_color(MUTED))
}

fn active_transfers() -> impl IntoElement {
    view()
        .gap_4()
        .child(
            text("活动传输")
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(transfer_row(
            "design-kit.zip",
            "发送给 Lin · 1.8 GB",
            "68%",
            "传输中",
        ))
        .child(transfer_row(
            "camera-roll / 24 files",
            "接收自 Zane · 428 MB",
            "32%",
            "恢复中",
        ))
}

fn transfer_row(
    name: &'static str,
    detail: &'static str,
    progress: &'static str,
    state: &'static str,
) -> impl IntoElement {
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
                .child(text("FILE").text_xs()),
        )
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(text(name).font_weight(FontWeight::SEMIBOLD))
                .child(text(detail).text_sm().text_color(MUTED))
                .child(text(progress).text_xs().text_color(ACCENT)),
        )
        .child(text(state).text_sm().text_color(ACCENT))
}

fn activity() -> impl IntoElement {
    view()
        .gap_6()
        .child(
            text("活动记录")
                .text_4xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(text("最近的传输结果").text_base().text_color(MUTED))
        .child(transfer_row("report.pdf", "发送 · 12.4 MB", "完成", "完成"))
        .child(transfer_row("archive.tar", "接收 · 2.1 GB", "完成", "完成"))
}

fn settings(
    clipboard: Signal<bool>,
    recovery: Signal<bool>,
    relay: Signal<bool>,
) -> impl IntoElement {
    view()
        .max_w(px(720.0))
        .gap_5()
        .child(
            text("传输设置")
                .text_4xl()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(setting_row("复制票据到剪贴板", clipboard))
        .child(setting_row("保留可恢复缓存", recovery))
        .child(setting_row("允许 Relay 回退", relay))
}

fn setting_row(label: &'static str, value: Signal<bool>) -> impl IntoElement {
    button()
        .on_press(move || value.update(|current| *current = !*current))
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

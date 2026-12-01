//! NSH 原生传输工作区的首个生产切片。

use crate::nsh_bridge::NshSnapshot;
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

/// 原生工作区根组件。传输引擎由 AlterSendmeApp 宿主管理，页面通过 host channel 发送动作并接收快照。
#[component]
pub fn AlterSendmerShell() -> impl IntoElement {
    let screen = signal(Screen::Workspace);
    let appearance = signal(Appearance::Dark);
    let workspace_scroll = element_ref();
    let ticket = signal(String::new());
    let snapshot = signal(NshSnapshot::default());
    let clipboard = signal(true);
    let recovery = signal(true);
    let relay = signal(false);
    let ticket_signal = ticket;
    let snapshot_signal = snapshot;
    let recovery_signal = recovery;
    let relay_signal = relay;
    on_host_event("nsh.state", move |value| {
        if let Ok(next) = serde_json::from_value::<NshSnapshot>(value.clone()) {
            if ticket_signal.get().is_empty() && !next.ticket.is_empty() {
                ticket_signal.set(next.ticket.clone());
            }
            recovery_signal.set(next.cache_enabled);
            relay_signal.set(next.relay_enabled);
            snapshot_signal.set(next);
        }
    });

    view()
        .flex_1()
        .bg(BACKGROUND)
        .text_color(FOREGROUND)
        .child(header(appearance, screen, workspace_scroll))
        .child(
            view()
                .flex_1()
                .flex_row()
                .min_h(px(0.0))
                .child(sidebar(screen))
                .child(
                    scroll()
                        .element_ref(&workspace_scroll)
                        .flex_1()
                        .scrollbar(true)
                        .child(
                            view()
                                .max_w(px(1120.0))
                                .w_full()
                                .self_center()
                                .p_8()
                                .gap_8()
                                .child(when(
                                    move || screen.get() == Screen::Workspace,
                                    move || workspace(ticket, snapshot),
                                ))
                                .child(when(
                                    move || screen.get() == Screen::Activity,
                                    move || activity(snapshot),
                                ))
                                .child(when(
                                    move || screen.get() == Screen::Settings,
                                    move || settings(clipboard, recovery, relay, snapshot),
                                )),
                        ),
                ),
        )
}

fn header(
    appearance: Signal<Appearance>,
    screen: Signal<Screen>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .px_8()
        .py_5()
        .border_b_1()
        .border_color(BORDER)
        .child(
            button()
                .accessibility_label("返回传输工作区顶部")
                .on_press(move || {
                    screen.set(Screen::Workspace);
                    workspace_scroll.scroll_to_offset(px(0.0), true);
                })
                .p_0()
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
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(view().size(px(8.0)).rounded_full().bg(ACCENT))
                        .child(text("本机已就绪").text_sm().text_color(MUTED)),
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
                .child(
                    button()
                        .accessibility_label("打开本机菜单")
                        .size(px(38.0))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(ACCENT)
                        .child(text("BL").text_color(ACCENT_FOREGROUND).text_sm()),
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

#[path = "nsh_ui_views.rs"]
mod views;
use views::{activity, settings, workspace};

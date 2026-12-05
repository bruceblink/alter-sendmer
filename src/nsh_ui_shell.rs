//! Prototype shell geometry with native navigation and host-backed appearance.

use super::*;

pub(super) fn header(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    viewport: Memo<f32>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .test_id("topbar")
        .flex_row()
        .items_center()
        .justify_between()
        .h(px(76.0))
        .flex_shrink_0()
        .px(move || px((viewport.get() * 0.04).clamp(20.0, 64.0)))
        .border_b_1()
        .border_color(BORDER)
        .bg(move || BACKGROUND.opacity(if dark() { 0.78 } else { 0.80 }))
        .backdrop_blur(px(20.0))
        .child(
            button()
                .test_id("workspace-home")
                .accessibility_label("AlterSendmer")
                .on_press(move || navigate(screen, Screen::Workspace, workspace_scroll))
                .flex_row()
                .items_center()
                .gap(px(11.2))
                .focus_visible(|s| s.bg(SELECTED))
                .child(
                    view()
                        .size(px(32.0))
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(ACCENT)
                        .rounded(px(11.2))
                        .child(
                            text("A")
                                .font_family(MONO_FONT)
                                .text_size(px(16.0))
                                .line_height(px(16.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(ACCENT),
                        ),
                )
                .child(
                    view()
                        .child(
                            text("AlterSendmer")
                                .text_size(px(15.2))
                                .line_height(px(22.8))
                                .letter_spacing(px(-0.228))
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(
                            text(move || tr(snapshot, "workspace.nativeWorkspace"))
                                .mt(px(1.6))
                                .text_size(px(10.88))
                                .line_height(px(16.32))
                                .text_color(MUTED),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .child(local_state(snapshot))
                .child(theme_button(snapshot))
                .child(
                    button()
                        .test_id("workspace-menu")
                        .accessibility_label(move || Some(tr(snapshot, "preferences.title").into()))
                        .on_press(move || navigate(screen, Screen::Settings, workspace_scroll))
                        .size(px(37.6))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(ACCENT)
                        .focus_visible(|s| s.border_2().border_color(FOREGROUND))
                        .child(
                            text("BL")
                                .text_size(px(10.88))
                                .font_weight(FontWeight(750))
                                .text_color(ACCENT_FOREGROUND),
                        ),
                ),
        )
}

fn local_state(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(status_dot())
        .child(
            text(move || {
                let key = snapshot.with(|s| {
                    if !s.error.is_empty() {
                        "state.failed"
                    } else if s.busy {
                        "state.active"
                    } else {
                        "workspace.localReady"
                    }
                });
                tr(snapshot, key)
            })
            .test_id("local-status")
            .text_size(px(12.16))
            .line_height(px(18.24))
            .text_color(MUTED),
        )
}

fn theme_button(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    button()
        .test_id("theme-toggle")
        .accessibility_label(move || Some(tr(snapshot, "theme.label").into()))
        .on_press(move || {
            let next = if dark() { "light" } else { "dark" };
            post("set_theme", Some(next));
        })
        .size(px(37.6))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .border_1()
        .border_color(BORDER)
        .bg(CARD)
        .focus_visible(|s| s.border_color(ACCENT))
        .child(
            text(move || if dark() { "☾" } else { "☀" })
                .text_size(px(16.8))
                .text_color(ACCENT),
        )
}

pub(super) fn sidebar(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    viewport: Memo<f32>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .test_id("workspace-navigation")
        .flex_shrink_0()
        .border_color(BORDER)
        .style_with(move |s| {
            if viewport.get() <= 900.0 {
                s.flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .w_full()
                    .py(px(11.2))
                    .px(px(20.0))
                    .border_b_1()
            } else {
                s.flex_col()
                    .w(px(230.0))
                    .h_full()
                    .pt(px(35.2))
                    .pl(px(18.4))
                    .pr(px(33.4))
                    .pb(px(22.4))
                    .border_r_1()
            }
        })
        .child(
            view()
                .min_w(px(0.0))
                .style_when(move || viewport.get() <= 900.0, |s| s.flex_auto())
                .child(when(
                    move || viewport.get() > 900.0,
                    move || eyebrow(snapshot, "workspace.navGroup", false),
                ))
                .child(
                    view()
                        .min_w(px(0.0))
                        .gap(px(4.0))
                        .style_with(move |s| {
                            if viewport.get() <= 900.0 {
                                s.flex_row()
                            } else {
                                s.mt(px(13.6))
                            }
                        })
                        .child(nav_button(
                            snapshot,
                            screen,
                            viewport,
                            workspace_scroll,
                            ("workspace.title", "nav-workspace", "↗", Screen::Workspace),
                        ))
                        .child(nav_button(
                            snapshot,
                            screen,
                            viewport,
                            workspace_scroll,
                            ("history.title", "nav-history", "≋", Screen::Activity),
                        )),
                ),
        )
        .child(when(
            move || viewport.get() > 900.0,
            move || view().flex_1(),
        ))
        .child(
            view()
                .min_w(px(0.0))
                .style_when(move || viewport.get() <= 900.0, |s| s.flex_shrink(1.0))
                .child(when(
                    move || viewport.get() > 900.0,
                    move || eyebrow(snapshot, "workspace.configGroup", false),
                ))
                .child(
                    view()
                        .min_w(px(0.0))
                        .style_when(move || viewport.get() > 900.0, |s| s.mt(px(13.6)))
                        .child(nav_button(
                            snapshot,
                            screen,
                            viewport,
                            workspace_scroll,
                            ("preferences.title", "nav-settings", "⚙", Screen::Settings),
                        )),
                )
                .child(when(
                    move || viewport.get() > 900.0,
                    move || trust_note(snapshot),
                )),
        )
}

fn nav_button(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    viewport: Memo<f32>,
    workspace_scroll: ElementRef,
    (key, id, symbol, target): (&'static str, &'static str, &'static str, Screen),
) -> impl IntoElement {
    let symbol_text = text(symbol);
    #[cfg(windows)]
    let symbol_text = if matches!(symbol, "↗" | "≋") {
        symbol_text.font_family(move || windows_symbol_font(snapshot, symbol))
    } else {
        symbol_text
    };
    button()
        .test_id(id)
        .accessibility_label(move || Some(tr(snapshot, key).into()))
        .selected(move || screen.get() == target)
        .selected_style(|s| s.bg(SELECTED))
        .on_press(move || navigate(screen, target, workspace_scroll))
        .flex_row()
        .min_w(px(0.0))
        .flex_shrink(1.0)
        .items_center()
        .justify_start()
        .gap(px(11.2))
        .min_h(move || px(if viewport.get() <= 900.0 { 40.0 } else { 44.0 }))
        .px(px(12.0))
        .rounded(px(10.4))
        .style_with(move |s| {
            if screen.get() == target {
                s.shadow([BoxShadow {
                    offset_x: px(2.0),
                    offset_y: px(0.0),
                    blur: px(0.0),
                    spread: px(0.0),
                    color: color(ACCENT).into(),
                    inset: true,
                }])
            } else {
                s
            }
        })
        .hover(|s| s.bg(SELECTED))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_color(ACCENT)
                .outline_offset(px(3.0))
                .bg(SELECTED)
        })
        .child(
            symbol_text
                .w(px(20.0))
                .flex_shrink_0()
                .text_center()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(ACCENT),
        )
        .child(
            // 侧栏保留固定宽度，较长的翻译可换行，按钮随文字增高。
            text(move || tr(snapshot, key))
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .text_size(px(16.0))
                .line_height(px(24.0))
                .text_color(move || {
                    if screen.get() == target {
                        FOREGROUND
                    } else {
                        MUTED
                    }
                }),
        )
        .child(when(
            move || {
                target == Screen::Activity
                    && viewport.get() > 900.0
                    && snapshot.with(|s| !s.history_entries.is_empty())
            },
            move || {
                text(move || snapshot.with(|s| s.history_entries.len().to_string()))
                    .ml(auto())
                    .min_w(px(22.4))
                    .px(px(5.6))
                    .py(px(1.92))
                    .rounded_full()
                    .bg(SOFT)
                    .text_size(px(11.2))
                    .text_color(MUTED)
            },
        ))
}

fn trust_note(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .flex_row()
        .items_start()
        .gap(px(8.8))
        .mt(px(32.0))
        .p(px(12.8))
        .rounded(px(11.2))
        .border_1()
        .border_color(BORDER)
        .bg(AdaptiveColor::rgb(0x182230, 0x182230).opacity(0.46))
        .child(
            view()
                .size(px(16.0))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .border_color(MUTED)
                .items_center()
                .justify_center()
                .child(
                    text("i")
                        .font_family("monospace")
                        .text_size(px(10.24))
                        .line_height(px(10.24))
                        .font_weight(FontWeight::BOLD)
                        .text_color(MUTED),
                ),
        )
        .child(
            text(move || tr(snapshot, "workspace.trustNotice"))
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(11.04))
                .line_height(px(16.0))
                .text_color(MUTED),
        )
}

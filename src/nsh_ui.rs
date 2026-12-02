//! Native transfer workspace. The desktop host owns every transfer and preference.

use crate::locale::Locale;
use crate::nsh_bridge::{NshHistorySnapshot, NshSnapshot, NshTransferSnapshot};
use nsh_base::{button, input};
use nsh_core::prelude::*;

const BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xf5f8f7, 0x0a1114);
const FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0x14231e, 0xf1f5f6);
const MUTED: AdaptiveColor = AdaptiveColor::rgb(0x52675e, 0xa6b8c9);
const BORDER: AdaptiveColor = AdaptiveColor::rgb(0xcddbd5, 0x334b5f);
const CARD: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x101b24);
const INPUT: AdaptiveColor = AdaptiveColor::rgb(0xeaf1ee, 0x172534);
const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x087f60, 0x7fe3c2);
const ACCENT_FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x0a1114);
const SELECTED: AdaptiveColor = AdaptiveColor::rgb(0xdbece5, 0x182636);
const ERROR: AdaptiveColor = AdaptiveColor::rgb(0xb42318, 0xffa99f);

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Workspace,
    Activity,
    Settings,
}

#[path = "nsh_ui_helpers.rs"]
mod helpers;
use helpers::*;
#[path = "nsh_ui_activity.rs"]
mod activity;
#[path = "nsh_ui_settings.rs"]
mod settings;
#[path = "nsh_ui_views.rs"]
mod views;

/// The component mounts once. Host acknowledgements reconcile local input drafts.
#[component]
pub fn AlterSendmerShell() -> impl IntoElement {
    let screen = signal(Screen::Workspace);
    let snapshot = signal(NshSnapshot::default());
    let ticket = signal(InputDraft::default());
    let upload = signal(InputDraft::default());
    let workspace_scroll = element_ref();
    on_host_event("nsh.state", move |value| {
        if let Ok(next) = serde_json::from_value::<NshSnapshot>(value.clone()) {
            ticket.update(|draft| draft.acknowledge(&next.receive_ticket, next.last_request_id));
            upload.update(|draft| draft.acknowledge(&next.upload_rate_input, next.last_request_id));
            if snapshot.with(|previous| previous.theme != next.theme) {
                set_color_scheme(match next.theme.as_str() {
                    "light" => Appearance::Light,
                    "dark" => Appearance::Dark,
                    _ => Appearance::System,
                });
            }
            snapshot.set(next);
        }
    });
    post("request_state", None);
    view()
        .flex_1()
        .min_h(px(0.0))
        .bg(BACKGROUND)
        .text_color(FOREGROUND)
        .child(header(snapshot, screen, workspace_scroll))
        .child(
            view()
                .flex_1()
                .flex_row()
                .min_h(px(0.0))
                .child(sidebar(snapshot, screen, workspace_scroll))
                .child(
                    scroll()
                        .element_ref(&workspace_scroll)
                        .test_id("workspace-scroll")
                        .flex_1()
                        .min_w(px(0.0))
                        .scrollbar(true)
                        .child(
                            view()
                                .max_w(px(960.0))
                                .w_full()
                                .min_w(px(0.0))
                                .self_center()
                                .p_5()
                                .gap_5()
                                .child(feedback(snapshot))
                                .child(when(
                                    move || screen.get() == Screen::Workspace,
                                    move || views::workspace(ticket, snapshot),
                                ))
                                .child(when(
                                    move || screen.get() == Screen::Activity,
                                    move || activity::activity(snapshot),
                                ))
                                .child(when(
                                    move || screen.get() == Screen::Settings,
                                    move || settings::settings(upload, snapshot),
                                )),
                        ),
                ),
        )
}

fn header(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .px_5()
        .py_4()
        .border_b_1()
        .border_color(BORDER)
        .child(
            button()
                .test_id("workspace-home")
                .accessibility_label("AlterSendmer")
                .on_press(move || {
                    screen.set(Screen::Workspace);
                    workspace_scroll.scroll_to_offset(px(0.0), false);
                })
                .focus_visible(|style| style.bg(SELECTED))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            view()
                                .size(px(36.0))
                                .items_center()
                                .justify_center()
                                .rounded_lg()
                                .bg(ACCENT)
                                .child(text("A").text_color(ACCENT_FOREGROUND).text_xl()),
                        )
                        .child(
                            text("AlterSendmer")
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_lg(),
                        ),
                ),
        )
        .child(
            button()
                .test_id("theme-toggle")
                .accessibility_label(move || Some(tr(snapshot, "theme.label").into()))
                .on_press(move || {
                    let next = snapshot.with(|state| {
                        if state.theme == "light" {
                            "dark"
                        } else {
                            "light"
                        }
                    });
                    post("set_theme", Some(next));
                })
                .px_3()
                .py_2()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .focus_visible(|style| style.bg(SELECTED).border_color(ACCENT))
                .child(
                    text(move || {
                        let key = snapshot.with(|state| match state.theme.as_str() {
                            "dark" => "theme.dark",
                            "light" => "theme.light",
                            _ => "theme.system",
                        });
                        format!("{}: {}", tr(snapshot, "theme.label"), tr(snapshot, key))
                    })
                    .text_sm(),
                ),
        )
}

fn sidebar(
    snapshot: Signal<NshSnapshot>,
    screen: Signal<Screen>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    view()
        .w(px(164.0))
        .flex_shrink_0()
        .flex_col()
        .gap_3()
        .p_3()
        .border_r_1()
        .border_color(BORDER)
        .child(nav_button(
            "workspace.title",
            "nav-workspace",
            Screen::Workspace,
            screen,
            snapshot,
            workspace_scroll,
        ))
        .child(nav_button(
            "history.title",
            "nav-history",
            Screen::Activity,
            screen,
            snapshot,
            workspace_scroll,
        ))
        .child(nav_button(
            "preferences.title",
            "nav-settings",
            Screen::Settings,
            screen,
            snapshot,
            workspace_scroll,
        ))
        .child(view().flex_1())
        .child(
            text(move || tr(snapshot, "workspace.trustNotice"))
                .text_xs()
                .text_color(MUTED),
        )
}

fn nav_button(
    key: &'static str,
    id: &'static str,
    target: Screen,
    screen: Signal<Screen>,
    snapshot: Signal<NshSnapshot>,
    workspace_scroll: ElementRef,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(move || Some(tr(snapshot, key).into()))
        .selected(move || screen.get() == target)
        .selected_style(|style| style.bg(SELECTED))
        .on_press(move || {
            screen.set(target);
            workspace_scroll.scroll_to_offset(px(0.0), false);
        })
        .justify_start()
        .w_full()
        .px_3()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(BACKGROUND)
        .focus_visible(|style| style.border_color(ACCENT))
        .child(
            text(move || tr(snapshot, key))
                .text_sm()
                .text_color(FOREGROUND),
        )
}

fn feedback(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            text(move || snapshot.with(|state| state.status.clone()))
                .test_id("workspace-status")
                .text_sm()
                .text_color(MUTED),
        )
        .child(when(
            move || snapshot.with(|state| !state.error.is_empty()),
            move || {
                view()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(ERROR)
                    .child(
                        text(move || snapshot.with(|state| state.error.clone()))
                            .test_id("workspace-error")
                            .text_sm()
                            .text_color(ERROR)
                            .selectable(true),
                    )
            },
        ))
}

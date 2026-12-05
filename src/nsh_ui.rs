//! Native transfer workspace. The desktop host owns every transfer and preference.

use crate::locale::Locale;
use crate::nsh_bridge::{NshHistorySnapshot, NshSnapshot, NshTransferSnapshot};
use nsh_base::{button, input};
use nsh_core::LineHeight;
use nsh_core::prelude::*;

// Color and geometry tokens follow prototypes/native-transfer-workspace/styles.css.
const BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xf2f7f5, 0x0d1117);
const FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0x13221e, 0xeef4f8);
const MUTED: AdaptiveColor = AdaptiveColor::rgb(0x5c716a, 0x93a4b4);
const QUIET: AdaptiveColor = AdaptiveColor::rgb(0x7f938b, 0x6d7f8f);
const BORDER: AdaptiveColor = AdaptiveColor::rgb(0xc9d8d0, 0x283646);
const CARD: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x121923);
const INPUT: AdaptiveColor = AdaptiveColor::rgb(0xedf4f1, 0x182230);
const SOFT: AdaptiveColor = AdaptiveColor::rgb(0xdce9e3, 0x202d3c);
const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x087b56, 0x83e2bf);
const ACCENT_STRONG: AdaptiveColor = AdaptiveColor::rgb(0x119968, 0x37c893);
const ACCENT_FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x06231b);
const DECORATIVE_ACCENT: AdaptiveColor = AdaptiveColor::rgb(0x83e2bf, 0x83e2bf);
const SELECTED: AdaptiveColor = INPUT;
const ERROR: AdaptiveColor = AdaptiveColor::rgb(0xb42318, 0xf08e8e);
const UI_FONT: &str = r#"Inter, "SF Pro Display", "PingFang SC", "Noto Sans CJK SC", sans-serif"#;
const MONO_FONT: &str = r#""IBM Plex Mono", monospace"#;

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
#[path = "nsh_ui_shell.rs"]
mod shell;
#[path = "nsh_ui_transfers.rs"]
mod transfers;
#[path = "nsh_ui_views.rs"]
mod views;

/// The component mounts once. Host acknowledgements reconcile local input drafts.
#[component]
pub fn AlterSendmerShell() -> impl IntoElement {
    let screen = signal(Screen::Workspace);
    let snapshot = signal(NshSnapshot::default());
    let ticket = signal(InputDraft::default());
    let upload = signal(InputDraft::default());
    let viewport = computed(|| window().width.0.max(1.0));
    let selected_history = signal(None::<String>);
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
        // 工作区通过独立的无障碍分组提供边界，内部控件仍可单独访问。
        .test_id("app-shell")
        .role(AccessibilityRole::Group)
        .flex_1()
        .min_h(px(0.0))
        .bg(BACKGROUND)
        .inline_style(workspace_background)
        .font_family(move || workspace_font(snapshot))
        .text_size(px(16.0))
        .line_height(LineHeight::Multiple(1.5))
        .text_color(FOREGROUND)
        .child(shell::header(snapshot, screen, viewport, workspace_scroll))
        .child(
            view()
                .flex_1()
                .flex_row()
                .style_when(move || viewport.get() <= 900.0, |s| s.flex_col())
                .min_h(px(0.0))
                .child(shell::sidebar(snapshot, screen, viewport, workspace_scroll))
                .child(
                    scroll()
                        .element_ref(&workspace_scroll)
                        .test_id("workspace-scroll")
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(0.0))
                        .scrollbar(true)
                        .child(
                            view()
                                .w_full()
                                .min_w(px(0.0))
                                .pl(move || px((viewport.get() * 0.05).clamp(20.0, 91.2)))
                                .pr(move || px((viewport.get() * 0.05).clamp(20.0, 91.2) + 15.0))
                                .pt(move || {
                                    px(if viewport.get() <= 900.0 {
                                        38.4
                                    } else {
                                        (viewport.get() * 0.05).clamp(32.0, 83.2)
                                    })
                                })
                                .pb(px(64.0))
                                .child(
                                    view()
                                        .max_w(px(1110.0))
                                        .w_full()
                                        .min_w(px(0.0))
                                        .self_center()
                                        .child(when(
                                            move || screen.get() == Screen::Workspace,
                                            move || {
                                                views::workspace(
                                                    ticket,
                                                    snapshot,
                                                    viewport,
                                                    screen,
                                                    selected_history,
                                                    workspace_scroll,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || screen.get() == Screen::Activity,
                                            move || {
                                                activity::activity(
                                                    snapshot,
                                                    viewport,
                                                    selected_history,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || screen.get() == Screen::Settings,
                                            move || settings::settings(upload, snapshot, viewport),
                                        ))
                                        .child(feedback(snapshot)),
                                ),
                        ),
                ),
        )
}

fn feedback(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    let show_status = computed(move || {
        snapshot.with(|state| {
            !state.status.is_empty() && state.status != tr(snapshot, "preferences.saved")
        })
    });
    when(
        move || show_status.get() || snapshot.with(|state| !state.error.is_empty()),
        move || {
            view()
                .gap_2()
                .mt(px(20.0))
                .child(when(
                    move || show_status.get(),
                    move || {
                        text(move || snapshot.with(|state| state.status.clone()))
                            .test_id("workspace-status")
                            .text_size(px(12.0))
                            .text_color(MUTED)
                    },
                ))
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
        },
    )
}

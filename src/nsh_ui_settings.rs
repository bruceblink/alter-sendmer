//! Host-backed transfer preferences, language, appearance and update controls.

use super::*;
use crate::nsh_bridge::NshSettingSnapshot;
use nsh_base::{SelectItem, SelectValue, select, switch};

const POPUP_CLASS: &str = "rounded-lg border border-slate-400 bg-white dark:bg-slate-900";
const ITEM_CLASS: &str = "px-3 py-3 text-sm text-slate-900 dark:text-slate-100 focus:bg-emerald-100 dark:focus:bg-slate-700 selected:bg-emerald-100 dark:selected:bg-slate-700";

pub(super) fn settings(
    upload: Signal<InputDraft>,
    snapshot: Signal<NshSnapshot>,
    viewport: Memo<f32>,
) -> impl IntoElement {
    let expanded = signal(false);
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
                    "workspace.settingsEyebrow",
                    "preferences.title",
                    "workspace.settingsIntro",
                ))
                .child(transport_badge(snapshot, "workspace.localConfig")),
        )
        .child(
            view()
                .max_w(px(680.0))
                .w_full()
                .child(
                    text(move || tr(snapshot, "workspace.preferenceGroup"))
                        .mb(px(16.0))
                        .px(px(2.0))
                        .text_size(px(13.12))
                        .line_height(px(19.68))
                        .h(move || px(19.68 * font_scale()))
                        .number_of_lines(1)
                        .font_weight(FontWeight::BOLD),
                )
                .child(each(
                    move || {
                        snapshot.with(|s| {
                            ["set_auto_copy", "set_recovery", "set_relay"]
                                .into_iter()
                                .filter_map(|action| {
                                    s.settings
                                        .iter()
                                        .find(|entry| entry.action == action)
                                        .cloned()
                                })
                                .collect::<Vec<_>>()
                        })
                    },
                    |setting| setting.action.clone(),
                    move |setting, _| setting_row(setting, snapshot),
                ))
                .child(settings_footer(snapshot, expanded))
                .child(when(
                    move || expanded.get(),
                    move || {
                        view()
                            .child(advanced_settings(upload, snapshot))
                            .child(view().mt(px(40.0)).child(appearance_settings(snapshot)))
                            .child(
                                view()
                                    .mt(px(40.0))
                                    .child(super::activity::diagnostics(snapshot)),
                            )
                            .child(view().mt(px(24.0)).child(update_settings(snapshot)))
                    },
                )),
        )
}

fn settings_footer(snapshot: Signal<NshSnapshot>, expanded: Signal<bool>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .mt(px(28.8))
        .child(
            button()
                .test_id("settings-more")
                .accessibility_label(move || {
                    Some(tr(snapshot, "workspace.advancedSettings").into())
                })
                .selected(expanded)
                .on_press(move || expanded.update(|value| *value = !*value))
                .min_h(px(44.0))
                .justify_center()
                .focus_visible(|s| s.bg(SELECTED))
                .child(
                    text(move || tr(snapshot, "workspace.advancedSettings"))
                        .text_size(px(12.0))
                        .text_color(ACCENT),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_4()
                .child(when(
                    move || snapshot.with(|s| s.status == tr(snapshot, "preferences.saved")),
                    move || {
                        text(move || tr(snapshot, "preferences.saved"))
                            .test_id("settings-save-status")
                            .text_size(px(11.52))
                            .text_color(ACCENT)
                    },
                ))
                .child(
                    button()
                        .test_id("save_preferences")
                        .accessibility_label(move || Some(tr(snapshot, "preferences.save").into()))
                        .disabled(move || snapshot.with(|s| s.busy))
                        .on_press(move || {
                            if !snapshot.with(|s| s.busy) {
                                post("save_preferences", None);
                            }
                        })
                        .min_h(px(44.0))
                        .items_center()
                        .justify_center()
                        .px(px(16.0))
                        .rounded(px(10.4))
                        .border_1()
                        .border_color(ACCENT)
                        .bg(ACCENT)
                        .disabled_style(|s| s.opacity(0.45))
                        .focus_visible(|s| s.border_color(FOREGROUND))
                        .child(
                            text(move || tr(snapshot, "preferences.save"))
                                .text_size(px(13.12))
                                .font_weight(FontWeight::BOLD)
                                .text_color(ACCENT_FOREGROUND),
                        ),
                ),
        )
}

fn advanced_settings(
    upload: Signal<InputDraft>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .test_id("advanced-settings")
        .mt_4()
        .child(each(
            move || {
                snapshot.with(|s| {
                    s.settings
                        .iter()
                        .filter(|entry| {
                            !matches!(
                                entry.action.as_str(),
                                "set_auto_copy" | "set_recovery" | "set_relay"
                            )
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
            },
            |setting| setting.action.clone(),
            move |setting, _| setting_row(setting, snapshot),
        ))
        .child(upload_setting(upload, snapshot))
        .child(action_button(
            snapshot,
            "preferences.pruneCache",
            "prune_cache",
            move || snapshot.with(|s| s.busy || s.cache_maintenance_running),
        ))
}

fn appearance_settings(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .min_h(px(76.0))
                .py(px(12.8))
                .border_b_1()
                .border_color(BORDER)
                .child(
                    text(move || tr(snapshot, "language.label"))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.6))
                        .font_weight(FontWeight::BOLD),
                )
                .child(view().w(px(220.0)).child(language_select(snapshot))),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .min_h(px(76.0))
                .py(px(12.8))
                .border_b_1()
                .border_color(BORDER)
                .child(
                    text(move || tr(snapshot, "theme.label"))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.6))
                        .font_weight(FontWeight::BOLD),
                )
                .child(view().w(px(220.0)).child(theme_select(snapshot))),
        )
}

fn language_select(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    select().test_id("language-select")
        .accessibility_label(move || Some(tr(snapshot, "language.select").into()))
        .items(Locale::all().iter().map(|locale| SelectItem::new(locale.code(), locale.label())).collect::<Vec<_>>())
        .value(move || SelectValue::from(snapshot.with(|s| s.locale.clone())))
        .disabled(move || snapshot.with(|s| s.busy))
        .on_change(move |value: &Option<SharedString>| {
            if snapshot.with(|s| s.busy) { return; }
            if let Some(value) = value { post("set_locale", Some(value.as_ref())); }
        })
        .searchable(true)
        .search_placeholder(move || Some(tr(snapshot, "language.select").into()))
        .search_accessibility_label(move || Some(tr(snapshot, "language.select").into()))
        .search_test_id("language-search")
        .popup_class(POPUP_CLASS).item_class(ITEM_CLASS)
        .list_class("max-h-72")
        .search_class("m-2 p-2 border border-slate-400 rounded text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-900")
        .trigger(view().w_full().min_h(px(44.0)).px_3().py_3().rounded_lg()
            .border_1().border_color(BORDER).bg(INPUT)
            .focus_visible(|style| style.border_color(ACCENT))
            .child(text(move || snapshot.with(|s| locale_for(&s.locale).label())).text_size(px(13.12)).text_color(FOREGROUND)))
}

fn theme_select(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    select()
        .test_id("theme-select")
        .accessibility_label(move || Some(tr(snapshot, "theme.label").into()))
        .items(move || {
            ["system", "dark", "light"]
                .map(|value| {
                    let key = match value {
                        "dark" => "theme.dark",
                        "light" => "theme.light",
                        _ => "theme.system",
                    };
                    SelectItem::new(value, tr(snapshot, key))
                })
                .to_vec()
        })
        .value(move || SelectValue::from(snapshot.with(|s| s.theme.clone())))
        .on_change(move |value: &Option<SharedString>| {
            if let Some(value) = value {
                post("set_theme", Some(value.as_ref()));
            }
        })
        .popup_class(POPUP_CLASS)
        .item_class(ITEM_CLASS)
        .trigger(
            view()
                .w_full()
                .min_h(px(44.0))
                .px_3()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .bg(INPUT)
                .focus_visible(|style| style.border_color(ACCENT))
                .child(
                    text(move || {
                        let key = snapshot.with(|s| match s.theme.as_str() {
                            "dark" => "theme.dark",
                            "light" => "theme.light",
                            _ => "theme.system",
                        });
                        tr(snapshot, key)
                    })
                    .text_size(px(13.12))
                    .text_color(FOREGROUND),
                ),
        )
}

fn setting_row(
    setting: ReadSignal<NshSettingSnapshot>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .min_h(px(76.0))
        .py(px(12.8))
        .border_b_1()
        .border_color(BORDER)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    text(move || setting.with(|s| s.label.clone()))
                        .text_size(px(13.6))
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(move || setting_description(setting, snapshot))
                        .mt(px(3.2))
                        .text_size(px(11.52))
                        .text_color(QUIET),
                ),
        )
        .child(
            when(
                move || setting.with(|s| s.bool_value.is_some() || s.action == "set_relay"),
                move || setting_switch(setting),
            )
            .otherwise(move || view().w(px(180.0)).child(setting_select(setting))),
        )
}

fn setting_description(
    setting: ReadSignal<NshSettingSnapshot>,
    snapshot: Signal<NshSnapshot>,
) -> String {
    let key = setting.with(|s| match s.action.as_str() {
        "set_auto_copy" => Some("preferences.autoCopyDescription"),
        "set_recovery" => Some("preferences.receiveCacheDescription"),
        "set_relay" => Some("preferences.relayDescription"),
        _ => None,
    });
    key.map_or_else(
        || setting.with(|s| s.value.clone()),
        |key| tr(snapshot, key),
    )
}

fn setting_switch(setting: ReadSignal<NshSettingSnapshot>) -> impl IntoElement {
    let action = setting.with(|s| s.action.clone());
    switch()
        .test_id(&action)
        .accessibility_label(move || Some(setting.with(|s| s.label.clone()).into()))
        .checked(move || setting.with(|s| s.bool_value.unwrap_or(s.selected == "default")))
        .disabled(move || setting.with(|s| !s.enabled))
        .on_change(move |value: &bool| {
            if !setting.with(|s| s.enabled) {
                return;
            }
            let action = setting.with(|s| s.action.clone());
            let next = if action == "set_relay" {
                if *value { "default" } else { "disabled" }
            } else if *value {
                "true"
            } else {
                "false"
            };
            post(&action, Some(next));
        })
        .track_style(|s| {
            s.w(px(44.0))
                .h(px(26.0))
                .rounded_full()
                .bg(SOFT)
                .checked(|s| s.bg(ACCENT_STRONG))
        })
        .thumb_style(|s| {
            s.size(px(18.0))
                .m(px(4.0))
                .rounded_full()
                .bg(MUTED)
                .checked(|s| s.translate_x(px(18.0)).bg(ACCENT_FOREGROUND))
        })
        .disabled_style(|s| s.opacity(0.45))
        .focus_visible(|s| s.bg(SELECTED))
}

fn setting_select(setting: ReadSignal<NshSettingSnapshot>) -> impl IntoElement {
    let action = setting.with(|s| s.action.clone());
    select()
        .test_id(&action)
        .accessibility_label(move || Some(setting.with(|s| s.label.clone()).into()))
        .items(move || {
            setting.with(|s| {
                s.options
                    .iter()
                    .map(|option| SelectItem::new(option.value.clone(), option.label.clone()))
                    .collect::<Vec<_>>()
            })
        })
        .value(move || SelectValue::from(setting.with(|s| s.selected.clone())))
        .disabled(move || setting.with(|s| !s.enabled))
        .on_change(move |value: &Option<SharedString>| {
            if !setting.with(|s| s.enabled) {
                return;
            }
            if let Some(value) = value {
                post(&setting.with(|s| s.action.clone()), Some(value.as_ref()));
            }
        })
        .popup_class(POPUP_CLASS)
        .item_class(ITEM_CLASS)
        .trigger(
            view()
                .w_full()
                .min_h(px(44.0))
                .px_3()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .bg(INPUT)
                .focus_visible(|style| style.border_color(ACCENT))
                .child(
                    text(move || setting.with(|s| s.value.clone()))
                        .text_size(px(13.12))
                        .text_color(FOREGROUND),
                ),
        )
}

fn upload_setting(upload: Signal<InputDraft>, snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    view()
        .gap_3()
        .py_3()
        .child(
            text(move || format!("{} (MiB/s)", tr(snapshot, "preferences.uploadRate")))
                .text_size(px(13.12))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            input()
                .test_id("upload-rate")
                .label(move || tr(snapshot, "preferences.uploadRate"))
                .value(move || upload.with(|draft| draft.value.clone()))
                .placeholder(move || tr(snapshot, "preferences.unlimited"))
                .readonly(move || snapshot.with(|s| s.busy))
                .on_change(move |value: &str| {
                    let request_id = post("set_upload_rate", Some(value));
                    upload.update(|draft| draft.edit(value, request_id));
                })
                .auto_correct(false)
                .w(px(160.0))
                .h(px(42.0))
                .px_3()
                .py_2()
                .border_1()
                .border_color(BORDER)
                .rounded_lg()
                .bg(INPUT)
                .text_color(FOREGROUND)
                .focus_visible(|style| style.border_color(ACCENT)),
        )
        .child(action_button(
            snapshot,
            "preferences.unlimited",
            "clear_upload_rate",
            move || snapshot.with(|s| s.busy),
        ))
}

fn update_settings(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(section_title(snapshot, "update.checkNow"))
        .child(
            text(format!("AlterSendmer {}", env!("CARGO_PKG_VERSION")))
                .test_id("app-version")
                .text_size(px(13.12))
                .text_color(MUTED),
        )
        .child(
            text(move || snapshot.with(|s| s.update_status.clone()))
                .test_id("update-status")
                .text_size(px(13.12))
                .text_color(MUTED),
        )
        .child(action_button(
            snapshot,
            "update.checkNow",
            "check_updates",
            move || snapshot.with(|s| s.update_busy),
        ))
        .child(when(
            move || snapshot.with(|s| s.update_available),
            move || {
                action_button(
                    snapshot,
                    "workspace.installUpdate",
                    "install_update",
                    move || snapshot.with(|s| s.busy || s.update_busy),
                )
            },
        ))
        .child(action_button(snapshot, "donate", "sponsor", || false))
}

//! Host-backed transfer preferences, language, appearance and update controls.

use super::*;
use crate::nsh_bridge::NshSettingSnapshot;
use nsh_base::{SelectItem, SelectValue, select, switch};

const POPUP_CLASS: &str = "rounded-lg border border-slate-400 bg-white dark:bg-slate-900";
const ITEM_CLASS: &str = "px-3 py-3 text-sm text-slate-900 dark:text-slate-100 focus:bg-emerald-100 dark:focus:bg-slate-700 selected:bg-emerald-100 dark:selected:bg-slate-700";

pub(super) fn settings(
    upload: Signal<InputDraft>,
    snapshot: Signal<NshSnapshot>,
) -> impl IntoElement {
    view()
        .gap_5()
        .child(section_title(snapshot, "preferences.title"))
        .child(appearance_settings(snapshot))
        .child(
            card()
                .child(each(
                    move || snapshot.with(|s| s.settings.clone()),
                    |setting| setting.action.clone(),
                    move |setting, _| setting_row(setting),
                ))
                .child(upload_setting(upload, snapshot))
                .child(action_button(
                    snapshot,
                    "preferences.pruneCache",
                    "prune_cache",
                    move || snapshot.with(|s| s.busy || s.cache_maintenance_running),
                )),
        )
        .child(super::activity::diagnostics(snapshot))
        .child(update_settings(snapshot))
}

fn appearance_settings(snapshot: Signal<NshSnapshot>) -> impl IntoElement {
    card()
        .child(
            text(move || tr(snapshot, "language.label"))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(language_select(snapshot))
        .child(
            text(move || tr(snapshot, "theme.label"))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(theme_select(snapshot))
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
        .trigger(view().w_full().min_h(px(42.0)).px_3().py_3().rounded_lg()
            .border_1().border_color(BORDER).bg(INPUT)
            .focus_visible(|style| style.border_color(ACCENT))
            .child(text(move || snapshot.with(|s| locale_for(&s.locale).label())).text_sm().text_color(FOREGROUND)))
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
                .min_h(px(42.0))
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
                    .text_sm()
                    .text_color(FOREGROUND),
                ),
        )
}

fn setting_row(setting: ReadSignal<NshSettingSnapshot>) -> impl IntoElement {
    view()
        .gap_2()
        .py_3()
        .border_b_1()
        .border_color(BORDER)
        .child(
            text(move || setting.with(|s| s.label.clone()))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            when(
                move || setting.with(|s| s.bool_value.is_some()),
                move || setting_switch(setting),
            )
            .otherwise(move || setting_select(setting)),
        )
}

fn setting_switch(setting: ReadSignal<NshSettingSnapshot>) -> impl IntoElement {
    switch()
        .accessibility_label(move || Some(setting.with(|s| s.label.clone()).into()))
        .checked(move || setting.with(|s| s.bool_value.unwrap_or(false)))
        .disabled(move || setting.with(|s| !s.enabled))
        .on_change(move |value: &bool| {
            if !setting.with(|s| s.enabled) {
                return;
            }
            post(
                &setting.with(|s| s.action.clone()),
                Some(if *value { "true" } else { "false" }),
            );
        })
        .track_class(
            "w-10 h-6 rounded-full bg-slate-400 checked:bg-emerald-700 dark:checked:bg-emerald-300",
        )
        .thumb_class("size-5 rounded-full bg-white translate-x-0.5 checked:translate-x-4")
        .flex_row()
        .items_center()
        .gap_3()
        .py_2()
        .disabled_style(|style| style.opacity(0.45))
        .focus_visible(|style| style.bg(SELECTED))
        .child(
            text(move || setting.with(|s| s.value.clone()))
                .text_sm()
                .text_color(FOREGROUND),
        )
}

fn setting_select(setting: ReadSignal<NshSettingSnapshot>) -> impl IntoElement {
    select()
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
                .min_h(px(42.0))
                .px_3()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(BORDER)
                .bg(INPUT)
                .focus_visible(|style| style.border_color(ACCENT))
                .child(
                    text(move || setting.with(|s| s.value.clone()))
                        .text_sm()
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
                .text_sm()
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
                .text_sm()
                .text_color(MUTED),
        )
        .child(
            text(move || snapshot.with(|s| s.update_status.clone()))
                .text_sm()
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
}

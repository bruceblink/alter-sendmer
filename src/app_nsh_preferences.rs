//! Typed NSH preferences keep each selector aligned with supported adapter values.

use super::*;
use crate::nsh_bridge::{NshSettingOption, NshSettingSnapshot};

impl AlterSendmeApp {
    pub(super) fn nsh_settings(&self) -> Vec<NshSettingSnapshot> {
        vec![
            self.nsh_toggle(
                "preferences.autoCopy",
                "set_auto_copy",
                self.preferences.auto_copy_ticket,
                self.text(if self.preferences.auto_copy_ticket {
                    "preferences.cacheOn"
                } else {
                    "preferences.cacheOff"
                }),
            ),
            self.nsh_option(
                "preferences.relay",
                "set_relay",
                &self.preferences.relay,
                vec![
                    ("default".into(), self.text("preferences.default")),
                    ("disabled".into(), self.text("preferences.disabled")),
                ],
            ),
            self.nsh_option(
                "preferences.retry",
                "set_retry",
                &self.preferences.retry_limit.to_string(),
                [1, 3, 5]
                    .map(|value| (value.to_string(), value.to_string()))
                    .into(),
            ),
            self.nsh_option(
                "preferences.chunk",
                "set_chunk",
                &self.preferences.download_limit_mb.to_string(),
                [8, 32, 64]
                    .map(|value| (value.to_string(), format!("{value} MiB")))
                    .into(),
            ),
            self.nsh_option(
                "preferences.maxReceivers",
                "set_max_receivers",
                &self.preferences.max_receivers.unwrap_or(0).to_string(),
                MAX_RECEIVER_PRESETS
                    .iter()
                    .map(|value| {
                        (
                            value.unwrap_or(0).to_string(),
                            value.map_or_else(
                                || self.text("preferences.unlimited"),
                                |count| {
                                    self.text("preferences.receiverCount")
                                        .replace("{{count}}", &count.to_string())
                                },
                            ),
                        )
                    })
                    .collect(),
            ),
            self.nsh_option(
                "preferences.sessionLifetime",
                "set_session_lifetime",
                &self
                    .preferences
                    .session_lifetime_seconds
                    .unwrap_or(0)
                    .to_string(),
                SESSION_LIFETIME_PRESETS
                    .iter()
                    .map(|value| {
                        (
                            value.unwrap_or(0).to_string(),
                            self.session_option_label(*value),
                        )
                    })
                    .collect(),
            ),
            self.nsh_toggle(
                "preferences.manifest",
                "set_manifest",
                self.preferences.manifest_mode,
                self.manifest_mode_label(),
            ),
            self.nsh_toggle(
                "preferences.receiveCache",
                "set_recovery",
                self.preferences.receive_cache_enabled,
                self.receive_cache_state_label(),
            ),
            self.nsh_option(
                "preferences.cacheRetention",
                "set_cache_ttl",
                &self.preferences.receive_cache_ttl_days.to_string(),
                RECEIVE_CACHE_TTL_PRESETS
                    .iter()
                    .map(|value| {
                        (
                            value.to_string(),
                            self.text("preferences.cacheDays")
                                .replace("{{count}}", &value.to_string()),
                        )
                    })
                    .collect(),
            ),
        ]
    }

    fn nsh_option(
        &self,
        key: &str,
        action: &str,
        selected: &str,
        mut options: Vec<(String, String)>,
    ) -> NshSettingSnapshot {
        preserve_current_option(&mut options, selected, action == "set_chunk");
        let value = options
            .iter()
            .find(|(value, _)| value == selected)
            .map(|(_, label)| label.clone())
            .unwrap_or_default();
        NshSettingSnapshot {
            label: self.text(key),
            value,
            action: action.to_owned(),
            enabled: !self.is_transfer_busy() && !self.update_installing,
            bool_value: None,
            selected: selected.to_owned(),
            options: options
                .into_iter()
                .map(|(value, label)| NshSettingOption { value, label })
                .collect(),
        }
    }

    fn nsh_toggle(
        &self,
        key: &str,
        action: &str,
        value: bool,
        label: String,
    ) -> NshSettingSnapshot {
        NshSettingSnapshot {
            label: self.text(key),
            value: label,
            action: action.to_owned(),
            enabled: !self.is_transfer_busy() && !self.update_installing,
            bool_value: Some(value),
            selected: value.to_string(),
            options: Vec::new(),
        }
    }

    fn session_option_label(&self, value: Option<u64>) -> String {
        match value {
            None => self.text("preferences.unlimited"),
            Some(seconds) if seconds % 3600 == 0 => self
                .text("preferences.sessionHours")
                .replace("{{count}}", &(seconds / 3600).to_string()),
            Some(seconds) => self
                .text("preferences.sessionMinutes")
                .replace("{{count}}", &(seconds / 60).to_string()),
        }
    }

    pub(super) fn set_nsh_preference(
        &mut self,
        action: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_transfer_busy()
            || self.update_installing
            || !set_preference_value(&mut self.preferences, action, value)
        {
            return false;
        }
        persist_preferences(&self.preferences);
        if let Some(setting) = self
            .nsh_settings()
            .iter()
            .find(|setting| setting.action == action)
        {
            self.status = self
                .text("preferences.value")
                .replace("{{name}}", &setting.label)
                .replace("{{value}}", &setting.value);
        }
        self.error = None;
        cx.notify();
        true
    }

    pub(super) fn save_preferences(&mut self, cx: &mut Context<Self>) {
        if self.is_transfer_busy() || self.update_installing {
            return;
        }
        match try_persist_preferences(&self.preferences) {
            Ok(()) => {
                self.error = None;
                self.status = self.text("preferences.saved");
            }
            Err(error) => {
                self.status = self.text("preferences.saveFailed");
                self.error = Some(format!("{}: {error}", self.status));
            }
        }
        cx.notify();
    }
}

/// Older configuration values remain visible until the user explicitly chooses a new preset.
fn preserve_current_option(options: &mut Vec<(String, String)>, selected: &str, bytes: bool) {
    if !options.iter().any(|(value, _)| value == selected) {
        let label = if bytes {
            format!("{selected} MiB")
        } else {
            selected.to_owned()
        };
        options.push((selected.to_owned(), label));
    }
}

/// Validates every external selector value before mutating the adapter preferences.
fn set_preference_value(preferences: &mut Preferences, action: &str, value: &str) -> bool {
    match action {
        "set_auto_copy" if matches!(value, "true" | "false") => {
            preferences.auto_copy_ticket = value == "true"
        }
        "set_relay" if matches!(value, "default" | "disabled") => {
            preferences.relay = value.to_owned()
        }
        "set_retry" if matches!(value, "1" | "3" | "5") => {
            preferences.retry_limit = value.parse().unwrap_or(3)
        }
        "set_chunk" if matches!(value, "8" | "32" | "64") => {
            preferences.download_limit_mb = value.parse().unwrap_or(32)
        }
        "set_max_receivers" if matches!(value, "0" | "1" | "2" | "4" | "8") => {
            preferences.max_receivers = value.parse().ok().filter(|value| *value != 0);
        }
        "set_session_lifetime" if matches!(value, "0" | "900" | "3600" | "28800") => {
            preferences.session_lifetime_seconds = value.parse().ok().filter(|value| *value != 0);
        }
        "set_manifest" if matches!(value, "true" | "false") => {
            preferences.manifest_mode = value == "true"
        }
        "set_recovery" if matches!(value, "true" | "false") => {
            preferences.receive_cache_enabled = value == "true"
        }
        "set_cache_ttl" if matches!(value, "1" | "7" | "30") => {
            preferences.receive_cache_ttl_days = value.parse().unwrap_or(7)
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_numeric_preferences_remain_visible_without_silent_normalization() {
        let mut retries = vec![("1".into(), "1".into()), ("3".into(), "3".into())];
        preserve_current_option(&mut retries, "2", false);
        assert_eq!(retries.last().unwrap(), &("2".to_owned(), "2".to_owned()));
        let mut chunks = vec![("8".into(), "8 MiB".into())];
        preserve_current_option(&mut chunks, "16", true);
        assert_eq!(
            chunks.last().unwrap(),
            &("16".to_owned(), "16 MiB".to_owned())
        );
        preserve_current_option(&mut chunks, "16", true);
        assert_eq!(chunks.len(), 2);
    }

    #[test]
    fn selectors_reject_values_outside_the_published_desktop_presets() {
        let mut preferences = default_preferences();
        let before = serde_json::to_value(&preferences).unwrap();
        for (action, value) in [
            ("set_auto_copy", "yes"),
            ("set_relay", "https://untrusted"),
            ("set_retry", "-1"),
            ("set_chunk", "0"),
            ("set_max_receivers", "3"),
            ("set_session_lifetime", "1"),
            ("set_manifest", "yes"),
            ("set_recovery", "0"),
            ("set_cache_ttl", "365"),
            ("unknown", "true"),
        ] {
            assert!(!set_preference_value(&mut preferences, action, value));
            assert_eq!(serde_json::to_value(&preferences).unwrap(), before);
        }
    }

    #[test]
    fn explicit_selector_values_are_idempotent_and_preserve_unlimited() {
        let mut preferences = default_preferences();
        assert!(set_preference_value(
            &mut preferences,
            "set_auto_copy",
            "true"
        ));
        assert!(preferences.auto_copy_ticket);
        assert!(set_preference_value(
            &mut preferences,
            "set_auto_copy",
            "false"
        ));
        assert!(!preferences.auto_copy_ticket);
        assert!(set_preference_value(
            &mut preferences,
            "set_recovery",
            "false"
        ));
        assert!(set_preference_value(
            &mut preferences,
            "set_recovery",
            "false"
        ));
        assert!(!preferences.receive_cache_enabled);
        assert!(set_preference_value(
            &mut preferences,
            "set_max_receivers",
            "1"
        ));
        assert_eq!(preferences.max_receivers, Some(1));
        assert!(set_preference_value(
            &mut preferences,
            "set_max_receivers",
            "0"
        ));
        assert_eq!(preferences.max_receivers, None);
        assert!(set_preference_value(
            &mut preferences,
            "set_session_lifetime",
            "900"
        ));
        assert_eq!(preferences.session_lifetime_seconds, Some(900));
    }
}

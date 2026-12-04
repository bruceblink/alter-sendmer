"""Read-only predicates for observing asynchronously persisted native UI state."""

import json


def preferences_match(profile, expected):
    # Rust fs::write may truncate the existing file before writing its contents.
    # An incomplete read is not a match; callers retain their bounded deadlines.
    try:
        observed = json.loads((profile / "config/preferences.json").read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError):
        return False
    return isinstance(observed, dict) and all(key in observed and observed[key] == value for key, value in expected.items())


def display_preferences_match(profile, *, locale, theme):
    try:
        return ((profile / "config/locale").read_text(encoding="utf-8") == locale
                and (profile / "config/theme").read_text(encoding="utf-8") == theme)
    except (OSError, UnicodeError):
        return False

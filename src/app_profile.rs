//! Explicit process-local profile isolation for independent desktop instances.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const PROFILE_ENV: &str = "ALTER_SENDMER_PROFILE_DIR";
static PROFILE: OnceLock<ProfilePaths> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ProfilePaths {
    pub(super) history: PathBuf,
    pub(super) theme: PathBuf,
    pub(super) locale: PathBuf,
    pub(super) preferences: PathBuf,
    pub(super) receive_cache: PathBuf,
    pub(super) recovery: PathBuf,
    pub(super) downloads: PathBuf,
}

impl ProfilePaths {
    fn from_root(root: &Path) -> io::Result<Self> {
        if !root.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "ALTER_SENDMER_PROFILE_DIR must be an absolute directory path",
            ));
        }
        let config = root.join("config");
        let data = root.join("data");
        Ok(Self {
            history: data.join("history.json"),
            theme: config.join("theme"),
            locale: config.join("locale"),
            preferences: config.join("preferences.json"),
            receive_cache: root.join("cache").join("receive-cache"),
            recovery: data.join("recovery.json"),
            downloads: root.join("downloads"),
        })
    }

    fn prepare(&self) -> io::Result<()> {
        for path in [
            self.preferences.parent(),
            self.history.parent(),
            Some(self.receive_cache.as_path()),
            Some(self.downloads.as_path()),
        ]
        .into_iter()
        .flatten()
        {
            fs::create_dir_all(path)?;
        }
        Ok(())
    }
}

/// Validate an explicit profile before opening the UI; an invalid profile never falls back.
pub(crate) fn prepare_profile() -> io::Result<()> {
    let Some(root) = std::env::var_os(PROFILE_ENV) else {
        return Ok(());
    };
    let paths = ProfilePaths::from_root(Path::new(&root))?;
    if let Some(active) = PROFILE.get() {
        return if active == &paths {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the desktop profile cannot change after initialization",
            ))
        };
    }
    paths.prepare()?;
    PROFILE.set(paths).map_err(|_| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "desktop profile already initialized",
        )
    })
}

pub(super) fn active_profile() -> Option<&'static ProfilePaths> {
    PROFILE.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_profiles_isolate_every_persistent_file_and_default_download() {
        let directory = tempfile::tempdir().expect("profile fixture");
        let first_root = directory.path().join("sender");
        let second_root = directory.path().join("receiver");
        let first = ProfilePaths::from_root(&first_root).unwrap();
        let second = ProfilePaths::from_root(&second_root).unwrap();
        for (first_path, second_path, relative) in [
            (&first.theme, &second.theme, "config/theme"),
            (&first.locale, &second.locale, "config/locale"),
            (
                &first.preferences,
                &second.preferences,
                "config/preferences.json",
            ),
            (&first.history, &second.history, "data/history.json"),
            (&first.recovery, &second.recovery, "data/recovery.json"),
            (
                &first.receive_cache,
                &second.receive_cache,
                "cache/receive-cache",
            ),
            (&first.downloads, &second.downloads, "downloads"),
        ] {
            assert_eq!(first_path, &first_root.join(relative));
            assert_eq!(second_path, &second_root.join(relative));
            assert_ne!(first_path, second_path);
        }
        // These tests pass paths directly instead of mutating the process environment or OnceLock.
        first.prepare().unwrap();
        second.prepare().unwrap();
        fs::write(&first.preferences, "sender preferences").unwrap();
        fs::write(&second.preferences, "receiver preferences").unwrap();
        assert_eq!(
            fs::read_to_string(&first.preferences).unwrap(),
            "sender preferences"
        );
        assert_eq!(
            fs::read_to_string(&second.preferences).unwrap(),
            "receiver preferences"
        );
        assert!(first.downloads.is_dir());
        assert!(second.downloads.is_dir());
    }

    #[test]
    fn profile_preparation_preserves_existing_preferences_and_history() {
        let directory = tempfile::tempdir().expect("profile fixture");
        let paths = ProfilePaths::from_root(directory.path()).unwrap();
        paths.prepare().unwrap();
        fs::write(&paths.preferences, "existing preferences").unwrap();
        fs::write(&paths.history, "existing history").unwrap();
        paths.prepare().unwrap();
        assert_eq!(
            fs::read_to_string(&paths.preferences).unwrap(),
            "existing preferences"
        );
        assert_eq!(
            fs::read_to_string(&paths.history).unwrap(),
            "existing history"
        );
    }

    #[test]
    fn invalid_or_unusable_profiles_fail_before_any_platform_fallback() {
        for root in [Path::new(""), Path::new("relative-profile")] {
            assert_eq!(
                ProfilePaths::from_root(root).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        let directory = tempfile::tempdir().expect("profile fixture");
        fs::write(directory.path().join("config"), "not a directory").unwrap();
        let paths = ProfilePaths::from_root(directory.path()).unwrap();
        assert!(paths.prepare().is_err());
        assert!(!paths.history.exists());
        assert!(!paths.downloads.exists());
    }
}

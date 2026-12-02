//! Signed cross-platform updates produced by cargo-packager.

use cargo_packager_updater::{
    Config, Update, UpdaterBuilder, WindowsConfig, WindowsUpdateInstallMode, semver::Version,
    url::Url,
};
use std::time::Duration;

pub(crate) const UPDATE_MANIFEST_URL: &str =
    "https://github.com/bruceblink/alter-sendmer/releases/latest/download/latest.json";
const UPDATE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEVDM0IyQTM0MzIzREVENjcKUldSbjdUMHlOQ283N05rYUg5S3pZRmdhNlhKSW5odVJTNnBTeDRYcnl2OUQ0ZlU5bXQ3OFd2dzkK";
const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const UPDATE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Keeps the verified release metadata needed by the second, user-confirmed install action.
#[derive(Clone, Debug)]
pub(crate) struct AvailableUpdate {
    pub(crate) version: String,
    update: Update,
}

/// Checks release metadata with cargo-packager's platform and architecture selection rules.
pub(crate) fn check_for_update() -> anyhow::Result<Option<AvailableUpdate>> {
    let current_version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let builder =
        UpdaterBuilder::new(current_version, updater_config()?).timeout(UPDATE_CHECK_TIMEOUT);
    check_with_builder(builder)
}

fn check_with_builder(builder: UpdaterBuilder) -> anyhow::Result<Option<AvailableUpdate>> {
    Ok(builder.build()?.check()?.map(|mut update| {
        update.timeout = Some(UPDATE_DOWNLOAD_TIMEOUT);
        AvailableUpdate {
            version: update.version.clone(),
            update,
        }
    }))
}

/// Downloads, verifies, and installs an update using the package format for the current platform.
pub(crate) fn install_update(update: AvailableUpdate) -> anyhow::Result<()> {
    update.update.download_and_install()?;
    Ok(())
}

fn updater_config() -> anyhow::Result<Config> {
    Ok(Config {
        endpoints: vec![Url::parse(UPDATE_MANIFEST_URL)?],
        pubkey: UPDATE_PUBLIC_KEY.to_owned(),
        windows: Some(WindowsConfig {
            installer_args: None,
            install_mode: Some(WindowsUpdateInstallMode::BasicUi),
        }),
    })
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;

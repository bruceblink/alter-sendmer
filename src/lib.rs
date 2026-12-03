//! Native GPUI application for AlterSendmer.

mod app;
mod locale;
mod nsh_bridge;
mod nsh_ui;
#[cfg(test)]
mod nsh_ui_tests;
mod startup_options;
mod transfer;
mod updater;

use gpui_kit::*;
use nsh_core::prelude::{Registry, native_module};
use nsh_platform_gpui::{App as NshApp, AppOptions as NshAppOptions, AppView, Root as NshRoot};
use std::{
    borrow::Cow,
    sync::Arc,
    time::{Duration, Instant},
};

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "alter-sendme-mark.svg" | "assets/alter-sendme-mark.svg" => Ok(Some(Cow::Borrowed(
                include_bytes!("../assets/alter-sendme-mark.svg"),
            ))),
            _ => Ok(None),
        }
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<gpui_kit::SharedString>> {
        Ok(vec!["alter-sendme-mark.svg".into()])
    }
}

actions!(alter_sendmer, [Quit, Tab, TabPrev]);

#[native_module("alter-sendmer/native")]
fn native(registry: &mut Registry) {
    registry.register::<nsh_ui::AlterSendmerShell>();
}

/// Starts the native window and installs the same quit bindings used by flash-shot.
///
/// The legacy start timestamp remains accepted for embedding compatibility; each transfer now
/// records its own elapsed time so diagnostics cannot attribute one role's duration to another.
pub fn run(_started_at: Instant) -> Result<(), Box<dyn std::error::Error>> {
    app::prepare_profile()?;
    let window_size = startup_options::window_size()?;
    // Install one process-wide tracing subscriber so sendmer cleanup and connection diagnostics
    // remain visible without writing tickets or file contents to persistent logs.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("alter_sendmer=info,sendmer=info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
    // A host embedding GPUI may have already selected a rustls provider. That is compatible
    // with reqwest's rustls-no-provider feature, so provider installation is intentionally
    // best-effort instead of turning a second startup into a fatal error.
    let _ = rustls::crypto::ring::default_provider().install_default();
    // Keep a Tokio runtime entered for the GPUI event loop because transfer actions
    // create Tokio tasks while sendmer performs network and filesystem work.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let _runtime_guard = runtime.enter();
    nsh_platform_gpui::set_ui_sets(vec![nsh_base::registry()]);
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| initialize_application(cx, window_size));
    Ok(())
}

fn initialize_application(cx: &mut App, (width, height): (f32, f32)) {
    cx.set_menus(vec![Menu {
        name: "AlterSendmer".into(),
        items: vec![MenuItem::action("Quit AlterSendmer", Quit)],
        disabled: false,
    }]);
    cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("alt-f4", Quit, None),
        KeyBinding::new("tab", Tab, None),
        KeyBinding::new("shift-tab", TabPrev, None),
    ]);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        )),
        window_min_size: Some(size(px(760.0), px(560.0))),
        is_resizable: true,
        is_minimizable: true,
        titlebar: Some(TitlebarOptions {
            title: Some("AlterSendmer".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, create_workspace) {
        tracing::error!(error = %error, "failed to open AlterSendmer window");
        cx.quit();
    }
}

fn create_workspace(window: &mut Window, cx: &mut App) -> Entity<app::AlterSendmeApp> {
    let nsh_view = cx.new(|cx| {
        let view = AppView::new(
            NshAppOptions {
                app_id: "top.likanug.alter-sendmer".into(),
                title: "AlterSendmer".into(),
                appearance: app::initial_appearance(),
                ..NshAppOptions::default()
            },
            window,
            cx,
        );
        view.on_error(|error| tracing::error!(error = %error, "NSH surface error"));
        view
    });
    let host = nsh_view.update(cx, |view, _| view.host());
    let (nsh_commands, nsh_command_receiver) = async_channel::unbounded();
    host.handle("nsh.action", move |call| {
        match serde_json::from_value::<nsh_bridge::NshAction>(call.data().clone()) {
            Ok(action) => {
                let _ = nsh_commands.try_send(action);
            }
            Err(error) => {
                tracing::warn!(error = %error, "ignored malformed NSH action");
            }
        }
    });
    let nsh_events = Arc::new(move |name: &str, value: serde_json::Value| {
        let _ = host.send(name.to_owned(), value);
    });
    let app = cx.new(|cx| {
        app::AlterSendmeApp::new(
            window,
            cx,
            nsh_view.clone(),
            nsh_events.clone(),
            nsh_command_receiver,
        )
    });
    // Register the host and command pump before mounting. The component requests its initial
    // snapshot on mount, so restored preferences cannot be lost to an early host event.
    nsh_view.update(cx, |view, _| {
        view.load(NshApp::Rust(
            NshRoot::of::<nsh_ui::AlterSendmerShell>()
                .capabilities_json(r#"{"host":["nsh.action"]}"#),
        ));
    });
    install_shutdown_hook(&app, cx);
    app
}

fn install_shutdown_hook(app: &Entity<app::AlterSendmeApp>, cx: &mut App) {
    // Keep the entity alive until the quit hook has drained transfer resources.
    let app_for_quit = app.clone();
    cx.on_app_quit(move |cx| {
        let (send_result, receive_done, send_cleanup_done) =
            app_for_quit.update(cx, |app, _| app.take_shutdown_resources());
        async move {
            let cleanup = async move {
                if let Some(done) = receive_done {
                    let _ = done.await;
                }
                if let Some(done) = send_cleanup_done {
                    let _ = done.await;
                }
                if let Some(result) = send_result {
                    let _ = result.close().await;
                }
            };
            let _ = tokio::time::timeout(Duration::from_secs(2), cleanup).await;
        }
    })
    .detach();
}

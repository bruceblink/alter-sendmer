//! AlterSendmer 的 NSH 窗口宿主渲染。

use super::*;

impl Render for AlterSendmeApp {
    /// Keeps the NSH surface as the only visible workspace while the host owns cleanup.
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Every asynchronous host action already notifies this entity. Publishing a deduplicated
        // snapshot here also covers dialogs, cleanup, diagnostics, and update completions.
        self.publish_nsh_state();
        div()
            .id("alter-sendme-root")
            .size_full()
            .child(self.nsh_view.clone())
            .on_drop(cx.listener(|app, paths: &ExternalPaths, _, cx| app.on_drop(paths, cx)))
            .on_action(cx.listener(|_, _: &crate::Tab, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &crate::TabPrev, window, cx| window.focus_prev(cx)))
    }
}

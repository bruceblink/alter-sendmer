//! Mount the real Rust UI in the NSH engine. These tests exercise the component
//! tree and host channel; they are not a substitute for native window screenshots.

use crate::locale::Locale;
use crate::nsh_bridge::{NshHistorySnapshot, NshSnapshot, NshTransferSnapshot};
use crate::nsh_ui::AlterSendmerShell;
use nsh_core::{
    AccessibilityRole, ApproxTextEngine, Bounds, EventKind, EventPayload, MountBatch, MountItem,
    NodeId, Points, ROOT_ID, Size, element::Root,
};
use nsh_engine::{Engine, EngineConfig, HostChannel, MountSink};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

const DEADLINE: Duration = Duration::from_secs(5);

#[derive(Default)]
struct MountedNode {
    parent: Option<NodeId>,
    test_id: Option<String>,
    label: Option<String>,
    role: AccessibilityRole,
    text: String,
    value: String,
    editable: Option<bool>,
    disabled: bool,
    frame: Option<Bounds<Points>>,
}

struct TestSink {
    batches: mpsc::Sender<MountBatch>,
    errors: Arc<Mutex<Vec<String>>>,
}

impl MountSink for TestSink {
    fn submit(&self, batch: MountBatch) {
        let _ = self.batches.send(batch);
    }

    fn report_error(&self, message: &str) {
        self.errors.lock().unwrap().push(message.to_owned());
    }
}

struct Workspace {
    engine: Engine,
    host: HostChannel,
    batches: mpsc::Receiver<MountBatch>,
    actions: Arc<Mutex<Vec<Value>>>,
    errors: Arc<Mutex<Vec<String>>>,
    nodes: HashMap<NodeId, MountedNode>,
}

impl Workspace {
    fn new(width: f32, height: f32) -> Self {
        let host = HostChannel::new();
        let actions = Arc::new(Mutex::new(Vec::new()));
        let posted = actions.clone();
        host.handle("nsh.action", move |call| {
            assert!(call.is_post());
            posted.lock().unwrap().push(call.data().clone());
        });
        let root = Root::of::<AlterSendmerShell>().capabilities_json(r#"{"host":["nsh.action"]}"#);
        let config = EngineConfig {
            viewport: Size::new(Points(width), Points(height)),
            host: host.clone(),
            ui_sets: vec![nsh_base::registry()],
            ..EngineConfig::new(root)
        };
        let (sender, batches) = mpsc::channel();
        let errors = Arc::new(Mutex::new(Vec::new()));
        let sink = TestSink {
            batches: sender,
            errors: errors.clone(),
        };
        let engine = Engine::start(config, || ApproxTextEngine, sink).expect("mount the real UI");
        let mut workspace = Self {
            engine,
            host,
            batches,
            actions,
            errors,
            nodes: HashMap::new(),
        };
        workspace.settle();
        workspace
    }

    fn settle(&mut self) {
        let (sender, receiver) = mpsc::channel();
        self.engine.control().flush(move |idle| {
            let _ = sender.send(idle);
        });
        receiver
            .recv_timeout(DEADLINE)
            .expect("engine settles the step");
        while let Ok(batch) = self.batches.try_recv() {
            for item in batch.items {
                self.apply(item);
            }
        }
        assert!(
            self.errors.lock().unwrap().is_empty(),
            "NSH errors: {:?}",
            self.errors
        );
    }

    fn apply(&mut self, item: MountItem) {
        match item {
            MountItem::Create { id, .. } => {
                self.nodes.entry(id).or_default();
            }
            MountItem::Insert { parent, child, .. } => {
                self.nodes.entry(child).or_default().parent = Some(parent);
            }
            MountItem::Remove { id } => {
                self.nodes.entry(id).or_default().parent = None;
            }
            MountItem::Delete { id } => {
                self.nodes.remove(&id);
            }
            MountItem::Frame { id, frame } => {
                self.nodes.entry(id).or_default().frame = Some(frame);
            }
            MountItem::ViewProps { id, props } => {
                let node = self.nodes.entry(id).or_default();
                node.test_id = props.test_id.as_deref().map(str::to_owned);
                node.label = props.accessibility.label.as_deref().map(str::to_owned);
                node.role = props.accessibility.role;
                node.disabled = props.accessibility.state.disabled;
            }
            MountItem::AccessibilityLabel { id, label } => {
                self.nodes.entry(id).or_default().label = label.as_deref().map(str::to_owned);
            }
            MountItem::Text { id, text, .. } => {
                self.nodes.entry(id).or_default().text = text.text.clone();
            }
            MountItem::Input { id, config } => {
                self.nodes.entry(id).or_default().editable = Some(config.editable);
            }
            MountItem::InputValue { id, text, .. } => {
                self.nodes.entry(id).or_default().value = text;
            }
            _ => {}
        }
    }

    fn mounted(&self, mut id: NodeId) -> bool {
        for _ in 0..self.nodes.len() + 1 {
            if id == ROOT_ID {
                return true;
            }
            let Some(parent) = self.nodes.get(&id).and_then(|node| node.parent) else {
                return false;
            };
            id = parent;
        }
        false
    }

    fn find_id(&self, test_id: &str) -> Option<NodeId> {
        self.nodes.iter().find_map(|(id, node)| {
            (node.test_id.as_deref() == Some(test_id) && self.mounted(*id)).then_some(*id)
        })
    }

    fn id(&self, test_id: &str) -> NodeId {
        self.find_id(test_id)
            .unwrap_or_else(|| panic!("missing mounted control {test_id}"))
    }

    fn node(&self, test_id: &str) -> &MountedNode {
        &self.nodes[&self.id(test_id)]
    }

    fn send(&mut self, snapshot: &NshSnapshot) {
        self.host
            .send("nsh.state", serde_json::to_value(snapshot).unwrap())
            .unwrap();
        self.settle();
    }

    fn press(&mut self, test_id: &str) {
        self.engine.control().dispatch_event(
            self.id(test_id),
            EventKind::Press,
            EventPayload::None,
        );
        self.settle();
    }

    fn edit(&mut self, test_id: &str, text: &str, count: u32) {
        let id = self.id(test_id);
        self.nodes.get_mut(&id).unwrap().value = text.to_owned();
        self.engine.control().dispatch_event(
            id,
            EventKind::ChangeText,
            EventPayload::Text {
                text: text.to_owned(),
                count,
            },
        );
        self.settle();
    }

    fn take_actions(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.actions.lock().unwrap())
    }

    fn shows(&self, value: &str) -> bool {
        self.nodes
            .iter()
            .any(|(id, node)| self.mounted(*id) && node.text.contains(value))
    }

    fn assert_inside_width(&self, test_id: &str, width: f32) {
        let node = self.node(test_id);
        let frame = node.frame.expect("control has a layout frame");
        let mut x = frame.origin.x.0;
        let mut parent = node.parent;
        while let Some(id) = parent.filter(|id| *id != ROOT_ID) {
            let ancestor = &self.nodes[&id];
            x += ancestor.frame.map_or(0.0, |frame| frame.origin.x.0);
            parent = ancestor.parent;
        }
        assert!(frame.size.width.0 > 0.0, "{test_id} has positive width");
        assert!(
            x >= -0.5 && x + frame.size.width.0 <= width + 0.5,
            "{test_id} outside {width}: x={x}, width={}",
            frame.size.width.0
        );
    }
}

fn ready() -> NshSnapshot {
    NshSnapshot {
        locale: "en".into(),
        theme: "dark".into(),
        status: "Ready".into(),
        save_path: "/tmp/receiver-output".into(),
        ..Default::default()
    }
}

#[test]
fn real_component_mount_requests_state_and_delivers_host_actions() {
    let mut ui = Workspace::new(1024.0, 720.0);
    let actions = ui.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0]["action"], "request_state");
    assert!(actions[0]["request_id"].as_u64().unwrap() > 0);
    ui.send(&ready());
    ui.press("choose-source");
    assert!(
        ui.take_actions().is_empty(),
        "opening the source menu is a local action"
    );
    ui.press("choose_folder");
    assert_eq!(ui.take_actions()[0]["action"], "choose_folder");
    ui.press("nav-history");
    assert!(ui.find_id("diagnostics").is_none());
    ui.press("nav-settings");
    assert!(ui.find_id("diagnostics").is_none());
    ui.press("settings-more");
    assert!(ui.take_actions().is_empty());
    assert!(ui.node("save_diagnostics").disabled);
    ui.press("diagnostics");
    assert_eq!(ui.take_actions()[0]["action"], "diagnostics");
    let mut state = ready();
    state.diagnostics = "Transport diagnostics\nNetwork ready".into();
    ui.send(&state);
    assert_eq!(ui.node("diagnostics-report").value, state.diagnostics);
    assert_eq!(ui.node("diagnostics-report").editable, Some(false));
    assert!(!ui.node("save_diagnostics").disabled);
    ui.press("save_diagnostics");
    assert_eq!(ui.take_actions()[0]["action"], "save_diagnostics");
    ui.press("check_updates");
    assert_eq!(ui.take_actions()[0]["action"], "check_updates");
}

#[test]
fn settings_save_feedback_stays_local_without_hiding_other_status_or_errors() {
    let mut ui = Workspace::new(1024.0, 720.0);
    ui.take_actions();
    let mut state = ready();
    ui.send(&state);
    ui.press("nav-settings");
    ui.press("save_preferences");
    let actions = ui.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0]["action"], "save_preferences");
    state.status = Locale::English.lookup("preferences.saved").unwrap().into();
    state.last_request_id = actions[0]["request_id"].as_u64().unwrap();
    ui.send(&state);
    assert_eq!(ui.node("settings-save-status").text, state.status);
    assert!(ui.find_id("workspace-status").is_none());
    ui.press("nav-history");
    assert!(!ui.shows(&state.status));
    state.error = "A later operation failed".into();
    ui.send(&state);
    assert_eq!(ui.node("workspace-error").text, state.error);
    assert!(ui.find_id("workspace-status").is_none());
    state.status = "Receiver stopped".into();
    ui.send(&state);
    assert_eq!(ui.node("workspace-status").text, state.status);
    assert_eq!(ui.node("workspace-error").text, state.error);
    state.status.clear();
    ui.send(&state);
    assert!(ui.find_id("workspace-status").is_none());
    assert_eq!(ui.node("workspace-error").text, state.error);
    state.error.clear();
    ui.send(&state);
    assert!(ui.find_id("workspace-status").is_none());
    assert!(ui.find_id("workspace-error").is_none());
}

#[test]
fn receiver_input_never_uses_sender_ticket_and_reconciles_host_acknowledgements() {
    let mut ui = Workspace::new(760.0, 560.0);
    ui.take_actions();
    let mut state = ready();
    state.ticket = "sender-capability-must-stay-separate".into();
    ui.send(&state);
    assert!(ui.node("receive-ticket").value.is_empty());
    ui.edit("receive-ticket", "receiver-first", 1);
    let first = ui.take_actions().pop().unwrap();
    assert_eq!(first["action"], "set_ticket");
    assert_eq!(first["value"], "receiver-first");
    ui.edit("receive-ticket", "receiver-second", 2);
    let second = ui.take_actions().pop().unwrap();
    state.receive_ticket = "receiver-first".into();
    state.last_request_id = first["request_id"].as_u64().unwrap();
    ui.send(&state);
    assert_eq!(ui.node("receive-ticket").value, "receiver-second");
    state.receive_ticket = "accepted-receiver".into();
    state.last_request_id = second["request_id"].as_u64().unwrap();
    ui.send(&state);
    assert_eq!(ui.node("receive-ticket").value, "accepted-receiver");
    state.receive_ticket.clear();
    ui.send(&state);
    assert!(ui.node("receive-ticket").value.is_empty());
}

#[test]
fn busy_controls_block_new_work_but_stop_targets_the_active_role() {
    let mut ui = Workspace::new(1024.0, 720.0);
    ui.take_actions();
    let mut state = ready();
    state.selected_name = "outgoing.tar".into();
    ui.send(&state);
    ui.press("choose-source");
    ui.press("receive-options");
    assert!(ui.take_actions().is_empty());
    state.busy = true;
    state.receive_phase = "transporting".into();
    state.active_transfers.push(NshTransferSnapshot {
        name: "incoming.tar".into(),
        direction: "Receive".into(),
        phase: "transporting".into(),
        status: "Receiving".into(),
        action: "stop_receive".into(),
        can_stop: true,
        percentage: 37,
        ..Default::default()
    });
    ui.send(&state);
    for id in [
        "choose-source",
        "choose_send",
        "choose_folder",
        "paste_ticket",
        "import_ticket",
        "choose_save",
        "send-primary",
    ] {
        assert!(ui.node(id).disabled, "busy control {id} must be disabled");
        ui.press(id);
    }
    assert!(
        ui.take_actions().is_empty(),
        "disabled controls must not post host actions"
    );
    assert_eq!(ui.node("receive-ticket").editable, Some(false));
    ui.press("stop-active-transfer");
    assert_eq!(ui.take_actions()[0]["action"], "stop_receive");
    state.active_transfers[0].can_stop = false;
    state.active_transfers[0].phase = "stopping".into();
    ui.send(&state);
    assert!(ui.node("stop-active-transfer").disabled);
    ui.press("stop-active-transfer");
    assert!(ui.take_actions().is_empty());
}

#[test]
fn structured_transfer_result_and_history_replace_idle_and_stale_progress() {
    let mut ui = Workspace::new(1024.0, 720.0);
    let mut state = ready();
    ui.send(&state);
    assert!(ui.shows("No active transfers"));
    state.busy = true;
    state.send_phase = "stale-sender-phase".into();
    state.processed = 999_999;
    state.active_transfers.push(NshTransferSnapshot {
        name: "incoming.tar".into(),
        direction: "Receive".into(),
        phase: "connecting".into(),
        status: "Connecting to sender".into(),
        detail: "128 KiB / 1 MiB".into(),
        action: "stop_receive".into(),
        can_stop: true,
        percentage: 12,
        ..Default::default()
    });
    ui.send(&state);
    assert!(ui.shows("incoming.tar"));
    assert!(ui.shows("Connecting to sender"));
    assert!(!ui.shows("stale-sender-phase"));
    assert!(!ui.shows("No active transfers"));
    state.busy = false;
    state.active_transfers.clear();
    state.completed_name = "incoming.tar".into();
    state.completed_detail = "Verified transfer result".into();
    state.can_reset = true;
    state.history_entries.push(NshHistorySnapshot {
        name: "cancelled.bin".into(),
        outcome: "Cancelled".into(),
        detail: "Stopped without completion".into(),
        ..Default::default()
    });
    ui.send(&state);
    assert!(ui.shows("Verified transfer result"));
    assert!(ui.shows("No active transfers"));
    ui.press("nav-history");
    assert!(ui.shows("cancelled.bin"));
    assert!(ui.shows("Cancelled"));
    ui.press("clear-history-confirm");
    ui.take_actions();
    ui.press("clear_history");
    assert_eq!(ui.take_actions()[0]["action"], "clear_history");
}

#[test]
fn all_locales_mount_at_minimum_width_and_keep_primary_controls_reachable() {
    let mut ui = Workspace::new(760.0, 560.0);
    let mut state = ready();
    state.ticket = "sender-long-ticket-".repeat(900);
    state.receive_ticket = "receiver-long-ticket-".repeat(700);
    for locale in Locale::all() {
        state.locale = locale.code().to_owned();
        ui.send(&state);
        for (id, key) in [
            ("nav-workspace", "workspace.title"),
            ("nav-history", "history.title"),
            ("nav-settings", "preferences.title"),
        ] {
            let expected = locale.lookup(key).expect("navigation key is translated");
            assert_eq!(
                ui.node(id).label.as_deref(),
                Some(expected),
                "{} {key}",
                locale.code()
            );
            ui.assert_inside_width(id, 760.0);
        }
        for id in [
            "receive-ticket",
            "send-primary",
            "receive-primary",
            "sender-ticket",
        ] {
            ui.assert_inside_width(id, 760.0);
        }
        assert_eq!(ui.node("receive-ticket").value, state.receive_ticket);
    }
    ui.press("nav-settings");
    ui.press("settings-more");
    for id in ["language-select", "theme-select", "upload-rate"] {
        ui.assert_inside_width(id, 760.0);
    }
    ui.engine
        .control()
        .resize(Size::new(Points(1024.0), Points(720.0)));
    ui.settle();
    for id in ["language-select", "theme-select", "upload-rate"] {
        ui.assert_inside_width(id, 1024.0);
    }
}

#[test]
fn desktop_navigation_rows_grow_to_fit_long_labels() {
    let mut ui = Workspace::new(1024.0, 720.0);
    ui.send(&ready());

    // 英文工作区标签需要两行，较短的活动标签仍使用常规行高。
    let workspace = ui.node("nav-workspace").frame.unwrap();
    let history = ui.node("nav-history").frame.unwrap();
    assert!(workspace.size.height.0 >= 48.0);
    assert_eq!(history.size.height.0, 44.0);
    assert!(history.origin.y.0 >= workspace.origin.y.0 + workspace.size.height.0);
}

#[test]
fn workspace_exposes_its_client_bounds_as_an_accessibility_group() {
    let ui = Workspace::new(1024.0, 720.0);
    let shell = ui.node("app-shell");
    // 原生验收按这个分组定位客户区。测试组件报告给原生后端的角色和尺寸。
    assert_eq!(shell.role, AccessibilityRole::Group);
    assert_eq!(
        shell.frame.unwrap().size,
        Size::new(Points(1024.0), Points(720.0))
    );
    assert_eq!(ui.node("nav-workspace").role, AccessibilityRole::Button);
}

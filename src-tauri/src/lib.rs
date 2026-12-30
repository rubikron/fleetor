//! fleetor desktop shell. A thin Tauri host over the proven core: it embeds the
//! fleet server (store + live event bus + hub) and streams events to the React
//! webview, and it owns the five ptys the fleet actually lives in.
//!
//! All supervision logic lives in `crates/`; this package is window + wiring only
//! (BUILDING §3, "src-tauri stays thin").
//!
//! The shell is a **library** with a one-line binary on top, so
//! `tests/panes.rs` can drive the pane registry over real ptys without a window.
//! A registry that could only be exercised through a GUI would be a registry
//! nothing tests.

pub mod activity;
pub mod app_log;
pub mod attention;
pub mod attention_record;
pub mod card;
pub mod chat;
pub mod context_gauge;
pub mod continuing;
pub mod credential_source;
pub mod deliver;
pub mod dialogs;
pub mod doc_window;
pub mod fleet;
/// The write guardrail (WP-17) — a `PreToolUse` hook per pane, never anything
/// the delivery path can read (Tier 1.4; `tests/write_guardrail.rs` is the
/// tripwire).
pub mod guardrail;
pub mod handover;
pub mod integration;
pub mod land;
pub mod launch_spec;
pub mod limits;
pub mod lineage;
pub mod needs_you;
mod orphans;
pub mod peers;
/// Where a pane is placed (WP-21) — the one module that owns the order a pane
/// is brought up in. `placement::spawn`, which shapes the process itself, is its
/// child rather than its sibling since D-075.
pub mod placement;
pub mod plan_usage;
pub mod prompts;
pub mod pty;
pub mod review;
pub mod runs;
pub mod safe_write;
pub mod scoreboard;
pub mod seat_pick;
pub mod standing_orders;
pub mod testbed;
pub mod timeline;
pub mod unsaved;
pub mod worktree_docs;

use std::sync::Arc;

use fleet::{FleetState, GateHold};
use pty::PaneRegistry;
use tauri::{Emitter, Manager, WindowEvent};

/// How long the shell waits for the frontend to size and reveal the window
/// before doing it anyway. Long enough for a cold webview to boot and apply
/// geometry, short enough that a broken frontend does not look like an app
/// that failed to launch.
const WINDOW_REVEAL_FALLBACK_MS: u64 = 2500;

/// A webview data store for this test root, stable across restarts; `None` outside
/// test mode, which keeps the default store (D-220).
fn webview_store() -> Option<[u8; 16]> {
    std::env::var_os(placement::TEST_ROOT_ENV).filter(|r| !r.is_empty())?;
    let root = placement::Layout::for_operator().root().to_string_lossy().into_owned();
    let fnv = |seed: u64| {
        root.bytes().fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    };
    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&fnv(0xcbf2_9ce4_8422_2325).to_be_bytes());
    id[8..].copy_from_slice(&fnv(0x6c62_272e_07bb_0142).to_be_bytes());
    Some(id)
}

pub fn run() {
    app_log::redirect_stderr(&placement::Layout::for_operator().shell());
    // When the app opened, for WP-43's time-to-first-turn measurement.
    let shell = placement::Layout::for_operator().shell();
    if std::fs::create_dir_all(&shell).is_ok() {
        let _ = std::fs::write(shell.join("app-open-ms"), fleetor_core::time::now_ms().to_string());
    }
    let gate = Arc::new(GateHold::default());
    let pending = launch_spec::PendingLaunch::default();
    // A spec is applied before the window exists, so a bad one never opens it (D-221).
    match launch_spec::path_from_args(std::env::args().skip(1)) {
        Ok(None) => {}
        Ok(Some(path)) => match launch_spec::apply_file(&path, &gate) {
            Ok(launch) => pending.set(launch),
            Err(why) => {
                eprintln!("fleetor --launch {}: {why}", path.display());
                std::process::exit(2);
            }
        },
        Err(why) => {
            eprintln!("fleetor: {why}");
            std::process::exit(2);
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(FleetState::default())
        .manage(unsaved::Unsaved::default())
        .manage(pending)
        // **The start gate's own state, managed for the app rather than for a
        // fleet** (WP-25 #36). The gate always describes the *next* fleet, so what
        // it renders from — the harness readings and the operator's seat selection
        // — cannot live on a fleet. A launch copies the seats onto the fleet it
        // builds (D-099).
        .manage(gate)
        .setup(|app| {
            // Before this session spawns anything of its own: reap whatever a
            // crash or Force Quit left running from the last one. The close
            // handlers below are best-effort and can only run if the process
            // gets a chance to — this is what bounds a missed teardown to "one
            // session" instead of "forever" (`orphans.rs`).
            orphans::sweep();

            // No login copy outlives a launch, whichever build planted it (D-225).
            let removed = placement::login_sweep::sweep(&placement::Layout::for_operator());
            if !removed.is_empty() {
                eprintln!(
                    "fleetor: removed {} login copies from pane config dirs (D-225)",
                    removed.len()
                );
            }

            // Then freeze what those panes were writing, so the session that just
            // ended is a History row on the start gate rather than only after the
            // next fleet starts (D-085).
            fleet::archive_previous_run(&app.state::<Arc<GateHold>>());

            // Asked now, so the first launch does not wait on it (D-491).
            let gate = app.state::<Arc<GateHold>>().inner().clone();
            std::thread::spawn(move || gate.warm());

            // The registry emits through a callback rather than holding an
            // `AppHandle`, which is what lets the tests drive five real ptys with
            // no window. This is the one place the two are joined.
            let handle = app.handle().clone();
            app.manage(Arc::new(PaneRegistry::new(
                Arc::new(move |channel: &str, payload: String| {
                    let _ = handle.emit(channel, payload);
                }),
                orphans::registry_path(),
            )));

            spawn_attention_watch(app.handle().clone());
            let handle = app.handle().clone();
            needs_you::set_emitter(Box::new(move |open| {
                let _ = handle.emit("fleet://needs-you", open);
            }));
            needs_you::on_resolved("limit:", limits::on_resolved);
            // Built here rather than by the runtime, so a test root gets a webview data
            // store of its own and two instances never share `localStorage` (D-220,
            // docs/notes/test-mode-notes.md).
            let config =
                app.config().app.windows.first().cloned().ok_or("no window in tauri.conf.json")?;
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?;
            if let Some(store) = webview_store() {
                window = window.data_store_identifier(store);
            }
            window.build()?;

            // The window is created hidden (`visible: false` in tauri.conf.json)
            // so the frontend can apply the saved geometry before it is ever
            // seen — otherwise it opens at the configured default and visibly
            // jumps to the remembered size.
            //
            // This is the safety net for that. If the frontend never gets far
            // enough to reveal it — a bundle that fails to load, a render that
            // throws — the window must still appear, or the app is simply
            // invisible with no way to tell it even started. Showing twice is
            // harmless; never showing is not.
            let reveal = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(WINDOW_REVEAL_FALLBACK_MS));
                if let Some(window) = reveal.get_webview_window("main") {
                    let _ = window.show();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pty::pty_spawn,
            pty::pty_write,
            pty::pty_colors,
            pty::pty_resize,
            pty::pty_kill,
            fleet::fleet_launch,
            fleet::fleet_stop,
            fleet::fleet_current,
            fleet::fleet_activity,
            fleet::pane_chat,
            needs_you::needs_you_open,
            needs_you::needs_you_resolve,
            fleet::fleet_config,
            fleet::fleet_target,
            fleet::fleet_next_config,
            fleet::fleet_pick_target,
            card::fleet_save_card,
            fleet::fleet_new_target,
            fleet::fleet_seat_picks,
            fleet::fleet_plan_usage,
            fleet::fleet_set_limits,
            fleet::fleet_gate_limits,
            fleet::fleet_gate_hosts,
            fleet::fleet_worker_hosts,
            fleet::fleet_set_target,
            fleet::fleet_gate,
            fleet::fleet_set_seats,
            fleet::fleet_roster,
            fleet::fleet_attention,
            fleet::fleet_send,
            fleet::fleet_slash_items,
            fleet::fleet_tasks,
            fleet::fleet_integration,
            fleet::fleet_stage_git,
            fleet::fleet_task_timeline,
            fleet::fleet_task,
            fleet::fleet_seat,
            fleet::fleet_handover,
            fleet::fleet_order,
            fleet::worktree_docs,
            fleet::worktree_doc,
            fleet::worktree_doc_save,
            unsaved::window_unsaved,
            doc_window::doc_window_open,
            fleet::startup_tasks_get,
            fleet::startup_tasks_set,
            fleet::runs_list,
            fleet::run_events,
            fleet::run_review,
            fleet::land_preview,
            fleet::landing_trace,
            fleet::land_run,
            fleet::standing_orders_list,
            fleet::standing_order_add,
            fleet::standing_order_retire,
            fleet::run_rename,
            fleet::run_delete,
            fleet::run_delete_plan,
            fleet::run_card,
            fleet::run_counts,
            fleet::run_export,
            fleet::scoreboard_setups,
            fleet::scoreboard_setup_detail,
            fleet::scoreboard_teams,
            fleet::scoreboard_run_tokens,
            launch_spec::fleet_take_pending_launch,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                unsaved::window_gone(window);
            }
            // Only the main window's close is the close of the application (D-494).
            let WindowEvent::CloseRequested { api, .. } = event else { return };
            if unsaved::hold_close(window) {
                api.prevent_close();
                return;
            }
            if window.label() == "main" {
                doc_window::close_all(window.app_handle());
                teardown_fleet(window);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building the fleetor shell")
        .run(|app_handle, event| {
            // macOS Cmd+Q and Dock → Quit skip `WindowEvent::CloseRequested`
            // entirely (tauri-apps/tauri#9198, #13778) — the handler above never
            // runs for them. `RunEvent::Exit` is the one hook that still fires
            // before the process actually exits regardless of *how* it was
            // asked to quit, so it is the real teardown; the window-close
            // handler above is just the fast path for the common case. Calling
            // both is safe — `fleet::quit` is idempotent: the second call finds
            // no panes, no fleet and no live log to archive.
            if let tauri::RunEvent::Exit = event {
                teardown_fleet(app_handle);
            }
        });
}

/// One dock bounce when a pane changes into a state that needs the operator and
/// the window is not focused (WP-35, D-175). Observation only.
fn spawn_attention_watch(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut tracker = attention::Tracker::default();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(attention::POLL_MS));
            let Some(registry) = handle.try_state::<Arc<PaneRegistry>>() else { continue };
            let snapshot = fleet::attention_snapshot(&handle.state::<FleetState>(), &registry);
            if !tracker.observe(&snapshot) {
                continue;
            }
            let Some(window) = handle.get_webview_window("main") else { continue };
            if !window.is_focused().unwrap_or(true) {
                let _ =
                    window.request_user_attention(Some(tauri::UserAttentionType::Informational));
            }
        }
    });
}

/// Panes, then the fleet, then the archive — `fleet::quit` holds the order
/// (WP-28, D-086).
fn teardown_fleet(handle: &impl Manager<tauri::Wry>) {
    fleet::quit(
        &handle.state::<FleetState>(),
        &handle.state::<Arc<PaneRegistry>>(),
        &handle.state::<Arc<GateHold>>(),
    );
}

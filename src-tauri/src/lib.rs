mod clock;
mod log;
mod name_store;
#[cfg(test)]
mod pipeline_tests;
mod timer;
mod tray;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use parking_lot::Mutex;
use tauri::menu::MenuEvent;
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use clock::SystemClock;
use timer::{FinishedPeriod, PeriodKind, Snapshot, Timer};

const RENAME_WINDOW: &str = "rename";
const INFO_WINDOW: &str = "main";

pub struct AppState {
    timer: Mutex<Timer>,
    data_dir: PathBuf,
    /// Wakes the refresh loop on a state change, so it can park while nothing
    /// is counting down instead of spinning once a second all day.
    wake: Sender<()>,
}

impl AppState {
    /// Copies state out under the lock and releases it immediately. Every tray
    /// or webview call must happen after this returns - never while holding it.
    fn snapshot(&self) -> Snapshot {
        self.timer.lock().snapshot()
    }

    fn nudge(&self) {
        let _ = self.wake.send(());
    }
}

/// Needed by the signal handler, which has no access to Tauri's managed state.
static STATE: OnceLock<Arc<AppState>> = OnceLock::new();

// --- logging a finished period ------------------------------------------

/// Writes a finished period to the log. A failure is surfaced to the user
/// rather than swallowed, and never crashes or stops the timer.
fn record(app: &AppHandle, state: &AppState, period: &FinishedPeriod) {
    if let Err(e) = log::append(&state.data_dir, period) {
        let _ = app
            .notification()
            .builder()
            .title("Session not saved")
            .body(format!(
                "Could not write \"{}\" to the log: {e}",
                period.name
            ))
            .show();
    }
}

/// Fired only on natural completion - never on stop, pause, or replacement.
fn notify_completed(app: &AppHandle, period: &FinishedPeriod) {
    let kind = match period.kind {
        PeriodKind::Work => "Work period",
        PeriodKind::Rest => "Rest period",
    };
    // The end time is stated explicitly: a period whose deadline passed during
    // suspend notifies on wake, possibly hours late, and must not imply it just
    // ended.
    let body = format!(
        "\"{}\" ended at {}",
        period.name,
        period.ended_at.format("%H:%M")
    );
    let _ = app
        .notification()
        .builder()
        .title(format!("{kind} finished"))
        .body(body)
        .show();
}

fn finish(app: &AppHandle, state: &AppState, period: Option<FinishedPeriod>, notify: bool) {
    if let Some(p) = period {
        record(app, state, &p);
        if notify && p.status == timer::Status::Completed {
            notify_completed(app, &p);
        }
    }
}

fn refresh(app: &AppHandle, state: &AppState) {
    let snap = state.snapshot();
    tray::apply(app, &snap);
}

// --- commands ------------------------------------------------------------

#[tauri::command]
fn get_name(state: tauri::State<'_, Arc<AppState>>) -> Option<String> {
    state.timer.lock().name().map(|s| s.to_string())
}

#[tauri::command]
fn set_name(app: AppHandle, state: tauri::State<'_, Arc<AppState>>, name: String) {
    let stored = {
        let mut t = state.timer.lock();
        t.set_name(&name);
        t.name().map(|s| s.to_string())
    };
    // Lock released before touching the filesystem and the tray.
    let _ = name_store::save(&state.data_dir, stored.as_deref());
    refresh(&app, &state);
}

#[tauri::command]
fn hide_rename(app: AppHandle) {
    hide_rename_window(&app);
}

#[tauri::command]
fn snapshot(state: tauri::State<'_, Arc<AppState>>) -> Snapshot {
    state.snapshot()
}

// --- rename window -------------------------------------------------------

fn show_rename(app: &AppHandle) {
    let Some(w) = app.get_webview_window(RENAME_WINDOW) else {
        return;
    };
    // An ActivationPolicy::Accessory app does not take keyboard focus merely by
    // showing a window. Without this the user's keystrokes land in whatever was
    // frontmost - worse than useless, since it types into their actual work.
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    let _ = w.show();
    let _ = w.set_focus();
    // Tells the frontend to reload the current name and select the input, on
    // every show rather than only the first.
    let _ = w.emit("rename:show", ());
}

fn hide_rename_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(RENAME_WINDOW) {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
}

// --- log access ----------------------------------------------------------

fn open_current_csv(app: &AppHandle, state: &AppState) {
    let now = chrono::Local::now();
    match log::current_month_path(&state.data_dir, now) {
        Some(path) => {
            let _ = app.opener().open_path(path.to_string_lossy(), None::<&str>);
        }
        None => {
            // Must not create an empty file just because someone asked to look.
            let _ = app
                .notification()
                .builder()
                .title("Nothing recorded yet")
                .body("No sessions have been logged this month.")
                .show();
        }
    }
}

fn reveal_data_folder(app: &AppHandle, state: &AppState) {
    let _ = std::fs::create_dir_all(&state.data_dir);
    if app.opener().reveal_item_in_dir(&state.data_dir).is_err() {
        let _ = app
            .opener()
            .open_path(state.data_dir.to_string_lossy(), None::<&str>);
    }
}

// --- exit ----------------------------------------------------------------

/// How long the exit path will wait for the log write before giving up. A timer
/// app that refuses to quit because a disk is full would be a worse failure
/// than the lost row.
const EXIT_WRITE_TIMEOUT: Duration = Duration::from_secs(3);

/// Resolves any active period so it is recorded rather than silently destroyed.
/// Safe to call more than once: resolving takes the state out, so a second call
/// finds nothing.
fn record_active_on_exit(_app: &AppHandle, state: &AppState) {
    let Some(period) = state.timer.lock().stop() else {
        return;
    };

    // Bounded rather than blocking: the write happens off-thread and exit
    // proceeds regardless of whether it lands.
    let dir = state.data_dir.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(log::append(&dir, &period));
    });

    match rx.recv_timeout(EXIT_WRITE_TIMEOUT) {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => eprintln!("could not record the active period on exit: {e}"),
        Err(_) => eprintln!("timed out recording the active period on exit"),
    }
}

// --- menu events ---------------------------------------------------------

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    let id = event.id().0.as_str();

    match id {
        tray::id::START_WORK | tray::id::START_REST => {
            let kind = if id == tray::id::START_WORK {
                PeriodKind::Work
            } else {
                PeriodKind::Rest
            };
            // Replacing an active period returns it so it can be logged as
            // aborted. It is never discarded.
            let displaced = state.timer.lock().start(kind);
            finish(app, &state, displaced, false);
            state.nudge();
        }
        tray::id::PAUSE => {
            state.timer.lock().pause();
            state.nudge();
        }
        tray::id::RESUME => {
            state.timer.lock().resume();
            state.nudge();
        }
        tray::id::STOP => {
            // A stop that arrives after the deadline resolves as a completion,
            // so this can legitimately produce a completion notification.
            let finished = state.timer.lock().stop();
            finish(app, &state, finished, true);
            state.nudge();
        }
        tray::id::RENAME => {
            show_rename(app);
            return;
        }
        tray::id::OPEN_CSV => {
            open_current_csv(app, &state);
            return;
        }
        tray::id::REVEAL => {
            reveal_data_folder(app, &state);
            return;
        }
        tray::id::QUIT => {
            record_active_on_exit(app, &state);
            app.exit(0);
            return;
        }
        _ => return,
    }

    refresh(app, &state);
}

// --- refresh loop --------------------------------------------------------

fn spawn_refresh_loop(app: AppHandle, state: Arc<AppState>, rx: Receiver<()>) {
    std::thread::spawn(move || loop {
        let running = matches!(state.snapshot().phase, timer::Phase::Running);

        // Park entirely while idle or paused: nothing is counting down, and
        // this is a laptop menu bar app.
        let alive = if running {
            !matches!(
                rx.recv_timeout(Duration::from_secs(1)),
                Err(RecvTimeoutError::Disconnected)
            )
        } else {
            rx.recv().is_ok()
        };
        if !alive {
            break;
        }

        // Completion is detected here and fires exactly once, because resolving
        // takes the state out.
        let finished = state.timer.lock().tick();
        finish(&app, &state, finished, true);
        refresh(&app, &state);
    });
}

// --- headless failure escape hatch ---------------------------------------

fn show_info_window(app: &AppHandle, message: &str) {
    if let Some(w) = app.get_webview_window(INFO_WINDOW) {
        #[cfg(target_os = "macos")]
        {
            let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        }
        let _ = w.emit("info:message", message.to_string());
        let _ = w.show();
        let _ = w.set_focus();
    }
}

const TRAY_HELP: &str = "Pomodoro could not create its tray icon.\n\n\
On Linux this usually means no system tray is available. GNOME requires the \
AppIndicator shell extension, and the libayatana-appindicator package must be \
installed.\n\n\
The timer cannot be controlled without a tray icon. Quit from here, install the \
prerequisite, and start Pomodoro again.";

// --- setup ---------------------------------------------------------------

fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn wants_window() -> bool {
    // Escape hatch for desktops that create the icon successfully but never
    // render it, where the app would otherwise be invisible and unquittable.
    std::env::args().any(|a| a == "--window")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            // Two processes appending to one CSV would interleave rows. There
            // is no window to focus and no way to open a tray menu
            // programmatically, so the running instance just says so.
            let _ = app
                .notification()
                .builder()
                .title("Pomodoro is already running")
                .body("Look for its icon in the tray or menu bar.")
                .show();
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            get_name,
            set_name,
            hide_rename,
            snapshot
        ])
        .setup(|app| {
            let handle = app.handle().clone();

            // No Dock icon: this is a menu bar app, not a windowed one.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = resolve_data_dir(&handle);
            let (tx, rx) = mpsc::channel();

            let mut t = Timer::new(Arc::new(SystemClock::new()));
            // Sticky names would be pointless if a restart cleared them.
            t.restore_name(name_store::load(&data_dir));

            let state = Arc::new(AppState {
                timer: Mutex::new(t),
                data_dir,
                wake: tx,
            });
            app.manage(state.clone());
            let _ = STATE.set(state.clone());

            let snap = state.snapshot();
            let tray_result = TrayIconBuilder::with_id(tray::TRAY_ID)
                .icon(tray::icon_for(snap.phase, snap.kind))
                .menu(&tray::build_menu(&handle, &snap)?)
                .show_menu_on_left_click(true)
                .on_menu_event(on_menu_event)
                .build(app);

            match tray_result {
                Ok(tray) => tray::set_template(&tray),
                Err(e) => {
                    // Running on with no tray and no window would leave a
                    // process the user can neither see nor quit.
                    eprintln!("tray icon could not be created: {e}");
                    show_info_window(&handle, TRAY_HELP);
                }
            }

            if wants_window() {
                show_info_window(
                    &handle,
                    "Pomodoro is running in the tray. Use the tray icon to start a period.",
                );
            }

            spawn_refresh_loop(handle.clone(), state.clone(), rx);

            // Logout and shutdown must record an in-progress period too, not
            // just an explicit Quit.
            let sig_handle = handle.clone();
            let _ = ctrlc::set_handler(move || {
                if let Some(s) = STATE.get() {
                    record_active_on_exit(&sig_handle, s);
                }
                sig_handle.exit(0);
            });

            refresh(&handle, &state);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Closing a window must not quit a tray app.
                api.prevent_close();
                let app = window.app_handle().clone();
                if window.label() == RENAME_WINDOW {
                    hide_rename_window(&app);
                } else {
                    let _ = window.hide();
                    #[cfg(target_os = "macos")]
                    {
                        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                if let Some(state) = STATE.get() {
                    record_active_on_exit(app, state);
                }
            }
        });
}

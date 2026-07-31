//! Tray icon and menu.
//!
//! Two rules from the design shape everything here:
//!
//! 1. The icon must convey state on its own. Linux desktops routinely drop the
//!    text label, so a label is an enhancement and never the only signal.
//! 2. The menu is rebuilt and reinstalled on every state change rather than
//!    mutated in place, because some DBus tray implementations cache stale
//!    items.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIcon;
use tauri::{AppHandle, Runtime};

use crate::timer::{format_mmss, truncate_label, Phase, Snapshot, TRAY_LABEL_BUDGET};

pub const TRAY_ID: &str = "pomodoro";

pub mod id {
    pub const START_WORK: &str = "start_work";
    pub const START_REST: &str = "start_rest";
    pub const PAUSE: &str = "pause";
    pub const RESUME: &str = "resume";
    pub const STOP: &str = "stop";
    pub const RENAME: &str = "rename";
    pub const OPEN_CSV: &str = "open_csv";
    pub const REVEAL: &str = "reveal";
    pub const QUIT: &str = "quit";
}

/// Icons differ by shape, not colour, so they stay distinguishable in
/// monochrome tray themes and to colour-blind users.
pub fn icon_for(phase: Phase, kind: Option<crate::timer::PeriodKind>) -> Image<'static> {
    use crate::timer::PeriodKind;
    match (phase, kind) {
        (Phase::Idle, _) => tauri::include_image!("./icons/tray/idle@2x.png"),
        (Phase::Paused, _) => tauri::include_image!("./icons/tray/paused@2x.png"),
        (Phase::Running, Some(PeriodKind::Rest)) => {
            tauri::include_image!("./icons/tray/rest@2x.png")
        }
        (Phase::Running, _) => tauri::include_image!("./icons/tray/work@2x.png"),
    }
}

/// The menu bar title: countdown plus a truncated name.
///
/// The countdown always stays fully visible; only the name is cut, because
/// menu bar width is shared with every other app on the system.
pub fn title_for(snap: &Snapshot) -> String {
    match snap.phase {
        Phase::Idle => String::new(),
        _ => {
            let time = snap
                .remaining_secs
                .map(|s| format_mmss(std::time::Duration::from_secs(s)))
                .unwrap_or_default();
            let name = truncate_label(&snap.label, TRAY_LABEL_BUDGET);
            format!("{time} {name}")
        }
    }
}

/// Builds the menu appropriate to the current state. Items are present only
/// when they apply, but every action is always reachable from here - nothing is
/// bound exclusively to a click gesture, because Linux desktops do not reliably
/// distinguish left from right click.
pub fn build_menu<R: Runtime>(app: &AppHandle<R>, snap: &Snapshot) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;

    // The full name, never truncated - the menu has no width pressure.
    let header = match snap.phase {
        Phase::Idle => snap.label.clone(),
        Phase::Running => format!(
            "{} - {}",
            snap.label,
            format_mmss(std::time::Duration::from_secs(
                snap.remaining_secs.unwrap_or(0)
            ))
        ),
        Phase::Paused => format!(
            "{} - {} (paused)",
            snap.label,
            format_mmss(std::time::Duration::from_secs(
                snap.remaining_secs.unwrap_or(0)
            ))
        ),
    };
    menu.append(&MenuItem::with_id(app, "header", header, false, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    match snap.phase {
        Phase::Idle => {
            menu.append(&MenuItem::with_id(
                app,
                id::START_WORK,
                "Start work",
                true,
                None::<&str>,
            )?)?;
            menu.append(&MenuItem::with_id(
                app,
                id::START_REST,
                "Start rest",
                true,
                None::<&str>,
            )?)?;
        }
        Phase::Running => {
            menu.append(&MenuItem::with_id(app, id::PAUSE, "Pause", true, None::<&str>)?)?;
            menu.append(&MenuItem::with_id(app, id::STOP, "Stop", true, None::<&str>)?)?;
        }
        Phase::Paused => {
            menu.append(&MenuItem::with_id(app, id::RESUME, "Resume", true, None::<&str>)?)?;
            menu.append(&MenuItem::with_id(app, id::STOP, "Stop", true, None::<&str>)?)?;
        }
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    // Available in every state, including idle: naming must not require a
    // running period.
    menu.append(&MenuItem::with_id(
        app,
        id::RENAME,
        "Rename task…",
        true,
        None::<&str>,
    )?)?;

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        id::OPEN_CSV,
        "Open this month's CSV",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        id::REVEAL,
        "Reveal data folder",
        true,
        None::<&str>,
    )?)?;

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, id::QUIT, "Quit", true, None::<&str>)?)?;

    Ok(menu)
}

/// Applies a snapshot to the tray.
///
/// The caller must already have released the timer lock: rebuilding the menu
/// from inside a menu callback that still holds it would deadlock the whole
/// app, and a deadlocked tray app has no window in which to show anything is
/// wrong.
pub fn apply<R: Runtime>(app: &AppHandle<R>, snap: &Snapshot) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let _ = tray.set_icon(Some(icon_for(snap.phase, snap.kind)));

    // On Linux many desktops silently drop this. That is normal operation,
    // not an error: the icon already carries the state.
    let title = title_for(snap);
    let _ = tray.set_title(if title.trim().is_empty() {
        None
    } else {
        Some(title)
    });

    if let Ok(menu) = build_menu(app, snap) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn set_template<R: Runtime>(tray: &TrayIcon<R>) {
    // macOS template images invert automatically for light and dark menu bars.
    #[cfg(target_os = "macos")]
    let _ = tray.set_icon_as_template(true);
    #[cfg(not(target_os = "macos"))]
    let _ = tray;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::PeriodKind;

    fn snap(phase: Phase, kind: Option<PeriodKind>, secs: Option<u64>, label: &str) -> Snapshot {
        Snapshot {
            phase,
            kind,
            remaining_secs: secs,
            name: None,
            label: label.to_string(),
        }
    }

    #[test]
    fn idle_shows_no_title() {
        let s = snap(Phase::Idle, None, None, "Work");
        assert_eq!(title_for(&s), "");
    }

    #[test]
    fn running_shows_countdown_and_name() {
        let s = snap(
            Phase::Running,
            Some(PeriodKind::Work),
            Some(18 * 60 + 42),
            "Write specs",
        );
        assert_eq!(title_for(&s), "18:42 Write specs");
    }

    #[test]
    fn long_name_is_truncated_but_the_countdown_survives_intact() {
        let s = snap(
            Phase::Running,
            Some(PeriodKind::Work),
            Some(18 * 60 + 42),
            "Write the specification document for the tray",
        );
        let t = title_for(&s);
        assert!(t.starts_with("18:42 "), "countdown must stay whole: {t}");
        let name = t.strip_prefix("18:42 ").unwrap();
        assert_eq!(name.chars().count(), TRAY_LABEL_BUDGET);
        assert!(name.ends_with('…'));
    }

    #[test]
    fn unnamed_period_shows_its_fallback_label() {
        let s = snap(Phase::Running, Some(PeriodKind::Rest), Some(300), "Rest");
        assert_eq!(title_for(&s), "05:00 Rest");
    }
}

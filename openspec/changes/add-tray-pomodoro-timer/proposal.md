## Why

There is no application yet. This change delivers the foundation: a tray-resident
Pomodoro timer that can start and finish work and rest periods without ever
opening a window.

The tray is the whole point of the product. A Pomodoro timer that needs a visible
window defeats its purpose, because the window either steals focus or gets buried
behind the work it is supposed to be timing. Everything else planned for this app
(naming a session, logging sessions to CSV) is meaningless until there is a
reliable timer to attach it to.

## What Changes

- The app launches directly into the tray / menu bar with no visible window and
  no dock or taskbar entry.
- A tray menu offers: start a work period, start a rest period, pause/resume,
  and stop the current period.
- The timer is wall-clock based, so it stays correct across system sleep.
- The tray icon changes appearance per state (idle / working / resting / paused),
  so state is readable on Linux desktops that ignore text labels.
- On macOS the remaining time is additionally rendered as menu bar text.
- A desktop notification fires when a period ends.
- Timer state lives in the Rust backend, not in the webview, because no webview
  is guaranteed to be running.

Durations are fixed constants in this change: 25 minutes for work, 5 minutes for
rest. User-configurable durations are deliberately deferred.

## Capabilities

### New Capabilities

- `tray-control`: the tray icon and its menu - presence, per-state appearance,
  menu contents, and the platform differences between macOS and Linux.
- `session-timer`: the work/rest period state machine, wall-clock timekeeping,
  and correct behavior across system sleep and wake.
- `session-notifications`: end-of-period desktop notification.

### Modified Capabilities

None. This is the first change in the project.

## Impact

- `src-tauri/` - new modules for tray setup, timer state, and notifications.
  Adds the `tauri-plugin-notification` dependency.
- `src-tauri/tauri.conf.json` - the scaffold's default 800x600 window must stop
  auto-showing; bundle gains tray icon assets.
- `src/` - largely unused by this change. The Vite frontend stays scaffold-only
  until the change that introduces the rename window.
- macOS: requires setting the activation policy to Accessory to suppress the
  dock icon.
- Linux: requires `libayatana-appindicator`. GNOME users must install the
  AppIndicator shell extension or the icon will not appear at all.

## Non-goals

- Configurable durations, long breaks, or a 4-pomodoro cycle.
- Naming a session (separate change: `add-task-naming`).
- Persisting sessions or CSV output (separate change: `add-session-csv-log`).
- Auto-starting the next period when one ends. The user starts each period.
- Any history or statistics UI.
- Windows support.
- Launch-at-login.

## 1. Project shape and dependencies

- [x] 1.1 Enable the `tray-icon` and `image-png` features on the `tauri`
      dependency; without them `TrayIconBuilder` and PNG icon loading are not
      compiled in.
- [x] 1.2 Add `tauri-plugin-notification`, `chrono` (with `clock`), and
      `parking_lot`. Use `chrono` rather than `time`, whose `now_local()` fails
      on Unix in a multithreaded process.
- [x] 1.3 Replace the scaffold placeholders in `Cargo.toml`: `authors = ["you"]`
      and `description = "A Tauri App"`.
- [x] 1.4 Set `productName` to `Pomodoro`, and change the default window in
      `tauri.conf.json` so it does not auto-show (`"visible": false`) and is not
      created on startup.
- [x] 1.5 Configure the macOS bundle so the app runs as an accessory: set
      `ActivationPolicy::Accessory` in the Rust setup hook so no Dock icon
      appears.
- [x] 1.6 Prevent the app from exiting when the last window closes, so closing a
      window leaves the tray running.

## 2. Tray icon assets

- [x] 2.1 Create four tray icons - a tomato in idle, work running, rest running,
      and paused states. The silhouette stays constant so the app is
      recognisable; the states differ by fill and by what is knocked out of the
      body, never by color alone.
- [x] 2.2 Export macOS template variants (monochrome with alpha) so the icons
      invert correctly in light and dark menu bars.
- [x] 2.3 Embed the icons with `include_image!` rather than bundle resources, so
      the same path resolution works in `tauri dev` and in a bundled app.
- [x] 2.4 Manual verification: render all four icons side by side in a single
      color and confirm each is distinguishable from the other three.

## 3. Timer core (Rust, no UI)

- [x] 3.1 Define `PeriodKind` (`Work`, `Rest`) and `TimerState`
      (`Idle`; `Running { kind, ends_at, started_at, ran_for }`;
      `Paused { kind, remaining, started_at, ran_for }`), with work and rest
      durations as named constants in one module.
- [x] 3.2 Track `ends_at` on the wall clock and `ran_for` from a monotonic
      instant, so a clock jump cannot fabricate recorded working time.
- [x] 3.3 Implement `start(kind)`, `pause()`, `resume()`, and `stop()`
      transitions, where `start` on an active period replaces it, and `started_at`
      is preserved across pause, resume, and rename.
- [x] 3.4 Implement `remaining()` deriving time from `ends_at` minus now, never
      from an accumulated counter.
- [x] 3.5 Implement completion detection that reports the period's stored
      `ends_at` as the completion instant, not the instant of detection.
- [x] 3.6 Make a stop issued after `ends_at` has passed resolve as completion at
      the deadline, and ensure a period resolves exactly once when a stop and the
      deadline race.
- [x] 3.7 Clamp accumulated running time so it is monotonic and never negative
      across any clock change.
- [x] 3.8 Store the state in Tauri managed state behind a mutex so it is owned by
      the backend and independent of any window. Start `Idle` on every launch;
      no period is restored from a previous run.

## 4. Timer core tests

- [x] 4.1 Unit test each state transition, including start-replaces-active and
      that pause, resume, and stop are no-ops or rejected from `Idle`.
- [x] 4.2 Unit test that pause stores remaining duration and resume recomputes
      the deadline, with 10 pause/resume cycles drifting under one second.
- [x] 4.3 Unit test the sleep-past-deadline case using an injectable clock:
      advance the clock 3 hours and assert completion is reported at the original
      deadline and the period duration is not 3 hours.
- [x] 4.4 Unit test that a paused period never completes regardless of elapsed
      wall-clock time.
- [x] 4.5 Unit test forward and backward clock jumps: neither extends the period
      indefinitely nor adds the jump to accumulated running time.
- [x] 4.6 Unit test that `started_at` survives pause, resume, and rename, and
      that `ran_for` excludes paused intervals.
- [x] 4.7 Unit test that a stop arriving after the deadline resolves as completed.

## 5. Tray wiring

- [x] 5.1 Build the tray icon on startup and register a menu builder that
      produces items appropriate to the current state.
- [x] 5.2 Rebuild and reinstall the whole menu on every state transition rather
      than mutating items in place.
- [x] 5.3 Adopt the snapshot-then-release lock discipline: copy state out under
      the mutex, drop the guard, and only then update icon, title, or menu. No
      tray or webview call may run while the lock is held.
- [x] 5.4 Wire each menu item to its timer transition and update the icon to the
      matching state appearance.
- [x] 5.5 Add a Quit item that exits the process and removes the tray icon.
- [x] 5.6 Ensure no action is bound exclusively to a click gesture; on macOS,
      optionally open the menu on left-click as a convenience only.

## 6. Headless-failure escape hatch

- [x] 6.1 Detect tray icon creation failure and show an explanatory window naming
      the platform prerequisite instead of continuing headless.
- [x] 6.2 Add a command-line flag that starts the app with a visible window from
      which it can be quit, for desktops that create the icon but render nothing.
- [ ] 6.3 Manual verification: force tray creation to fail and confirm the app is
      visible and quittable without a terminal.

## 7. Display refresh loop

- [x] 7.1 Add a one-second background task that recomputes remaining time and
      refreshes the icon and label; ensure missed ticks cannot corrupt state.
- [x] 7.2 Stop ticking while `Idle` and while `Paused`, since nothing changes in
      either state and this is a laptop menu bar app.
- [x] 7.3 Set the `MM:SS` tray title while running or paused, and clear it when
      idle.
- [x] 7.4 Treat a label that the Linux desktop ignores as normal operation - do
      not log an error or retry.
- [x] 7.5 Have the refresh loop detect a passed deadline and trigger completion
      exactly once, guarding against repeat firing on subsequent ticks.

## 8. Notifications

- [x] 8.1 Fire a notification on period completion naming the period kind, and
      only on natural completion - never on stop or pause.
- [x] 8.2 Include the period's actual end time in the notification text so a
      period that expired during suspend is not implied to have just ended.
- [x] 8.3 Handle denied notification permission without crashing or blocking, and
      confirm the icon still returns to idle.

## 9. Cross-platform verification

- [ ] 9.1 Manual verification on macOS: icon appears in the menu bar, no Dock
      icon, countdown text updates each second, menu items match each state.
- [ ] 9.2 Manual verification on Linux (a DE with a working tray, such as KDE):
      icon appears, menu opens, all transitions reachable, app survives a label
      being ignored.
- [ ] 9.3 Manual verification of real system sleep on macOS: start a work period,
      sleep the machine past the deadline, wake, and confirm the completion time
      is the original deadline.
- [x] 9.4 Replace the create-tauri-app boilerplate `README.md` with real content,
      documenting that GNOME requires the AppIndicator shell extension and that
      Linux requires `libayatana-appindicator`, including the symptom when it is
      missing (no icon at all) and the window flag escape hatch.

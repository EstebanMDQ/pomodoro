## Context

The repository is a fresh `create-tauri-app` scaffold (Tauri 2, TypeScript,
Vite, vanilla DOM). Nothing product-specific exists yet.

The defining constraint is that this app is tray-first. A Tauri app normally
centers on a webview window; here the window is incidental and usually absent.
That inverts the usual Tauri architecture and drives most decisions below.

The second constraint is that "the tray" means two genuinely different things:

- macOS `NSStatusItem`: reliable, supports a text title next to the icon.
- Linux StatusNotifierItem/AppIndicator over DBus: availability depends on the
  desktop environment. GNOME ships no tray host at all without a third-party
  shell extension. Text labels are honored by some DEs and dropped by others.
  Left-click and right-click are not reliably distinguishable.

## Goals / Non-Goals

**Goals:**

- Start, pause, resume, and stop work and rest periods entirely from the tray.
- Remain correct when the machine sleeps mid-period.
- Convey timer state through the icon alone, so the app is usable on desktops
  that render no text.
- Keep all timer state in Rust so behavior does not depend on a live webview.

**Non-Goals:**

- Configurable durations, long-break cycles, auto-advance to the next period.
- Session naming, persistence, CSV output, statistics.
- Supporting desktop environments with no StatusNotifierItem host. GNOME without
  the AppIndicator extension is a documented prerequisite, not a supported path.
- Sub-second timer precision. One-second display granularity is sufficient.

## Decisions

### Timer state lives in Rust, not in the webview

The webview is closed almost all of the time. Any state held in TypeScript would
be destroyed whenever the user closes the rename or history window, and a timer
that resets when a window closes is broken.

The backend owns a `TimerState` guarded by a mutex in Tauri's managed state.
Windows, when they exist, are pure views: they query current state on open and
receive updates via events. This also means the frontend can be rebuilt or
replaced without touching timer correctness.

### Wall-clock deadlines, not tick counting

Storing "seconds remaining" and decrementing on a 1-second interval is wrong,
because the interval does not fire while the machine is suspended. A 25-minute
pomodoro started before a 3-hour sleep would report 24 minutes remaining on wake.

Instead the running state stores an absolute `ends_at: OffsetDateTime`, computed
once at start. Remaining time is always derived as `ends_at - now`. The 1-second
interval exists only to refresh the icon and label; if it misses ticks, nothing
breaks.

Consequence, stated explicitly: if the machine sleeps past `ends_at`, the period
is treated as having completed at `ends_at`, not at wake time. The completion
notification fires on wake, late, and the app must not pretend the period ran
until wake. This matters because the recorded end time will later feed the CSV
log, where a 3-hour "pomodoro" would be a lie.

### Two clocks, because neither one alone is correct

Wall-clock deadlines survive suspend but are vulnerable to the clock itself
moving: an NTP correction or a manual change shifts `ends_at` relative to real
elapsed time. A backwards jump silently extends the pomodoro; a forwards jump
completes it instantly and would record time that was never worked.

A monotonic clock is immune to jumps but has the opposite defect: it stops during
suspend on macOS (`CLOCK_UPTIME_RAW`) and with `CLOCK_MONOTONIC` on Linux, which
is exactly the case the wall clock exists to handle. `CLOCK_BOOTTIME` continues
across suspend on Linux but has no portable macOS equivalent.

So both are used, for different jobs:

- The **wall clock** owns `ends_at` and therefore the countdown and completion.
  This keeps sleep behavior correct, which is the case that actually happens
  daily.
- A **monotonic instant** owns accumulated running time, which is what gets
  written to the CSV. This keeps the recorded duration honest when the clock
  jumps, and it is clamped to be monotonic and non-negative regardless.

The residual defect is accepted and stated: a large clock jump can still make a
period end early or late, because the deadline is wall-clock based. What it
cannot do is fabricate hours of recorded work.

### Time formatting uses `chrono`, not `time`

`time`'s `OffsetDateTime::now_local()` returns `Err(IndeterminateOffset)` on Unix
in any multithreaded process, a deliberate soundness fix rather than a bug. Tauri
is already multithreaded before the setup hook runs, so every local timestamp
would fail. The workaround - capturing the offset once on the main thread at
startup - produces wrong timestamps after a daylight-saving transition in an app
designed to run for weeks.

`chrono` with the `clock` feature resolves the local offset per call, so DST
transitions are handled correctly for a long-running process. That matters
because the timestamps are the entire value of the CSV.

### Snapshot state under the lock, then touch the tray

The one-second tick, the tray menu callbacks, and the timer commands all contend
for the same mutex, and a state transition rebuilds the tray menu. Rebuilding the
menu while holding the lock, from a callback that already holds it, deadlocks the
whole application - and a deadlocked tray app has no window in which to show that
anything is wrong.

The rule is therefore: acquire the lock, copy out a plain snapshot struct,
release the lock, and only then update the icon, title, and menu. No tray or
webview call ever happens while the lock is held.

### Pause stores remaining duration, not a paused timestamp

While paused there is no meaningful deadline, so the paused state stores
`remaining: Duration` instead of `ends_at`. Resuming recomputes
`ends_at = now + remaining`. This keeps the running state a single-field
invariant and avoids accumulating drift across repeated pause/resume cycles.

### The icon carries state; text is an enhancement

Four distinct tray icons: idle, working, resting, paused. They must differ in
shape or fill, not only in color, so they remain distinguishable in monochrome
tray themes and for color-blind users.

On macOS, `set_title` additionally renders `MM:SS` next to the icon. On Linux the
same call is made but its effect is not relied upon - the code treats a dropped
label as normal, not as an error. This is why the icon must be sufficient alone.

### Every action lives in the tray menu

Because left/right click cannot be distinguished reliably across Linux DEs, no
action is bound exclusively to a click gesture. On macOS a left-click may open
the menu as a convenience, but the menu remains the complete interface.

### Menu is rebuilt on state change, not mutated

Some DBus tray implementations handle in-place menu item mutation poorly and
cache stale labels. Rebuilding and re-setting the whole menu on each state
transition is slightly wasteful and far more predictable. State transitions
happen at most a few times per hour, so cost is irrelevant.

## Risks / Trade-offs

- **GNOME shows nothing without the AppIndicator extension.** This is the single
  largest adoption risk on Linux and cannot be fixed from inside the app. Worse
  than cosmetic: an accessory-policy app with no visible tray icon and no window
  cannot be quit except from a terminal, so a first-run failure strands a process
  the user cannot see or stop. Mitigated by failing loudly when tray creation
  errors, and by a window flag as an escape hatch when creation succeeds but the
  desktop renders nothing. Neither fully solves it, because a tray host that
  silently drops the icon is indistinguishable from one that works.

- **Late notification after long sleep.** A period that expired during suspend
  notifies on wake, which may be hours late and will feel like a bug. Mitigation:
  the notification states the actual end time rather than implying "just now".

- **Rebuilding the menu can close it if open.** On some DEs, replacing the menu
  while the user has it open dismisses it. Accepted; state changes are almost
  always user-initiated from that menu, which closes it anyway.

- **macOS Accessory activation policy removes the dock icon.** Consequence: there
  is no dock route to reopen the app, and a user who cannot see the menu bar item
  has no way to reach it. Accepted for now; a CLI or re-launch is the escape
  hatch.

- **Fixed durations will not survive contact with users.** Hardcoding 25/5 keeps
  this change small, but a settings change is near-certain to follow. Mitigation:
  define durations as named constants in one module so the later change is a
  narrow edit rather than a refactor.

- **Notification permission on macOS.** The first notification triggers a system
  permission prompt. If denied, end-of-period feedback silently disappears while
  the timer keeps working. The icon state change is the fallback signal.

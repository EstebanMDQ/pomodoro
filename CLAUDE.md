# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A tray-resident Pomodoro timer for macOS and Linux, built with Tauri 2.
Session history is stored as CSV files - there is no database.

As of now the repository contains the Tauri scaffold plus three OpenSpec change
proposals. No product code has been written yet.

## Commands

```bash
npm run tauri dev        # run the app (builds Rust + starts Vite on :1420)
npm run build            # typecheck (tsc) + build frontend only
npm run tauri build      # produce a distributable bundle

cd src-tauri && cargo check    # fast Rust typecheck
cd src-tauri && cargo test     # run Rust tests
cd src-tauri && cargo test timer::tests::pause_resume_does_not_drift   # single test
cd src-tauri && cargo clippy   # lint
```

There is no frontend test runner and no JS linter configured. `tsc` runs as part
of `npm run build`, so that is the only frontend check.

Linux builds additionally require `libayatana-appindicator` and WebKitGTK dev
packages.

## OpenSpec workflow

This project is spec-driven. Proposals live in `openspec/changes/<name>/` as four
artifacts: `proposal.md` (why/what), `design.md` (how + trade-offs),
`specs/<capability>/spec.md` (requirements and scenarios), `tasks.md` (steps).

```bash
openspec list                      # list changes
openspec status --change <name>    # artifact completion
openspec validate <name> --strict  # validate before considering a change done
openspec archive <name>            # after implementation, folds deltas into openspec/specs/
```

Two things that will bite you:

- `openspec validate --strict` requires the word SHALL or MUST **on the first
  line** of a requirement's body. Wrapping the sentence so SHALL lands on line
  two fails validation with a confusing message.
- Project-wide constraints for artifact generation live in `openspec/config.yaml`
  under `context:` and `rules:`. Read it before authoring a new change; it
  encodes the platform constraints below so they do not have to be rediscovered.

Current changes, in dependency order:

1. `add-tray-pomodoro-timer` - tray icon, menu, work/rest state machine, notifications
2. `add-task-naming` - naming the current session, rename window
3. `add-session-csv-log` - CSV persistence and monthly files

## Architecture

### Timer state lives in Rust, never in the webview

This is the single most important rule and it inverts normal Tauri practice. The
app is tray-first: no window is shown at startup, and windows are closed almost
all of the time. Any state held in TypeScript is destroyed when its window
closes, so a timer living there would reset whenever the user dismissed a dialog.

The Rust backend owns `TimerState` in Tauri managed state behind a mutex.
Windows are pure views - they query state on open and receive events. Never move
timer, name, or logging state into `src/`.

### Two clocks, each for a different job

**Wall clock owns `ends_at`** - the deadline, countdown, and completion. A running
period stores an absolute `ends_at` computed once at start; remaining time is
always `ends_at - now`. The one-second interval exists only to refresh the icon
and label, and missing ticks must not affect correctness.

The reason is system sleep. A decrementing counter does not run while suspended,
so a pomodoro started before a three-hour sleep would report nearly full time
remaining on wake. Corollary: a period whose deadline passed during suspend
completed **at its deadline**, not at wake time - and it must be recorded that
way, or the CSV gets three-hour pomodoros.

**A monotonic instant owns accumulated running time** (`ran_for`), which is what
reaches the CSV. The wall clock can jump - NTP, manual change - and a jump must
never be able to fabricate recorded work. `ran_for` is clamped monotonic and
non-negative.

Use `chrono` with the `clock` feature, not `time`. `time`'s `now_local()` returns
`Err(IndeterminateOffset)` on Unix in any multithreaded process, and Tauri is
multithreaded before the setup hook runs.

Paused state stores `remaining: Duration` instead of `ends_at`, so resume
recomputes the deadline and repeated pause/resume cannot drift. `started_at`
never changes across pause, resume, or rename.

### Snapshot under the lock, then touch the tray

The 1s tick, tray menu callbacks, and timer commands all contend for one mutex,
and a state transition rebuilds the tray menu. Rebuilding the menu while holding
the lock, from a callback that already holds it, deadlocks the app - and a
deadlocked tray app has no window in which to show anything is wrong.

Acquire the lock, copy out a plain snapshot, release, *then* update icon, title,
or menu. Never call into the tray or a webview while holding the lock.

### The tray is two different technologies

macOS `NSStatusItem` is reliable and renders text next to the icon. Linux uses
StatusNotifierItem/AppIndicator over DBus, where:

- GNOME has no tray host at all without a third-party shell extension.
- Text labels are honored by some desktop environments and silently dropped by
  others. A dropped label is normal operation, not an error to log or retry.
- Left-click and right-click are not reliably distinguishable.

Three rules follow, and they are requirements in the specs, not preferences:
the icon must convey state on its own (differing by shape or fill, not color
alone); every action must be reachable from the tray menu with none bound
exclusively to a click gesture; and the menu is rebuilt and reinstalled on state
change rather than mutated in place, because some DBus implementations cache
stale menu items.

Consequence worth knowing: with `ActivationPolicy::Accessory` and no tray icon,
the app has *no* user-reachable interface and can only be killed from a terminal.
Hence the fail-loudly-on-tray-creation-error path and the window escape-hatch
flag. Do not remove them.

Tauri gotchas that cost real time here: `TrayIconBuilder` needs the `tray-icon`
Cargo feature and PNG loading needs `image-png` - neither is on by default.
`src-tauri/capabilities/default.json` is scoped to `"windows": ["main"]`, so any
new window needs its label added to a capability or its IPC calls are rejected
at runtime with a confusing error.

### CSV is the source of truth

There is no database and no export step. Rows are appended to
`sessions-YYYY-MM.csv` in the platform app data directory, so "this month's
report" is just this month's file.

Columns: `started_at, ended_at, kind, name, status, duration_seconds,
paused_seconds`.

- **`duration_seconds` is measured, not derived.** It is real running time
  excluding pauses, and it is authoritative. The timestamps *bracket* the period
  rather than measure it; `paused_seconds` accounts for the gap so the four
  columns reconcile. A 25-minute pomodoro paused over lunch must not record as 55
  minutes of work.
- Files are partitioned by period **start** time. A period crossing midnight on
  the last day of a month belongs to the old month, so that past files are final.
- Append, `sync_all`, close per row. Never hold the file open, never buffer rows
  across periods. Worst-case corruption is then a truncated final line. `flush`
  alone survives process kill but not power loss.
- Timestamps are RFC 3339 with the local UTC offset preserved - not UTC, and not
  naive local time, which is ambiguous across DST transitions.
- Every finished period is recorded, including ones stopped early, distinguished
  by a `status` column. Do not silently drop aborted sessions - and that includes
  quit and OS termination, which must record the active period before exiting.
- Single-instance is enforced because two processes appending to one file would
  interleave rows. This is a correctness prerequisite, not polish. A second
  launch notifies and exits; it cannot focus a window because there isn't one.

## Conventions

- TypeScript strict mode is on, along with `noUnusedLocals` and
  `noUnusedParameters`. Avoid `any`.
- In Rust, no `unwrap()` on anything touching file I/O or user data. A failed CSV
  write must notify the user and must not crash or stop the timer.
- Period durations are named constants in one module. They are hardcoded at 25
  and 5 minutes today specifically so a future settings change is a narrow edit.
- Anything tray-related needs a manual verification step; it cannot be unit
  tested. Timer logic should take an injectable clock so sleep and clock-jump
  cases are testable.

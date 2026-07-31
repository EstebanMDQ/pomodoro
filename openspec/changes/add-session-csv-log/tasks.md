## 1. Dependencies and single instance

- [x] 1.1 Add the `csv` crate for correct quoting and escaping, rather than
      formatting rows by hand.
- [x] 1.2 Add `tauri-plugin-single-instance`. Since there is no main window to
      focus, configure the second launch to post a notification saying the app is
      already running in the tray, then exit.
- [x] 1.3 Confirm `tauri-plugin-opener` is wired for opening a file and revealing
      a folder on both macOS and Linux.

## 2. Log module

- [x] 2.1 Define a `SessionRecord` struct with `started_at`, `ended_at`, `kind`,
      `name`, `status`, `duration_seconds`, and `paused_seconds`.
- [x] 2.2 Resolve the data directory from Tauri's app data path and create it if
      missing.
- [x] 2.3 Implement `path_for(started_at)` returning `sessions-YYYY-MM.csv`
      chosen by the period's start time, not its end time.
- [x] 2.4 Implement `append(record)` that opens in append mode, writes a header
      first if the file is new, writes one row, calls `sync_all`, and closes.
      `flush` alone does not survive power loss and the cost is irrelevant here.
- [x] 2.5 Serialize timestamps with `chrono` as RFC 3339, each carrying the UTC
      offset in effect at its own instant so a DST transition mid-period is
      represented correctly.
- [x] 2.6 Build the record from the period's `started_at` and `ran_for`, which
      the timer already tracks; derive `paused_seconds` as the wall-clock span
      minus running time.
- [x] 2.7 Clamp `duration_seconds` and `paused_seconds` at zero so a clock jump
      can never write a negative number.

## 3. Log module tests

- [x] 3.1 Test that a new monthly file gets exactly one header row and that
      subsequent appends add none.
- [x] 3.2 Test names containing commas and double quotes round-trip as exactly
      seven fields, and that a 200 character name is written and parsed intact.
- [x] 3.3 Test that a period starting 31 March 23:50 and ending 1 April 00:15
      lands in the March file and not the April one.
- [x] 3.4 Test that a negative computed duration is written as 0.
- [x] 3.5 Test the unnamed fallbacks produce `Work` and `Rest` by period kind.
- [x] 3.6 Test that `duration_seconds` excludes paused time, that
      `paused_seconds` accounts for the remainder, and that the two sum to the
      span between the timestamps.
- [x] 3.7 Test a period spanning a daylight-saving transition: each timestamp
      carries its own offset and the duration is real elapsed running time.

## 4. Wiring period lifecycle to the log

- [x] 4.1 Record a row with status `completed` when a period reaches its
      deadline, using the stored deadline as `ended_at` so a period that expired
      during sleep is not recorded as hours long.
- [x] 4.2 Record a row with status `aborted` when the user stops a period early,
      using its accumulated running time.
- [x] 4.3 Change period replacement so the displaced period is recorded as
      aborted rather than discarded, covering replacement of both running and
      paused periods.
- [x] 4.4 For a period stopped while paused, set `ended_at` to the stop instant
      and include the final pause in `paused_seconds`.
- [x] 4.5 Ensure pause, resume, and rename write no rows.
- [x] 4.6 Guard against double-writing a row if completion detection fires more
      than once for the same period.

## 5. Recording on exit

- [x] 5.1 Hook `RunEvent::ExitRequested` so the tray Quit action records an
      active period as `aborted` before the process exits.
- [x] 5.2 Install a termination signal handler so logout and shutdown take the
      same path.
- [x] 5.3 Bound the exit-time write so a failing or slow disk cannot prevent the
      application from quitting.
- [x] 5.4 Ensure quitting while idle writes nothing.
- [ ] 5.5 Manual verification: start a period, quit after two minutes, and
      confirm exactly one `aborted` row with roughly 120 seconds of duration.

## 6. Failure handling

- [x] 6.1 Handle append failure without crashing, without blocking, and without
      stopping the timer.
- [x] 6.2 Notify the user that a session could not be saved, naming the period.
      No dedicated tray state - that was deliberately left out of v1.
- [x] 6.3 Verify that after a failed write the user can still start a new period
      normally.

## 7. Tray menu access

- [x] 7.1 Add an item to open the current month's CSV in the system default
      application.
- [x] 7.2 Add an item to reveal the data folder in the system file manager.
- [x] 7.3 When no file exists for the current month, tell the user nothing is
      recorded yet without creating an empty file or raising an error dialog.
- [x] 7.4 Keep both items available in every timer state.

## 8. Verification

- [ ] 8.1 Manual verification on macOS: run a full work period, confirm the row
      lands in the correct monthly file with a correct local offset.
- [ ] 8.2 Manual verification that stopping early records an `aborted` row with
      the real elapsed duration.
- [ ] 8.3 Manual verification of a paused period: confirm `duration_seconds` and
      `paused_seconds` are separated correctly and sum to the timestamp span.
- [ ] 8.4 Manual verification that the resulting file opens cleanly in a
      spreadsheet, including a row whose name contains a comma and a quote.
- [ ] 8.5 Manual verification on Linux that the data path resolves under the
      XDG data directory and that both menu items work.
- [ ] 8.6 Manual verification that a second launch does not produce a second tray
      icon and does show the already-running notification.
- [ ] 8.7 Manual verification of the failure path by making the data directory
      read-only, then confirming the notification and that the timer still runs.

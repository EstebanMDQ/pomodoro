## Why

Without a record, the app tells you what you are doing now and forgets it a
second later. The point of tracking pomodoros is the trail they leave: what was
worked on, when, and for how long.

The requirement is a CSV of work and rest data covering the current month. Rather
than maintain a database and generate a CSV from it, the CSV *is* the database.
One append-only file per calendar month means "give me this month's CSV" needs no
export step - the file already exists, already complete, at a known path. That
removes an entire storage layer, and leaves the data greppable, openable in any
spreadsheet, and correctable in any text editor.

This change depends on `add-tray-pomodoro-timer` for period lifecycle events and
on `add-task-naming` for the name column.

## What Changes

- Every finished period appends one row to a monthly CSV, whether it completed
  naturally or was stopped early.
- Files are named `sessions-YYYY-MM.csv` in the platform application data
  directory, so the current month's file is the current month's report.
- Columns: `started_at`, `ended_at`, `kind`, `name`, `status`,
  `duration_seconds`, `paused_seconds`. Timestamps are RFC 3339 with the local
  UTC offset.
- `duration_seconds` is real running time, excluding pauses, and is the
  authoritative measure of work. `paused_seconds` accounts for the rest of the
  wall-clock span so the timestamps and the durations agree.
- `status` distinguishes `completed` from `aborted`, so stopped-early periods are
  recorded honestly and can be filtered out by whoever reads the file.
- A period stopped early records its actual elapsed time, not its intended
  duration.
- Starting a period while another is active now records the replaced period as
  aborted instead of silently discarding it.
- Quitting the app, or being terminated at logout, records an active period as
  aborted rather than discarding it.
- The tray menu gains items to open the current month's CSV and to reveal the
  data folder.
- A header row is written when a monthly file is first created.

## Capabilities

### New Capabilities

- `session-log`: the CSV format, monthly file partitioning, when rows are
  written, and how the log behaves when writing fails.

### Modified Capabilities

- `session-timer`: replacing an active period now records it as aborted rather
  than discarding it.
- `tray-control`: the tray menu gains items for opening the current month's CSV
  and revealing the data folder, and Quit now resolves an active period before
  exiting.

## Impact

- `src-tauri/` - a new log module owning file paths, header creation, row
  encoding, and append-with-flush. Adds a CSV writing dependency.
- Period completion and stop paths in the timer must emit a record.
- Adds the single-instance plugin, because two running copies appending to the
  same file would interleave rows.
- Adds the opener plugin for the open-CSV and reveal-folder menu items.
- Writes to the user's filesystem for the first time, so failure handling
  (missing directory, no permission, disk full) becomes a real concern.

## Non-goals

- Any statistics, totals, charts, or history UI inside the app. Reading the CSV
  is the spreadsheet's job.
- Editing or deleting past records from within the app.
- Export to other formats, or a combined multi-month file.
- Sync, backup, or cloud storage.
- Migration tooling if the column set later changes.
- A configurable file location.

## Context

The two prior changes produce period lifecycle events and a task name but persist
nothing. This change adds the app's first durable state and its first filesystem
writes.

The storage decision was made up front: CSV is the source of truth, not an export
format. That inverts the usual arrangement, where a database is authoritative and
CSV is a lossy view, and it constrains everything below - notably that the file
must stay valid and readable after a crash, and that a user hand-editing it in a
spreadsheet is a supported activity rather than an accident.

## Goals / Non-Goals

**Goals:**

- One row per finished period, appended durably at the moment it finishes.
- "This month's CSV" available with no export step.
- Honest records: stopped-early periods appear with their real elapsed time.
- A file that survives a crash mid-write without becoming unparseable.
- A file a human can open in a spreadsheet, edit, and save back.

**Non-Goals:**

- Querying, aggregation, statistics, or any in-app history view.
- Multi-month or cross-file reporting.
- Concurrent writers from multiple machines, sync, or backup.
- Schema migration tooling.

## Decisions

### One file per calendar month, partitioned by start time

`sessions-YYYY-MM.csv` in the platform app data directory. The requested
"current month" report is then simply the current month's file, which removes the
export step, the export UI, and the question of where exports go.

A period is filed by its **start** time. A pomodoro begun at 23:50 on the last day
of the month lands in the old month's file even though it ends in the new one.
The alternative - splitting or filing by end time - would mean the file for a
month could still gain rows after that month ended, which breaks the property
that makes this design worth having: last month's file is final.

The cost is that any cross-month analysis must read several files. That is a
spreadsheet's problem, not the app's, and it is a fair trade for never running an
export.

### Append and flush per row, never hold the file open

A few rows per hour makes write throughput irrelevant, so the safest option is
also affordable: open in append mode, write one row, flush, close. Nothing is
buffered across events, so a crash or a hard power loss can lose at most the row
currently being written.

Rows are written as a single buffered-then-written byte sequence so a partial
write is a truncated final line rather than interleaved fields. A truncated final
line is the one corruption mode a CSV reader recovers from gracefully, and the
one a human can fix by eye.

The file is not held open, which also means the user can move, edit, or delete it
between sessions without the app holding a stale handle.

### Column set: duration is measured, not derived

`started_at, ended_at, kind, name, status, duration_seconds, paused_seconds`

`duration_seconds` is **not** derivable from the timestamps, and this is the
point. It is the time the period actually spent running, excluding pauses, and it
is the authoritative measure of work done. A 25-minute pomodoro paused over a
30-minute lunch spans 55 minutes of wall clock, and recording that as 55 minutes
of work is the same class of lie as the three-hour pomodoro that the sleep
handling exists to prevent.

The timestamps therefore *bracket* the period rather than measure it. To keep
that from looking like a bug in the data, `paused_seconds` accounts for the
remainder, so the four columns are mutually consistent and a reader can verify
`ended_at - started_at ≈ duration_seconds + paused_seconds` rather than
discovering an unexplained gap.

Summing `duration_seconds` in a spreadsheet then gives real working time, which
is the primary question anyone opens this file to answer.

Accumulated running time is measured from a monotonic instant rather than by
subtracting wall-clock readings, so a clock jump cannot inflate it.

### RFC 3339 with local offset, not UTC and not naive local time

Naive local time is ambiguous across daylight-saving transitions: an hour repeats
each autumn, and two rows can be unorderable. Plain UTC is unambiguous but forces
the user to mentally convert every timestamp in a file that is meant to be read
directly.

RFC 3339 with the offset preserved gives both: unambiguous ordering and the local
wall-clock time the user actually experienced. It is also what spreadsheets and
`date` parse without help.

### Behavior across sleep and wake

This is the change where a wrong end instant becomes permanent, so the rule
established for the timer matters more here than anywhere else: a period whose
deadline passed during suspend completed **at its deadline**. The row's
`ended_at` is that deadline, not the wake time, and `duration_seconds` is the
period's real running time rather than the suspend span.

The write itself happens on wake, since no process runs while suspended. That
means a row's append time can be much later than its `ended_at`, and rows can
therefore be appended slightly out of `ended_at` order across a suspend. Nothing
depends on file order - the timestamps are the ordering - so this is left alone
rather than solved with sorting, which would mean rewriting files.

If the machine suspends and never resumes, the active period is lost. There is no
opportunity to write anything, and the exit-time recording path never runs. This
is the one unrecoverable case and it is accepted; the alternative is periodically
checkpointing an in-progress period, which would mean either mutating the last
row of the file or maintaining a second recovery file - a lot of machinery for a
laptop that never wakes up.

### Recording an active period at exit

Quitting with 24 minutes elapsed must not silently discard that time; that would
contradict the whole reason aborted sessions are recorded at all. The exit path
therefore resolves the active period as `aborted` before the process ends,
hooked into both the tray Quit action and an OS termination signal so that logout
and shutdown are covered too.

The write is bounded rather than blocking: if the log cannot be written, the app
still exits. A timer app that refuses to quit because a disk is full would be a
worse failure than the lost row.

Not covered: `SIGKILL`, power loss, and a panic. Nothing can be written in those
cases, and the period is simply lost.

### Status column rather than omitting aborted periods

Every finished period is recorded, with `status` set to `completed` or `aborted`.
Omitting aborted periods was rejected because it would make the file a bad time
record - time genuinely worked would vanish, and a 20-minute pomodoro abandoned at
minute 19 is more real work than most completed rests.

Filtering is the reader's choice, and a column makes that one spreadsheet filter.
Discarding is a decision the app cannot undo on the user's behalf.

### Unnamed periods write the literal `Work` or `Rest`

This duplicates information already in the `kind` column, and it makes a period
that was never named indistinguishable from one deliberately named "Work".

An empty `name` field would be lossless, since `kind` already carries the
distinction, and would filter more cleanly in a spreadsheet. It was not chosen
because the requested behavior was explicitly to default to work/rest, and
because an empty column reads as missing data to someone opening the file for the
first time, where `Work` reads as an answer.

Revisit if the ambiguity ever matters in practice. It is a one-line change and
old files stay readable either way.

### Header row written on file creation only

Written once when a monthly file does not yet exist. Present for spreadsheet
users, and the app never reads the file back, so it does not need to validate the
header. If a user reorders or renames columns in their own copy, that is their
file and their business.

### Single instance enforced

Two copies of the app appending to one file would interleave rows and produce
partially written lines that neither instance can detect. This is a prerequisite
for the append-and-sync design being safe, not an optional polish.

The plugin's usual callback focuses the existing main window, which does not
apply here: there is no window in normal operation, and neither platform allows
opening a tray menu programmatically. So the second launch simply exits and
posts a notification saying the app is already running in the tray. Silently
exiting with no feedback would look like the app failed to start.

## Risks / Trade-offs

- **Misclick noise.** Starting and immediately stopping a period writes a
  two-second aborted row. Over months these accumulate. A minimum-duration
  threshold was considered and rejected: it silently discards data the user asked
  to have recorded, and the `status` and `duration_seconds` columns already let a
  reader filter them in one step. Revisit only if the noise proves real in use.

- **The file is user-editable, which means user-breakable.** Hand-editing is a
  supported activity, so a user can save a malformed file from a spreadsheet -
  changed delimiters, reformatted dates, a stripped header. The app only appends
  and never parses, so it will keep working and keep appending well-formed rows
  to a file whose earlier rows are wrong. Accepted; this is the cost of the file
  being the interface.

- **A month-boundary period is filed by start time.** A user looking at a new
  month's file for a session they remember finishing that month will not find it.
  Documented behavior, and the alternative breaks file finality.

- **Clock changes corrupt durations.** Largely handled upstream: accumulated
  running time comes from a monotonic instant, so a jump cannot inflate
  `duration_seconds`. What a jump can still distort is `paused_seconds`, since it
  is reconciled against wall-clock timestamps. Both values are clamped at zero,
  because a negative duration breaks spreadsheet sums silently rather than
  loudly.

- **A failed write loses the period, and only a notification says so.** If the
  data directory is missing, read-only, or the disk is full, the append fails
  after the period is already over and unrecoverable. The user is notified; if
  they miss the notification, the loss is invisible until they next open the CSV.

  A dedicated tray state for this was considered and rejected for v1: it costs a
  fifth icon, an acknowledgment mechanism, and a state-machine branch, all for a
  case that requires a full or read-only disk. Reconsider if it ever fires in
  real use. What is not negotiable is that the failure must not crash the app,
  block the timer, or be swallowed into a log file nobody reads.

- **No migration path.** Adding a column later means monthly files with differing
  headers. Since files are already per-month and never read back by the app, new
  columns can simply start appearing in new months. Old files stay valid on their
  own terms. This is the main reason the per-month partition is worth more than
  it first appears.

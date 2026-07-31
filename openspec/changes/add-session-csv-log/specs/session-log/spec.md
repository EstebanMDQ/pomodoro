## ADDED Requirements

### Requirement: One row per finished period

The application SHALL append exactly one row to the session log when a period
finishes, whether it completed at its deadline or was stopped before it.

No row SHALL be written when a period is paused, resumed, or renamed.

#### Scenario: Completed work period is recorded
- **WHEN** a work period reaches its deadline
- **THEN** one row is appended with status `completed`

#### Scenario: Completed rest period is recorded
- **WHEN** a rest period reaches its deadline
- **THEN** one row is appended with kind `rest` and status `completed`

#### Scenario: Period stopped early is recorded
- **WHEN** the user stops a work period after 8 minutes of a 25 minute period
- **THEN** one row is appended with status `aborted`

#### Scenario: Pausing writes nothing
- **WHEN** a period is paused and later resumed
- **THEN** no row is appended for either action

#### Scenario: Renaming writes nothing
- **WHEN** the task name is changed during a running period
- **THEN** no row is appended

#### Scenario: Exactly one row per period
- **WHEN** a period completes
- **THEN** exactly one row exists for that period, not zero and not two

### Requirement: An active period is recorded when the application exits

The application SHALL record any active period as `aborted` before exiting, with
the running time it actually accumulated.

This SHALL apply to a quit initiated from the tray menu and to a termination
signal from the operating system at logout or shutdown.

Recording SHALL NOT delay exit indefinitely; if the row cannot be written
promptly the application SHALL still exit.

#### Scenario: Quitting with a work period running
- **WHEN** a work period has been running for 24 minutes and the user quits from the tray
- **THEN** a row is appended with status `aborted` and approximately 1440 seconds of duration
- **AND** the application then exits

#### Scenario: Quitting with a period paused
- **WHEN** a paused period is active and the user quits
- **THEN** a row is appended with status `aborted` and the running time it accumulated

#### Scenario: Quitting while idle
- **WHEN** the timer is idle and the user quits
- **THEN** no row is appended

#### Scenario: Termination signal at logout
- **WHEN** the operating system sends a termination signal while a period is running
- **THEN** the period is recorded as `aborted` before the process exits

#### Scenario: Exit is not blocked by a failing write
- **WHEN** the log cannot be written and the user quits with a period running
- **THEN** the application still exits rather than hanging

### Requirement: Row format

Each row SHALL contain the columns `started_at`, `ended_at`, `kind`, `name`,
`status`, `duration_seconds`, and `paused_seconds`, in that order.

`started_at` and `ended_at` SHALL be RFC 3339 timestamps carrying the local UTC
offset. `kind` SHALL be `work` or `rest`. `status` SHALL be `completed` or
`aborted`. `duration_seconds` and `paused_seconds` SHALL be non-negative
integers.

`duration_seconds` SHALL be the time the period actually spent running, excluding
paused time, and SHALL be the authoritative measure of work done.
`paused_seconds` SHALL account for the remainder of the wall-clock span, so that
`started_at`, `ended_at`, `duration_seconds`, and `paused_seconds` are mutually
consistent and the timestamps do not have to be read as a duration.

`name` SHALL be the task name in effect when the period finished, or `Work` or
`Rest` matching the period kind when no name is set.

Field values SHALL be quoted and escaped as required by CSV so that names
containing commas, quotes, or newlines do not corrupt the file.

#### Scenario: Timestamps carry the local offset
- **WHEN** a period is recorded in a timezone at UTC+02:00
- **THEN** its timestamps end with the `+02:00` offset rather than being stored as UTC or without an offset

#### Scenario: Unnamed work period falls back
- **WHEN** a work period with no task name is recorded
- **THEN** its `name` field is `Work`

#### Scenario: Unnamed rest period falls back
- **WHEN** a rest period with no task name is recorded
- **THEN** its `name` field is `Rest`

#### Scenario: Name containing a comma
- **WHEN** a period named `Write specs, then review` is recorded
- **THEN** the name is quoted so the row still parses as seven fields

#### Scenario: Name containing a quote character
- **WHEN** a period named `Fix the "urgent" bug` is recorded
- **THEN** the quote is escaped and the row still parses as seven fields

#### Scenario: Duration of a period stopped early
- **WHEN** a 25 minute work period is stopped after 8 minutes with no pauses
- **THEN** `duration_seconds` is approximately 480 and `paused_seconds` is 0

#### Scenario: Paused time is separated, not hidden
- **WHEN** a period runs 5 minutes, is paused 30 minutes, runs 5 more, and is stopped
- **THEN** `duration_seconds` is approximately 600
- **AND** `paused_seconds` is approximately 1800
- **AND** the two together account for the span between `started_at` and `ended_at`

#### Scenario: Durations never negative
- **WHEN** a system clock change would make a computed duration negative
- **THEN** the value is written as 0

#### Scenario: Clock jump is not recorded as work
- **WHEN** the system clock jumps forward 3 hours during a running period
- **THEN** `duration_seconds` does not include the 3 hour jump

### Requirement: End instant of a period stopped while paused

A period stopped while paused SHALL record `ended_at` as the instant of the stop,
and SHALL include the final pause in `paused_seconds`. The same applies when the
application exits with a paused period active.

#### Scenario: Stopping a long-paused period
- **WHEN** a period runs 10 minutes, is paused for 2 hours, and is then stopped
- **THEN** `ended_at` is the moment of the stop
- **AND** `duration_seconds` is approximately 600
- **AND** `paused_seconds` is approximately 7200

### Requirement: Monthly file partitioning

Session rows SHALL be written to a file named `sessions-YYYY-MM.csv` in the
platform application data directory.

A monthly file SHALL only ever receive rows for periods that began in that month.
The file is therefore selected by the period's start time, so a period that
begins in one month and ends in the next is written to the file of the month it
began in.

#### Scenario: Row goes to the current month's file
- **WHEN** a period starting in March 2026 is recorded
- **THEN** its row is appended to `sessions-2026-03.csv`

#### Scenario: Period spanning a month boundary
- **WHEN** a period starts at 23:50 on 31 March and ends at 00:15 on 1 April
- **THEN** its row is appended to `sessions-2026-03.csv`
- **AND** no row is appended to `sessions-2026-04.csv`

#### Scenario: New month creates a new file
- **WHEN** the first period of a new month is recorded and no file exists for that month
- **THEN** the file is created

#### Scenario: A period spanning a daylight-saving transition
- **WHEN** a period begins before a daylight-saving transition and ends after it
- **THEN** `started_at` and `ended_at` each carry the UTC offset in effect at their own instant
- **AND** `duration_seconds` reflects real elapsed running time, not the difference in wall-clock readings

### Requirement: Header row on file creation

When a monthly file is created, the application SHALL write a header row naming
the columns before any data row.

A header SHALL NOT be written to a file that already exists.

#### Scenario: Header written for a new month
- **WHEN** the first period of a month is recorded
- **THEN** the file begins with a header row naming the seven columns
- **AND** the period's row follows it

#### Scenario: No duplicate header on append
- **WHEN** a second period is recorded in the same month
- **THEN** its row is appended and no second header row is written

#### Scenario: Header not re-added after restart
- **WHEN** the application is restarted and another period is recorded in the same month
- **THEN** the existing file gains only the new data row

### Requirement: Durable append

Each row SHALL be appended and synced to disk as the period finishes, using a
sync that survives power loss and not only process termination. The application
SHALL NOT buffer completed rows in memory across periods.

The file SHALL NOT be held open between writes.

#### Scenario: Row survives power loss
- **WHEN** a period finishes and the machine loses power one second later
- **THEN** that period's row is present in the file

#### Scenario: Crash mid-write leaves a recoverable file
- **WHEN** the application is interrupted while writing a row
- **THEN** the damage is limited to a truncated final line
- **AND** all preceding rows remain parseable

#### Scenario: File is free between writes
- **WHEN** no period has finished recently
- **THEN** the user can move, rename, or delete the file without the application holding it open

### Requirement: Visible failure when writing fails

If appending a row fails, the application SHALL inform the user with a
notification naming the period that could not be saved. It SHALL NOT fail
silently, crash, or stop the timer.

#### Scenario: Data directory is not writable
- **WHEN** a period finishes and the data directory cannot be written
- **THEN** the user is notified that the session could not be saved
- **AND** the application keeps running and the timer remains usable

#### Scenario: Missing data directory is created
- **WHEN** a period finishes and the application data directory does not exist
- **THEN** the directory is created and the row is written

#### Scenario: Failure does not block the next period
- **WHEN** a write has failed and the user starts a new period
- **THEN** the new period starts normally

### Requirement: Single writing instance

The application SHALL permit only one running instance, so that no two processes
append to the same file.

A second launch SHALL exit without starting a second instance and SHALL show a
notification stating that the application is already running in the tray. It
SHALL NOT attempt to focus a window, because in normal operation there is none.

#### Scenario: Second launch is refused
- **WHEN** the application is already running and the user launches it again
- **THEN** no second instance starts and no second tray icon appears
- **AND** a notification states that the application is already running

#### Scenario: First instance is undisturbed
- **WHEN** a second launch is refused while a period is running
- **THEN** the running period continues with its deadline unchanged

### Requirement: Reaching the log from the application

The application SHALL provide a way to open the current month's file and a way to
reveal the folder containing the session files.

Opening the current month's file when none exists yet SHALL NOT create an empty
file or produce an error dialog.

#### Scenario: Opening the current month's log
- **WHEN** the user chooses to open the current month's CSV and the file exists
- **THEN** it opens in the system's default application for CSV files

#### Scenario: Revealing the data folder
- **WHEN** the user chooses to reveal the data folder
- **THEN** the system file manager opens at the folder containing the session files

#### Scenario: No file yet this month
- **WHEN** the user chooses to open the current month's CSV before any period has finished this month
- **THEN** the user is told there is nothing recorded yet
- **AND** no empty file is created

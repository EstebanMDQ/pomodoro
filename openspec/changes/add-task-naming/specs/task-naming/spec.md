## ADDED Requirements

### Requirement: A single current task name

The application SHALL maintain one optional current task name in backend state,
alongside the timer state. The name SHALL be free text with no required
structure, up to a maximum of 200 characters.

The name SHALL NOT be lost when any window is opened or closed.

#### Scenario: Name survives window closure
- **WHEN** the user sets a name and then closes the rename window
- **THEN** the current name is retained

#### Scenario: No name on first ever launch
- **WHEN** the application starts for the first time with no stored name
- **THEN** there is no current task name

#### Scenario: Overlong name is rejected or truncated
- **WHEN** the user submits a name longer than 200 characters
- **THEN** the stored name is at most 200 characters

### Requirement: The name survives application restart

The current task name SHALL be persisted so that it is restored when the
application next starts. Persistence SHALL be independent of the session log.

Because the name is sticky across periods, losing it on every launch would defeat
stickiness for any user who shuts down daily.

A missing, unreadable, or malformed stored name SHALL be treated as no name set,
and SHALL NOT prevent the application from starting.

#### Scenario: Name restored after restart
- **WHEN** the current name is `Write specs` and the application is quit and relaunched
- **THEN** the current name is `Write specs`

#### Scenario: Cleared name stays cleared after restart
- **WHEN** the user clears the name and the application is quit and relaunched
- **THEN** there is no current task name

#### Scenario: Corrupt stored name does not block startup
- **WHEN** the stored name file is malformed or unreadable at startup
- **THEN** the application starts with no current name and does not fail

### Requirement: Renaming is available in every state

The application SHALL allow the user to set or change the current task name
whether the timer is idle, running, or paused.

#### Scenario: Renaming while a period runs
- **WHEN** a work period is running and the user sets the name to `Write specs`
- **THEN** the running period's name becomes `Write specs`
- **AND** the period continues running with its deadline unchanged

#### Scenario: Renaming while idle
- **WHEN** the timer is idle and the user sets the name to `Write specs`
- **THEN** the current name becomes `Write specs`
- **AND** the next period started uses that name

#### Scenario: Renaming while paused
- **WHEN** a period is paused and the user sets a name
- **THEN** the paused period's name is updated and the period stays paused

### Requirement: The name is sticky across periods

The current task name SHALL persist across period boundaries. Completing or
stopping a period SHALL NOT clear the name.

A rest period SHALL inherit the current name.

#### Scenario: Name carries to the next work period
- **WHEN** a work period named `Write specs` completes and a new work period is started
- **THEN** the new work period is also named `Write specs`

#### Scenario: Rest inherits the current name
- **WHEN** the current name is `Write specs` and a rest period is started
- **THEN** the rest period is named `Write specs`
- **AND** its period kind is still rest

#### Scenario: Stopping a period does not clear the name
- **WHEN** a named period is stopped early
- **THEN** the current name is unchanged

### Requirement: Clearing the name

Submitting an empty or whitespace-only name SHALL clear the current name rather
than set an empty one. When no name is set, displays SHALL fall back to `Work` or
`Rest` according to the period kind.

Leading and trailing whitespace SHALL be trimmed from a submitted name.

#### Scenario: Submitting an empty input clears the name
- **WHEN** the current name is `Write specs` and the user submits an empty input
- **THEN** there is no current name

#### Scenario: Submitting only whitespace clears the name
- **WHEN** the user submits a name consisting only of spaces and tabs
- **THEN** there is no current name

#### Scenario: Fallback label when unnamed
- **WHEN** no name is set and a work period is running
- **THEN** displays show `Work`

#### Scenario: Surrounding whitespace is trimmed
- **WHEN** the user submits `  Write specs  `
- **THEN** the current name is `Write specs`

### Requirement: Rename window behavior

Selecting the rename action SHALL show a small window containing a single text
input prefilled with the current name and with the text selected, so typing
replaces it.

The window SHALL be shown above other windows, SHALL take keyboard focus so the
user's keystrokes reach the input and not the previously focused application, and
SHALL be hidden rather than destroyed when dismissed.

Confirming SHALL apply the name and hide the window. Cancelling SHALL hide the
window leaving the current name unchanged.

#### Scenario: Input is prefilled and selected
- **WHEN** the current name is `Write specs` and the rename window opens
- **THEN** the input contains `Write specs` and its text is selected

#### Scenario: Confirming with Enter
- **WHEN** the user types a name and presses Enter
- **THEN** the name is applied and the window is hidden

#### Scenario: Cancelling with Escape
- **WHEN** the current name is `Write specs`, the user types `Something else` and presses Escape
- **THEN** the window is hidden and the current name is still `Write specs`

#### Scenario: Keystrokes reach the rename input
- **WHEN** the rename window is opened while another application is frontmost
- **THEN** the input has keyboard focus and typed characters appear in it
- **AND** no characters are delivered to the previously frontmost application

#### Scenario: Reopening is fast
- **WHEN** the rename window has been opened, dismissed, and opened again
- **THEN** the window is reused rather than recreated

### Requirement: Name visibility

The current name SHALL be visible in the tray menu in full, without truncation.

Where the platform renders tray text, the name SHALL be appended to the countdown
and SHALL be truncated to at most 20 characters including the ellipsis when it is
longer. The countdown SHALL always remain fully visible.

#### Scenario: Full name in the tray menu
- **WHEN** the current name is 60 characters long
- **THEN** the tray menu shows all 60 characters

#### Scenario: Truncated name beside the countdown
- **WHEN** a period is running on macOS with a 60 character name
- **THEN** the menu bar shows the countdown followed by at most 20 characters ending in an ellipsis

#### Scenario: Short name is not truncated
- **WHEN** a period is running on macOS with the name `Write specs`
- **THEN** the menu bar shows the full name with no ellipsis

#### Scenario: Fallback label shown when unnamed
- **WHEN** no name is set
- **THEN** the tray menu shows `Work` or `Rest` according to the current or next period kind
